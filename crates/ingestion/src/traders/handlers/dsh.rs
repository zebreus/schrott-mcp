//! DSH Duisburger Schrotthandel (Duisburg-Beeck): material acceptances,
//! never prices. Supports the legacy category list and the operator's
//! later material cards (verified 19.12.2026). Only the legacy layout
//! supplies contact enrichment.

use scraper::{ElementRef, Html, Selector};

use super::super::{fetch_text, Handler, HandlerOutcome, Schedule, ScrapedAcceptance, TraderInfo};
use crate::IngestError;

pub const SLUG: &str = "nw-duisburg-dsh-duisburger-schrotthandel";
/// Bespoke, live-verified impressum URL. A move fails the step
/// loudly (fix the URL) — never guessed, never shared.
pub const IMPRESSUM_URL: &str = "https://dsh-schrotthandel.de/impressum";

pub const URL: &str = "https://dsh-schrotthandel.de/schrottankauf";

pub fn handler() -> Handler {
    Handler {
        slug: SLUG,
        url: URL,
        schedule: Schedule::every_6h(),
        scrape: |c| Box::pin(scrape(c)),
    }
}

async fn scrape(client: &reqwest::Client) -> Result<HandlerOutcome, IngestError> {
    let (status, html) = fetch_text(client, URL).await?;
    let offer = prepare_offer(status, &html)?;
    // Impressum failure still fails the whole step: no acceptance is
    // returned until the operator evidence has also been checked.
    let (_, imp_html) = fetch_text(client, IMPRESSUM_URL).await?;
    finish_offer(offer, &imp_html)
}

// Keep the verification contract associated with the offer layout until
// the second fetch has completed. Neither layout can record on its own.
enum Offer {
    Legacy(HandlerOutcome),
    Cards(HandlerOutcome),
}

fn prepare_offer(status: u16, html: &str) -> Result<Offer, IngestError> {
    let mut outcome = HandlerOutcome {
        website_alive: true,
        fetch_url: URL.to_owned(),
        status_code: status,
        byte_len: html.len(),
        ..HandlerOutcome::default()
    };
    if try_fill_card_acceptances(html, &mut outcome)? {
        return Ok(Offer::Cards(outcome));
    }
    for label in parse(html)? {
        match grade_for(&label) {
            Some(materials) => {
                for (material, conditions) in materials {
                    outcome.acceptances.push(ScrapedAcceptance {
                        material,
                        conditions: conditions.to_owned(),
                        label: label.clone(),
                    });
                }
            }
            None => outcome.skipped_labels.push(label),
        }
    }
    Ok(Offer::Legacy(outcome))
}

fn finish_offer(offer: Offer, impressum: &str) -> Result<HandlerOutcome, IngestError> {
    match offer {
        Offer::Legacy(mut outcome) => {
            outcome.trader_info = extract_info(impressum)?;
            Ok(outcome)
        }
        Offer::Cards(outcome) => {
            verify_card_provider(impressum)?;
            // Use this single-source block as an identity check only; it
            // does not independently corroborate new contact data.
            Ok(outcome)
        }
    }
}

fn normalized_text(node: ElementRef<'_>) -> String {
    node.descendants()
        .filter_map(|child| {
            let text = child.value().as_text()?;
            let technical = child
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|el| matches!(el.value().name(), "script" | "style"));
            (!technical).then_some(text.as_ref())
        })
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>()
        .join(" ")
}

fn try_fill_card_acceptances(
    html: &str,
    outcome: &mut HandlerOutcome,
) -> Result<bool, IngestError> {
    let doc = Html::parse_document(html);
    let sections = Selector::parse("main#main > section").expect("valid selector");
    let heading = Selector::parse(".wrap > .sec-head > h2").expect("valid selector");
    let mut sections = doc.select(&sections).filter(|s| {
        s.select(&heading)
            .any(|h| normalized_text(h) == "Diese Metalle kaufen wir an")
    });
    let Some(section) = sections.next() else {
        return Ok(false); // not the material-card layout; try the older contract
    };
    let error = |detail: &str| IngestError::Parse {
        url: URL.to_owned(),
        detail: detail.to_owned(),
    };
    if sections.next().is_some() {
        return Err(error("mehrere Annahmekarten-Bereiche"));
    }
    let cards = Selector::parse(".wrap > .mat > a").expect("valid selector");
    let titles = Selector::parse("span.el-t").expect("valid selector");
    let descriptions = Selector::parse("span.el-d").expect("valid selector");
    for card in section.select(&cards) {
        let mut title = card.select(&titles).map(normalized_text);
        let Some(label) = title.next().filter(|s| !s.is_empty()) else {
            return Err(error("Annahmekarte ohne Titel"));
        };
        if title.next().is_some() {
            return Err(error("Annahmekarte mit mehreren Titeln"));
        }
        let descriptions: Vec<_> = card.select(&descriptions).map(normalized_text).collect();
        let material = match (label.as_str(), card.value().attr("href")) {
            ("Kupfer", Some("/kupfer-ankauf")) => "kupfer-gemischt",
            ("Messing", Some("/messing-ankauf")) => "messing",
            ("Schrott", Some("/schrottankauf")) if matches!(descriptions.as_slice(), [text] if text.starts_with("Eisen- und Stahlschrott")) => {
                "mischschrott"
            }
            ("Mischschrott", Some("/mischschrott-ankauf")) => "mischschrott",
            ("Bleischrott", Some("/bleischrott-ankauf")) => "blei",
            ("Hartmetall", Some("/hartmetall-ankauf")) => "hartmetall",
            _ => {
                outcome.skipped_labels.push(label);
                continue;
            }
        };
        // Both ferrous cards describe the same catalog acceptance.
        if !outcome.acceptances.iter().any(|a| a.material == material) {
            outcome.acceptances.push(ScrapedAcceptance {
                material,
                conditions: String::new(),
                label,
            });
        }
    }
    if outcome.acceptances.is_empty() {
        return Err(error("keine belegte Annahmekarte"));
    }
    Ok(true)
}

fn verify_card_provider(impressum: &str) -> Result<(), IngestError> {
    let doc = Html::parse_document(impressum);
    let headings = Selector::parse("main#main > section > .legal > h2").expect("valid selector");
    let heading_text = "Angaben gemäß § 5 DDG";
    let mut headings = doc
        .select(&headings)
        .filter(|el| normalized_text(*el) == heading_text);
    let error = || IngestError::Parse {
        url: IMPRESSUM_URL.to_owned(),
        detail: "DSH-Anbieterblock fehlt oder weicht ab".to_owned(),
    };
    let heading = headings.next().ok_or_else(error)?;
    if headings.next().is_some() {
        return Err(error());
    }
    let block = heading
        .parent()
        .and_then(ElementRef::wrap)
        .ok_or_else(error)?;
    let mut fields = block
        .child_elements()
        .skip_while(|el| el.id() != heading.id())
        .skip(1);
    let mut next_paragraph = || {
        fields
            .next()
            .filter(|el| el.value().name() == "p")
            .map(normalized_text)
    };
    let address = next_paragraph();
    let owner = next_paragraph();
    if address.as_deref() != Some("DSH Schrotthandel (Duisburger Schrotthandel) Am Nienhaushof 29 47139 Duisburg Deutschland")
        || !owner.as_deref().is_some_and(|text| text.strip_prefix("Inhaber: ").is_some_and(|name| !name.is_empty()))
    {
        return Err(error());
    }
    Ok(())
}

/// Explicit label → acceptances. Bare "Eisen"/"Stahl" land on the
/// generic iron bucket (esh precedent: "Eisenschrott" →
/// `mischschrott`). Category words ("Altmetall", "Elektronikschrott",
/// …) skip — their items are ingested individually. Bare "Kabel" is
/// Cu-vs-Alu unattributable (quell only maps qualified Kabel);
/// "Motoren" in vehicle-scrap context may be combustion engines, not
/// `elektromotoren`; "Rohre", "Gerüste", "Maschinenteile",
/// "Autoteile", "Batterien", "Computer­teile", "Haushaltsgeräte" name
/// no catalog material — all skipped loudly, never guessed.
fn grade_for(label: &str) -> Option<Vec<(&'static str, &'static str)>> {
    let l = label.to_lowercase();
    let l = l.as_str();
    if l.contains("kupfer") {
        Some(vec![("kupfer-gemischt", "")])
    } else if l.contains("aluminium") {
        Some(vec![("aluminium-gemischt", "")])
    } else if l.contains("eisen") || l.contains("stahl") {
        Some(vec![("mischschrott", "")])
    } else if l.contains("blei") {
        Some(vec![("blei", "")])
    } else {
        None
    }
}

fn parse(html: &str) -> Result<Vec<String>, IngestError> {
    // "Category: item, item, …" rows between the offer heading and the
    // "Warum sich Schrottankauf …" sales section. Both anchors are
    // mandatory; rows without the bespoke colon shape fail loudly.
    let start = html
        .find("Welche Schrottarten kaufen wir an?")
        .ok_or_else(|| IngestError::Parse {
            url: URL.to_owned(),
            detail: "Annahmeliste fehlt".to_owned(),
        })?;
    let tail = &html[start..];
    let end = tail
        .find("Warum sich Schrottankauf")
        .ok_or_else(|| IngestError::Parse {
            url: URL.to_owned(),
            detail: "Annahmeblock-Ende fehlt".to_owned(),
        })?;
    let window = &tail[..end];
    let doc = Html::parse_fragment(&format!("<div>{window}</div>"));
    let li = Selector::parse("li").expect("valid selector");
    let mut labels = Vec::new();
    for el in doc.select(&li) {
        let row: String = el.text().collect();
        let row = row.split_whitespace().collect::<Vec<_>>().join(" ");
        let (category, items) = row.split_once(':').ok_or_else(|| IngestError::Parse {
            url: URL.to_owned(),
            detail: format!("Annahmezeile ohne Kategorie-Doppelpunkt: {row}"),
        })?;
        let category = category.trim().to_owned();
        if !category.is_empty() {
            labels.push(category);
        }
        for item in items.split(',') {
            let t = item.split_whitespace().collect::<Vec<_>>().join(" ");
            if !t.is_empty() {
                labels.push(t);
            }
        }
    }
    if labels.is_empty() {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "Annahmeliste leer".to_owned(),
        });
    }
    Ok(labels)
}

/// Bespoke contact extraction for THIS impressum only: the
/// `<p><strong>DSH Schrotthandel</strong><br />Am Nienhaushof
/// 29<br />47139 Duisburg…` address block plus the
/// `<p><strong>Kontakt:</strong><br />Telefon: [0203 …]<br />E-Mail:
/// [info@…]` row (brackets are literal page content and get
/// stripped). Anchored on "Vertreten durch:" — without it the page
/// changed shape → loud error.
fn extract_info(imp: &str) -> Result<TraderInfo, IngestError> {
    let doc = Html::parse_document(imp);
    let all = doc
        .root_element()
        .text()
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if !all.contains("Vertreten durch:") {
        return Err(IngestError::Parse {
            url: IMPRESSUM_URL.to_owned(),
            detail: "Vertreten-durch-Block fehlt".to_owned(),
        });
    }
    // Address lines from the firm <p> ("DSH Schrotthandel" / "Am
    // Nienhaushof 29" / "47139 Duisburg"): scraper text() glues adjacent
    // nodes ("29"+"47139"), so split the <p> on <br> into real lines
    // instead of tokenizing the glued whole-page text.
    let p_sel = Selector::parse("p").expect("valid selector");
    let firm_p = doc
        .select(&p_sel)
        .find(|p| p.text().collect::<String>().contains("DSH Schrotthandel"));
    let Some(firm_p) = firm_p else {
        return Err(IngestError::Parse {
            url: IMPRESSUM_URL.to_owned(),
            detail: "Adress-Block fehlt".to_owned(),
        });
    };
    let lines: Vec<String> = firm_p
        .inner_html()
        .split("<br")
        .map(|s| strip_fragment(s))
        .filter(|s| !s.is_empty())
        .collect();
    // Street: the line before the PLZ line; postcode + city from it.
    let (mut street, mut postcode, mut city) = (String::new(), String::new(), String::new());
    for (k, line) in lines.iter().enumerate() {
        let mut it = line.split_whitespace();
        if let (Some(pc), Some(ci)) = (it.next(), it.next()) {
            if pc.len() == 5
                && pc.chars().all(|c| c.is_ascii_digit())
                && ci.chars().next().is_some_and(|c| c.is_uppercase())
            {
                postcode = pc.to_owned();
                city = ci.trim_matches(|c| c == '[' || c == ']').to_owned();
                if k > 0 {
                    street = lines[k - 1].clone();
                }
                break;
            }
        }
    }
    let strip_brackets = |s: &str| {
        s.trim()
            .trim_matches(|c| c == '[' || c == ']')
            .trim()
            .to_owned()
    };
    let phone = all
        .split_once("Telefon:")
        .map(|(_, r)| {
            let end = r.find("E-Mail:").unwrap_or(r.len());
            strip_brackets(&r[..end])
        })
        .unwrap_or_default();
    // Email: glued block boundaries ("…de]Umsatzsteuer-ID:…") defeat
    // token splitting — expand from the '@' over email characters.
    let email = all
        .split_once("E-Mail:")
        .map(|(_, r)| email_token(r))
        .unwrap_or_default();
    if street.is_empty() && phone.is_empty() && email.is_empty() {
        return Err(IngestError::Parse {
            url: IMPRESSUM_URL.to_owned(),
            detail: "keine Kontaktdaten gefunden".to_owned(),
        });
    }
    Ok(TraderInfo {
        street,
        postcode,
        city,
        phone,
        email,
    })
}

/// First email address in the text after a label: expand from the '@'
/// over email characters (glued block boundaries defeat tokenizing).
fn email_token(r: &str) -> String {
    let Some(at) = r.find('@') else {
        return String::new();
    };
    let b = r.as_bytes();
    let is_email = |c: u8| c.is_ascii_alphanumeric() || b".-_+@".contains(&c);
    let mut s = at;
    while s > 0 && is_email(b[s - 1]) {
        s -= 1;
    }
    let mut e = at + 1;
    while e < b.len() && is_email(b[e]) {
        e += 1;
    }
    let cand = &r[s..e];
    // Glued trailing prose ("…deGeschäftsführer:") survives the
    // expansion (all alphanumeric) — cut at the end of the domain.
    for suffix in [".de", ".com", ".net", ".org", ".eu", ".info", ".biz"] {
        if let Some(p) = cand.rfind(suffix) {
            let cut = cand[..p + suffix.len()]
                .trim_matches(|c| c == '[' || c == ']')
                .to_owned();
            if cut.contains('@') && !cut.starts_with('@') {
                return cut;
            }
        }
    }
    String::new()
}

/// Strip tags from a `<br`-split fragment. Fragments start with a tag
/// remnant (` />`, `class="…"`) — drop everything up to the first '>'
/// first, or the attributes parse as text.
fn strip_fragment(s: &str) -> String {
    let s = match s.find('>') {
        Some(i) => &s[i + 1..],
        None => s,
    };
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        if c == '<' {
            in_tag = true;
        } else if c == '>' {
            in_tag = false;
        } else if !in_tag {
            out.push(c);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::{grade_for, parse};

    const FIXTURE: &str = "<h2>Welche Schrottarten kaufen wir an?</h2>\
        <p>DSH Schrotthandel kauft eine Vielzahl von Schrottarten an. Egal, ob es sich um kleine Mengen oder große Chargen handelt, wir nehmen:</p>\
        <ul><li><strong>Altmetall</strong>: Kupfer, Aluminium, Stahl, Eisen, Blei</li>\
        <li><strong>Elektronikschrott</strong>: Kabel, Computerteile, Haushaltsgeräte</li>\
        <li><strong>Fahrzeugschrott</strong>: Autoteile, Batterien, Motoren</li>\
        <li><strong>Baustellenschrott</strong>: Rohre, Gerüste, Maschinenteile</li></ul>\
        <h2>Warum sich Schrottankauf bei DSH Schrotthandel lohnt</h2>";

    // Actual content blocks from the independently dated 19.12.2026
    // captures, within their original main element. Keep span nesting,
    // descriptions, links and provider paragraph structure unchanged.
    const MATERIAL_CARDS: &str = r##"<main id="main">
<section class="sec sec-soft"><div class="wrap"><div class="sec-head rv"><p class="eyebrow">Materialien</p><h2>Diese Metalle kaufen wir an</h2></div><div class="mat mat-sm"><a class="el rv rv-d0" href="/kupfer-ankauf"><span class="el-i"><svg class="ic" aria-hidden="true"><use href="#i-m-kupfer"/></svg></span><span class="el-t">Kupfer</span><span class="el-d">Kabel, Rohre, Draht, Bleche, Späne</span><span class="el-a">Kupfer verkaufen <svg class="ic" aria-hidden="true"><use href="#i-arrow"/></svg></span></a><a class="el rv rv-d1" href="/messing-ankauf"><span class="el-i"><svg class="ic" aria-hidden="true"><use href="#i-m-messing"/></svg></span><span class="el-t">Messing</span><span class="el-d">Armaturen, Hähne, Ventile, Fittings, Späne</span><span class="el-a">Messing verkaufen <svg class="ic" aria-hidden="true"><use href="#i-arrow"/></svg></span></a><a class="el rv rv-d2" href="/schrottankauf"><span class="el-i"><svg class="ic" aria-hidden="true"><use href="#i-m-eisen"/></svg></span><span class="el-t">Schrott</span><span class="el-d">Eisen- und Stahlschrott, Träger, Heizkörper</span><span class="el-a">Schrott verkaufen <svg class="ic" aria-hidden="true"><use href="#i-arrow"/></svg></span></a><a class="el rv rv-d0" href="/mischschrott-ankauf"><span class="el-i"><svg class="ic" aria-hidden="true"><use href="#i-m-misch"/></svg></span><span class="el-t">Mischschrott</span><span class="el-d">Gemischtes Altmetall aus Haus und Betrieb</span><span class="el-a">Mischschrott verkaufen <svg class="ic" aria-hidden="true"><use href="#i-arrow"/></svg></span></a><a class="el rv rv-d1" href="/bleischrott-ankauf"><span class="el-i"><svg class="ic" aria-hidden="true"><use href="#i-m-blei"/></svg></span><span class="el-t">Bleischrott</span><span class="el-d">Dachblei, Bleirohre, Bleibleche, Gewichte</span><span class="el-a">Bleischrott verkaufen <svg class="ic" aria-hidden="true"><use href="#i-arrow"/></svg></span></a><a class="el rv rv-d2" href="/hartmetall-ankauf"><span class="el-i"><svg class="ic" aria-hidden="true"><use href="#i-m-hart"/></svg></span><span class="el-t">Hartmetall</span><span class="el-d">Wendeplatten, VHM-Bohrer, Fräser, Stäbe</span><span class="el-a">Hartmetall verkaufen <svg class="ic" aria-hidden="true"><use href="#i-arrow"/></svg></span></a></div></div></section>
</main>"##;
    const PROVIDER_CARD: &str = r#"<main id="main">
<section class="sec"><div class="wrap legal"><h2>Angaben gemäß § 5 DDG</h2>
<p>DSH Schrotthandel (Duisburger Schrotthandel)<br>Am Nienhaushof 29<br>47139 Duisburg<br>Deutschland</p>
<p><strong>Inhaber:</strong> Ali El-Baba</p>
<h2>Kontakt</h2><p>Telefon: <a href="tel:+4920357846500">0203 57846500</a><br>WhatsApp: <a href="https://wa.me/4920357846500?text=Hallo%20DSH%20Schrotthandel%2C%20ich%20m%C3%B6chte%20Metall%20verkaufen.">0203 57846500</a> (gleiche Nummer)<br>E-Mail: <a href="mailto:info@dsh-schrotthandel.de">info@dsh-schrotthandel.de</a></p>
</div></section></main>"#;

    #[test]
    fn current_pages_produce_only_explicit_acceptances() {
        let offer = super::prepare_offer(200, MATERIAL_CARDS).expect("current material cards");
        let out = super::finish_offer(offer, PROVIDER_CARD).expect("current provider card");
        let materials: Vec<_> = out.acceptances.iter().map(|a| a.material).collect();
        assert_eq!(
            materials,
            [
                "kupfer-gemischt",
                "messing",
                "mischschrott",
                "blei",
                "hartmetall"
            ]
        );
        assert!(out.prices.is_empty());
        assert!(out.trader_info.is_empty());
        assert!(out.website_alive);
        assert_eq!(out.fetch_url, super::URL);
    }

    #[tokio::test]
    async fn recording_cards_preserves_unlisted_acceptances_and_contacts() {
        use crate::{seed_metadata, test_support::TempDbDir, traders::record};
        use schrott_mcp_store::{InternalDb, PublicDb};

        let dir = TempDbDir::new("dsh-card-acceptances");
        let public = PublicDb::open(dir.path()).unwrap();
        let internal = InternalDb::open(dir.path()).unwrap();
        seed_metadata(&public).unwrap();
        let trader = public.find_trader_id(super::SLUG).unwrap().unwrap();
        let previous = "2026-12-19T00:00:00+00:00";
        // Missing from the cards is not proof of withdrawal. Recreate the
        // four observed keys in a synthetic baseline, including aluminium.
        for slug in [
            "aluminium-gemischt",
            "blei",
            "kupfer-gemischt",
            "mischschrott",
        ] {
            let material = public.find_material_id(slug).unwrap().unwrap();
            public
                .set_acceptance(trader, material, true, "", None, None, previous, previous)
                .unwrap();
        }
        let rows = |where_clause: &str| {
            public
                .query_sql(&format!(
                    "SELECT m.slug,a.accepts,a.conditions,a.observed_at,a.updated_at \
                     FROM trader_materials a JOIN materials m ON m.id=a.material_id \
                     WHERE a.trader_id={trader} {where_clause} ORDER BY m.slug"
                ))
                .unwrap()
                .rows
        };
        let original_keys =
            "AND m.slug IN ('aluminium-gemischt','blei','kupfer-gemischt','mischschrott')";
        let original = rows(original_keys);
        let before = public.existing_seed_state(super::SLUG).unwrap().unwrap();
        let offer = super::prepare_offer(200, MATERIAL_CARDS).unwrap();
        let outcome = super::finish_offer(offer, PROVIDER_CARD).unwrap();
        assert_eq!(outcome.acceptances.len(), 5);
        assert!(outcome.trader_info.is_empty());
        assert!(outcome.prices.is_empty());
        let now = "2026-12-20T00:00:00Z".parse().unwrap();
        let first = record(&public, &internal, super::SLUG, &outcome, &now)
            .await
            .unwrap();
        assert_eq!(first.accepted, 5);
        assert_eq!(first.recorded, 0);
        assert!(first.skipped.is_empty());
        assert!(first.canaries.is_empty());
        assert_eq!(rows(original_keys), original);
        let recorded = rows("");
        assert_eq!(recorded.len(), 6);
        for slug in ["messing", "hartmetall"] {
            let material = public.find_material_id(slug).unwrap().unwrap();
            assert_eq!(
                public.existing_acceptance(trader, material).unwrap(),
                Some((true, "".into()))
            );
        }
        let later = now + chrono::Duration::hours(6);
        let second = record(&public, &internal, super::SLUG, &outcome, &later)
            .await
            .unwrap();
        assert_eq!(second.accepted, 5);
        assert_eq!(second.recorded, 0);
        assert!(second.skipped.is_empty());
        assert!(second.canaries.is_empty());
        assert_eq!(rows(""), recorded);
        let after = public.existing_seed_state(super::SLUG).unwrap().unwrap();
        assert_eq!(after.street, before.street);
        assert_eq!(after.postcode, before.postcode);
        assert_eq!(after.city, before.city);
        assert_eq!(after.phone, before.phone);
        assert_eq!(after.email, before.email);
        assert_eq!(after.website, before.website);
        assert_eq!(after.website_checked_at, before.website_checked_at);
        assert_eq!(
            public
                .query_sql(
                    "SELECT (SELECT count(*) FROM prices),(SELECT count(*) FROM current_prices)"
                )
                .unwrap()
                .rows[0],
            vec![serde_json::json!(0), serde_json::json!(0)]
        );
    }

    #[test]
    fn current_pages_require_matching_provider_and_address() {
        let check = |impressum: &str| {
            let offer = super::prepare_offer(200, MATERIAL_CARDS).expect("current material cards");
            super::finish_offer(offer, impressum)
        };
        assert!(check(&PROVIDER_CARD.replace("Am Nienhaushof 29", "Am Nienhaushof 30")).is_err());
        assert!(check(&PROVIDER_CARD.replace("Inhaber:", "Recherche:")).is_err());
        let footer = PROVIDER_CARD
            .replace("<main id=\"main\">", "<footer>")
            .replace("</main>", "</footer>");
        assert!(check(&footer).is_err());
    }

    #[test]
    fn cards_ignore_script_and_style_as_material_evidence() {
        for tag in ["script", "style"] {
            for description in [
                format!(
                    "<span class=\"el-d\">Auf Anfrage</span><{tag}>Eisen- und Stahlschrott</{tag}>"
                ),
                format!("<span class=\"el-d\"><{tag}>Eisen- und Stahlschrott</{tag}></span>"),
            ] {
                // Synthetic negative: keep only the ferrous card so the
                // other positive cards cannot mask invented evidence.
                let html = format!(
                    "<main id=\"main\"><section><div class=\"wrap\">\
                     <div class=\"sec-head\"><h2>Diese Metalle kaufen wir an</h2></div>\
                     <div class=\"mat\"><a href=\"/schrottankauf\">\
                     <span class=\"el-t\">Schrott</span>{description}\
                     </a></div></div></section></main>"
                );
                assert!(
                    super::prepare_offer(200, &html).is_err(),
                    "{tag} is not evidence"
                );
            }
        }
    }

    #[test]
    fn current_cards_only_use_matching_labels_in_the_offer_section() {
        let html = MATERIAL_CARDS.replace("/bleischrott-ankauf", "/bleischrott-transport");
        let offer = super::prepare_offer(200, &html).expect("other current cards still valid");
        let out = super::finish_offer(offer, PROVIDER_CARD).expect("matching provider");
        assert_eq!(out.skipped_labels, ["Bleischrott"]);
        assert_eq!(
            out.acceptances
                .iter()
                .map(|a| a.material)
                .collect::<Vec<_>>(),
            ["kupfer-gemischt", "messing", "mischschrott", "hartmetall"]
        );
        let html = MATERIAL_CARDS.replace("mat mat-sm", "advertising");
        assert!(super::prepare_offer(200, &html).is_err());
    }

    #[test]
    fn colon_rows_split_into_items() {
        let labels = parse(FIXTURE).expect("parses");
        assert_eq!(labels.len(), 18);
        assert_eq!(
            &labels[..6],
            &["Altmetall", "Kupfer", "Aluminium", "Stahl", "Eisen", "Blei"]
        );
        assert_eq!(
            &labels[6..10],
            &[
                "Elektronikschrott",
                "Kabel",
                "Computerteile",
                "Haushaltsgeräte"
            ]
        );
        assert_eq!(
            &labels[10..14],
            &["Fahrzeugschrott", "Autoteile", "Batterien", "Motoren"]
        );
        // Anchors are mandatory: redesign fails loudly.
        assert!(parse("<p>Neu hier</p>").is_err());
        assert!(parse(
            "<h2>Welche Schrottarten kaufen wir an?</h2><ul><li>Kein Doppelpunkt</li></ul>\
            <h2>Warum sich Schrottankauf lohnt</h2>"
        )
        .is_err());
    }

    #[test]
    fn impressum_bracketed_contact() {
        let imp = "<h2>Impressum</h2>\
            <p><strong>DSH Schrotthandel</strong><br />Am Nienhaushof 29<br />47139 Duisburg<br />Deutschland</p>\
            <p><strong>Vertreten durch:</strong><br />Geschäftsführer: [Ali El baba]</p>\
            <p><strong>Kontakt:</strong><br />Telefon: [0203 57846500]<br />E-Mail: [info@dsh-schrotthandel.de]</p>";
        let info = super::extract_info(imp).expect("parses");
        assert_eq!(info.street, "Am Nienhaushof 29");
        assert_eq!(info.postcode, "47139");
        assert_eq!(info.city, "Duisburg");
        assert_eq!(info.phone, "0203 57846500");
        assert_eq!(info.email, "info@dsh-schrotthandel.de");
        assert!(super::extract_info("<html><body><p>Neu hier</p></body></html>").is_err());
    }

    #[test]
    fn mapping_maps_plain_and_skips_ambiguous() {
        assert_eq!(grade_for("Kupfer"), Some(vec![("kupfer-gemischt", "")]));
        assert_eq!(
            grade_for("Aluminium"),
            Some(vec![("aluminium-gemischt", "")])
        );
        assert_eq!(grade_for("Stahl"), Some(vec![("mischschrott", "")]));
        assert_eq!(grade_for("Eisen"), Some(vec![("mischschrott", "")]));
        assert_eq!(grade_for("Blei"), Some(vec![("blei", "")]));
        for skip in [
            "Altmetall",
            "Elektronikschrott",
            "Fahrzeugschrott",
            "Baustellenschrott",
            "Kabel",
            "Computerteile",
            "Haushaltsgeräte",
            "Autoteile",
            "Batterien",
            "Motoren",
            "Rohre",
            "Gerüste",
            "Maschinenteile",
        ] {
            assert_eq!(grade_for(skip), None, "{skip} must skip loudly");
        }
    }
}
