//! Edelmetallhandel Lübeck Dennis Suitner (Lübeck): per-gram purchase
//! prices in the Shopware category listing `ankaufspreise/` (page 1 + 2,
//! merged and deduped). Each `div.product--box` carries the title in
//! `a.product--title` and the quote in `span.price--default` ("38,62 €").
//! Fineness rows ("Ankauf 333 Gold", "Ankauf 999 Silber", "Ankauf Platin 999" …)
//! quote per gram. "Ankauf Zahngold (ohne Zähne)" also quotes per gram,
//! but its detail page explicitly describes the price as an average. Coin and bar
//! rows ("1 Unze …", "10 Gramm Goldbarren", "Silber Unzen") quote ITEM
//! prices, not per-gram rates — deriving gram prices by dividing weights
//! out of labels would be guesswork, so all 24 skip loudly. Page 3+
//! would be silently missed; the fixed two-page fetch is documented and
//! the `?p=2` fetch fails loudly on redesign.

use scraper::{Html, Selector};

use super::super::{
    fetch_text, parse_eur, Handler, HandlerOutcome, Schedule, ScrapedPrice, TraderInfo,
};
use crate::IngestError;

pub const SLUG: &str = "sh-lubeck-23552-edelmetallhandel-lubeck-dennis-suitner";
/// Bespoke, live-verified impressum URL. A move fails the step
/// loudly (fix the URL) — never guessed, never shared.
pub const IMPRESSUM_URL: &str = "https://www.goldankauf-luebeck.de/impressum";

pub const URL: &str = "https://www.goldankauf-luebeck.de/ankaufspreise/";
pub(in crate::traders) const DENTAL_LABEL: &str = "Ankauf Zahngold (ohne Zähne)";
/// Second listing page (verified live: 15 rows, no overlap with page 1).
/// A future page 3 would be missed until noticed — documented, not hidden.
pub const URL_PAGE2: &str = "https://www.goldankauf-luebeck.de/ankaufspreise/?p=2";

pub fn handler() -> Handler {
    Handler {
        slug: SLUG,
        url: URL,
        schedule: Schedule::every_6h(),
        scrape: |c| Box::pin(scrape(c)),
    }
}

async fn scrape(client: &reqwest::Client) -> Result<HandlerOutcome, IngestError> {
    let (status, p1) = fetch_text(client, URL).await?;
    let (_, p2) = fetch_text(client, URL_PAGE2).await?;
    let mut outcome = parse_outcome(status, &p1, &p2)?;
    let (_, imp_html) = fetch_text(client, IMPRESSUM_URL).await?;
    outcome.trader_info = extract_info(&imp_html)?;
    Ok(outcome)
}

fn parse_outcome(status: u16, p1: &str, p2: &str) -> Result<HandlerOutcome, IngestError> {
    let (mut rows, mut skipped_labels) = parse(p1)?;
    let (rows2, skips2) = parse(p2)?;
    rows.extend(rows2);
    skipped_labels.extend(skips2);
    // Page 1 + 2 must not overlap: dedupe identical (label, price) pairs.
    let mut seen = std::collections::HashSet::new();
    rows.retain(|(l, p)| seen.insert((l.clone(), p.to_bits())));
    let mut prices = Vec::with_capacity(rows.len());
    for (label, price) in rows {
        let (material, variant, price_kind, confidence) = if label == DENTAL_LABEL {
            // /ankauf-gold/9/ankauf-zahngold-ohne-zaehne?c=14: per Gramm,
            // "Der Ankaufspreis ist daher durchschnittlicher Natur."
            ("zahngold", "", "approx", 0.5)
        } else if let Some((material, variant)) = grade_for(&label) {
            (material, variant, "exact", 1.0)
        } else {
            skipped_labels.push(format!(
                "{label} ({price:.2} EUR, keine belegte Gramm-Notierung)"
            ));
            continue;
        };
        prices.push(ScrapedPrice {
            material,
            variant: variant.into(),
            price,
            currency: "EUR",
            unit: "EUR/g",
            price_kind,
            price_min: None,
            price_max: None,
            confidence: Some(confidence),
            label,
        });
    }
    Ok(HandlerOutcome {
        skip_price_acceptances: false,
        prices,
        acceptances: vec![],
        trader_info: TraderInfo::default(),
        website_alive: true,
        skipped_labels,
        fetch_url: URL.to_owned(),
        status_code: status,
        byte_len: p1.len() + p2.len(),
        published_at: None,
    })
}

/// Map the non-dental fineness rows ("Ankauf 333 Gold", "Ankauf Platin 950").
/// Coin/bar/item rows ("1 Unze …", "… Gramm Goldbarren", "Silber Unzen",
/// "Sovereign", "Dukaten", "Rubel", "Kronen", "Franken", "Mark") quote
/// item prices and skip loudly — no weight division out of labels.
fn grade_for(label: &str) -> Option<(&'static str, &'static str)> {
    let l = label.to_lowercase();
    for item in [
        "unze",
        "gramm",
        "sovereign",
        "dukaten",
        "rubel",
        "kronen",
        "franken",
        "mark",
        "philharmoniker",
        "maple",
        "krügerrand",
        "rand",
        "münze",
        "muenze",
        "münz",
        "vreneli",
        "corona",
        "silberbarren",
    ] {
        if l.contains(item) {
            return None;
        }
    }
    // Do not let an unverified dental grade fall through to a metal substring.
    if l.contains("zahngold") || l.contains("dental") {
        return None;
    }
    if l.contains("platin") {
        return Some(("platin", fineness(&l)));
    }
    if l.contains("palladium") {
        return Some(("palladium", fineness(&l)));
    }
    if l.contains("silber") {
        return Some(("silber", fineness(&l)));
    }
    if l.contains("gold") {
        return Some(("gold", fineness(&l)));
    }
    None
}

/// First fineness run in the label ("Ankauf 585 Gold" → "585").
fn fineness(l: &str) -> &'static str {
    for fin in [
        "999", "986", "959", "950", "925", "916", "900", "835", "800", "750", "585", "500", "375",
        "333",
    ] {
        if l.contains(fin) {
            return fin;
        }
    }
    ""
}

/// The listing prints euro amounts, but no unit. Only assign EUR/g after mapping.
fn parse(html: &str) -> Result<(Vec<(String, f64)>, Vec<String>), IngestError> {
    let start = html
        .find("listing--container")
        .ok_or_else(|| IngestError::Parse {
            url: URL.to_owned(),
            detail: "Produktliste fehlt".to_owned(),
        })?;
    let tail = &html[start..];
    let end = tail
        .find("listing--bottom")
        .ok_or_else(|| IngestError::Parse {
            url: URL.to_owned(),
            detail: "Produktliste unvollständig".to_owned(),
        })?;
    let frag = Html::parse_fragment(&format!("<div>{}</div>", &tail[..end]));
    let box_sel = Selector::parse("div.product--box").expect("valid selector");
    let title_sel = Selector::parse("a.product--title").expect("valid selector");
    let price_sel = Selector::parse("span.price--default").expect("valid selector");
    let mut rows = Vec::new();
    let mut skips = Vec::new();
    for b in frag.select(&box_sel) {
        let label: String = b
            .select(&title_sel)
            .next()
            .map(|el| el.text().collect::<String>())
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let price_text: String = b
            .select(&price_sel)
            .next()
            .map(|el| el.text().collect::<String>())
            .unwrap_or_default();
        if label.is_empty() || label.len() > 120 {
            continue;
        }
        let Some(price) = parse_eur(&price_text) else {
            skips.push(format!(
                "{label} (Preis unverständlich: {})",
                price_text.trim()
            ));
            continue;
        };
        rows.push((label, price));
    }
    if rows.is_empty() {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "Produktliste leer".to_owned(),
        });
    }
    Ok((rows, skips))
}

/// Bespoke contact extraction for THIS impressum only: the `<p>` after
/// "Gesetzliche Anbieterkennung:" ("Dennis Suitner" / "Mühlenbrücke 1" /
/// "23552 Lübeck" / "Telefon:" / "E-Mail:"). Missing anchor → loud error.
fn extract_info(imp: &str) -> Result<TraderInfo, IngestError> {
    let doc = Html::parse_document(imp);
    if !doc
        .root_element()
        .text()
        .collect::<String>()
        .contains("Gesetzliche Anbieterkennung:")
    {
        return Err(IngestError::Parse {
            url: IMPRESSUM_URL.to_owned(),
            detail: "Anbieterkennzeichnung fehlt".to_owned(),
        });
    }
    let p_sel = Selector::parse("p").expect("valid selector");
    let mut lines: Vec<String> = Vec::new();
    for el in doc.select(&p_sel) {
        let ls: Vec<String> = el
            .inner_html()
            .split("<br")
            .map(|s| strip_fragment(s))
            .filter(|s| !s.is_empty())
            .collect();
        if ls.iter().any(|l| l.contains("Suitner")) {
            lines = ls;
            break;
        }
    }
    let (mut street, mut postcode, mut city) = (String::new(), String::new(), String::new());
    let (mut phone, mut email) = (String::new(), String::new());
    for (k, line) in lines.iter().enumerate() {
        let mut it = line.split_whitespace();
        if let (Some(pc), Some(ci)) = (it.next(), it.next()) {
            if pc.len() == 5 && pc.chars().all(|c| c.is_ascii_digit()) {
                postcode = pc.to_owned();
                city = ci.to_owned();
                if k > 0 {
                    street = lines[k - 1].clone();
                }
                continue;
            }
        }
        if let Some(v) = line.strip_prefix("Telefon:") {
            phone = v.trim().to_owned();
        } else if let Some(v) = line.strip_prefix("E-Mail:") {
            email = v.trim().to_owned();
        }
    }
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

/// Strip tags from a `<br`-split fragment (drop up to the first '>').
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
    use super::{grade_for, parse, parse_outcome, ScrapedPrice, SLUG, URL};
    use schrott_mcp_store::PriceRow;

    // Real Shopware box shape (title + price spans), trimmed to 3 boxes.
    const FIXTURE: &str = "<div class=\"listing--container\"><div class=\"listing\">\
        <div class=\"product--box\"><a class=\"product--title\" title=\"Ankauf 585 Gold\">Ankauf 585 Gold</a>\
        <span class=\"price--default is--nowrap\"> 68,01&nbsp;&euro; * </span></div>\
        <div class=\"product--box\"><a class=\"product--title\" title=\"Ankauf 1 Unze Feingold Krügerrand\">Ankauf 1 Unze Feingold Krügerrand</a>\
        <span class=\"price--default is--nowrap\"> 3.677,90&nbsp;&euro; * </span></div>\
        <div class=\"product--box\"><a class=\"product--title\" title=\"Ankauf Platin 950\">Ankauf Platin 950</a>\
        <span class=\"price--default is--nowrap\"> 42,07&nbsp;&euro; * </span></div>\
        </div></div><div class=\"listing--bottom\"></div>";

    // Synthetic listing amounts for classification only; not source quotations.
    const DENTAL: &str = "<div class='listing--container'>\
        <div class='product--box'><a class='product--title'>Ankauf Zahngold (ohne Zähne)</a>\
        <span class='price--default'>1,23 €</span></div>\
        <div class='product--box'><a class='product--title'>Ankauf Zahngold (ohne Zähne) gelb</a>\
        <span class='price--default'>1,23 €</span></div></div><div class='listing--bottom'></div>";

    #[test]
    fn boxes_parse_with_amounts() {
        let (rows, skips) = parse(FIXTURE).expect("parses");
        assert_eq!(rows.len(), 3);
        assert!(skips.is_empty());
        assert_eq!(rows[0], ("Ankauf 585 Gold".to_owned(), 68.01));
        assert_eq!(rows[1].1, 3677.9);
        assert_eq!(rows[2], ("Ankauf Platin 950".to_owned(), 42.07));
        assert!(parse("<div>Kein Shop hier</div>").is_err());
        assert!(parse("<div class=\"listing--container\">ohne Ende").is_err());
    }

    #[test]
    fn fineness_maps_items_skip() {
        assert_eq!(grade_for("Ankauf 585 Gold"), Some(("gold", "585")));
        assert_eq!(grade_for("Ankauf 916 Gold"), Some(("gold", "916")));
        assert_eq!(grade_for("Ankauf 750 Gold"), Some(("gold", "750")));
        assert_eq!(grade_for("Ankauf 375 Gold"), Some(("gold", "375")));
        assert_eq!(
            grade_for("Ankauf 999 Gold Schmelzware"),
            Some(("gold", "999"))
        );
        assert_eq!(grade_for("Ankauf 925 Silber"), Some(("silber", "925")));
        assert_eq!(grade_for("Ankauf Platin 999"), Some(("platin", "999")));
        assert_eq!(
            grade_for("Ankauf Palladium 999"),
            Some(("palladium", "999"))
        );
        // Item prices, never gram rates.
        for label in [
            "Ankauf 1 Unze Feingold Krügerrand",
            "10 Gramm Goldbarren",
            "1 Gramm Goldbarren",
            "Ankauf Silber Unzen (handelsfähig)",
            "Ankauf 1 Dukaten 986 Gold - Österreich - 1915",
            "Ankauf 1kg Silberbarren",
            "Ankauf 2 Rand Goldmünze - Südafrika",
        ] {
            assert_eq!(grade_for(label), None, "{label}");
        }
    }

    #[test]
    fn only_verified_dental_quote_is_approx() {
        let out = parse_outcome(200, FIXTURE, DENTAL).unwrap();
        assert_eq!(out.prices.len(), 3);
        for (label, material, variant, amount, kind, confidence) in [
            (
                "Ankauf Zahngold (ohne Zähne)",
                "zahngold",
                "",
                1.23,
                "approx",
                0.5,
            ),
            ("Ankauf 585 Gold", "gold", "585", 68.01, "exact", 1.0),
            ("Ankauf Platin 950", "platin", "950", 42.07, "exact", 1.0),
        ] {
            let p = out.prices.iter().find(|p| p.label == label).unwrap();
            assert_eq!(
                (p.material, p.variant.as_ref(), p.price),
                (material, variant, amount)
            );
            assert_eq!((p.currency, p.unit, p.price_kind), ("EUR", "EUR/g", kind));
            assert_eq!(
                (p.price_min, p.price_max, p.confidence),
                (None, None, Some(confidence))
            );
        }
        assert_eq!(out.skipped_labels.len(), 2);
        for label in [
            "Ankauf 1 Unze Feingold Krügerrand",
            "Ankauf Zahngold (ohne Zähne) gelb",
        ] {
            assert!(out
                .skipped_labels
                .iter()
                .any(|s| s.starts_with(label) && !s.contains("EUR/g")));
        }
    }

    fn check_reclassification_scope(old: &PriceRow, quote: &ScrapedPrice) {
        use crate::traders::suitner_dental_reclassification as applies;
        const FOREIGN: &str = "https://example.invalid/preise";
        assert!(applies(SLUG, URL, old, quote));
        assert!(!applies("other-trader", URL, old, quote));
        assert!(!applies(SLUG, FOREIGN, old, quote));

        let old_cases: [fn(&mut PriceRow); 4] = [
            |p| p.source_url = FOREIGN.into(),
            |p| p.source_type = "other".into(),
            |p| p.published = false,
            |p| p.price_kind = "approx".into(),
        ];
        for change in old_cases {
            let mut previous = old.clone();
            change(&mut previous);
            assert!(!applies(SLUG, URL, &previous, quote), "{previous:?}");
        }
        let new_cases: [fn(&mut ScrapedPrice); 4] = [
            |p| p.material = "gold",
            |p| p.variant = "gelb".into(),
            |p| p.label.push_str(" gelb"),
            |p| p.price_kind = "exact",
        ];
        for change in new_cases {
            let mut other = quote.clone();
            change(&mut other);
            assert!(!applies(SLUG, URL, old, &other), "{other:?}");
        }
    }

    #[tokio::test]
    async fn dental_correction_preserves_history_on_repeat() {
        use crate::traders::{record_outcome, RecordOutcome};
        use schrott_mcp_store::{InternalDb, PublicDb};

        let dir = crate::test_support::TempDbDir::new("suitner-dental");
        let public = PublicDb::open(dir.path()).unwrap();
        let internal = InternalDb::open(dir.path()).unwrap();
        crate::seed_metadata(&public).unwrap();
        let trader = public.find_trader_id(SLUG).unwrap().unwrap();
        let material = public.find_material_id("zahngold").unwrap().unwrap();
        let current = || {
            public
                .current_price_for(trader, material, "")
                .unwrap()
                .unwrap()
        };

        let corrected = parse_outcome(200, DENTAL, DENTAL).unwrap();
        assert_eq!(corrected.prices.len(), 1);
        let mut legacy = corrected.clone();
        legacy.prices[0].price_kind = "exact";
        legacy.prices[0].confidence = Some(1.0);
        let start = "2026-01-01T00:00:00Z".parse().unwrap();
        let legacy = RecordOutcome::Observation(legacy);
        record_outcome(&public, &internal, SLUG, &legacy, &start)
            .await
            .unwrap();
        let old = current();
        assert_eq!(old.price_kind, "exact");
        let extra =
            |row: &PriceRow| serde_json::from_str::<serde_json::Value>(&row.extra_json).unwrap();
        assert_eq!(extra(&old)["map_v"], 2);
        check_reclassification_scope(&old, &corrected.prices[0]);

        let observation = RecordOutcome::Observation(corrected);
        let mut approx_id = None;
        for hours in [6, 12] {
            let at = start + chrono::Duration::hours(hours);
            let summary = record_outcome(&public, &internal, SLUG, &observation, &at)
                .await
                .unwrap();
            assert_eq!(summary.recorded, 1);
            let row = current();
            assert_eq!((row.price, row.price_kind.as_str()), (old.price, "approx"));
            assert_ne!(row.id, old.id);
            assert_eq!(row.id, *approx_id.get_or_insert(row.id));
            assert_eq!(row.observed_at, at.to_rfc3339());
            assert_eq!(row.published_at, None);
            assert!(extra(&row).get("published_at_basis").is_none());
            assert_eq!(
                public.price_history(trader, material, "", 3).unwrap(),
                [row, old.clone()]
            );
        }

        // A later amount change between two average quotes is comparable again.
        let changed = DENTAL.replace("1,23", "2,34");
        let next = RecordOutcome::Observation(parse_outcome(200, &changed, &changed).unwrap());
        let at = start + chrono::Duration::days(1);
        record_outcome(&public, &internal, SLUG, &next, &at)
            .await
            .unwrap();
        let row = current();
        assert_eq!(row.price, 2.34);
        assert_eq!(row.published_at, Some(at.to_rfc3339()));
        assert_eq!(extra(&row)["published_at_basis"], "observed_price_change");

        // The same exact → approx transition must not suppress a page-stated date.
        let at = at + chrono::Duration::days(1);
        record_outcome(&public, &internal, SLUG, &legacy, &at)
            .await
            .unwrap();
        assert_eq!(current().price_kind, "exact");
        let stated = "2025-12-30T00:00:00+00:00";
        let mut dated = observation.observation().clone();
        dated.published_at = Some(stated.into());
        let dated = RecordOutcome::Observation(dated);
        let at = at + chrono::Duration::hours(6);
        record_outcome(&public, &internal, SLUG, &dated, &at)
            .await
            .unwrap();
        let row = current();
        assert_eq!(row.price_kind, "approx");
        assert_eq!(row.published_at.as_deref(), Some(stated));
        assert_eq!(extra(&row)["published_at_basis"], "page_stated");
    }

    #[test]
    fn impressum_anbieterkennzeichnung() {
        let imp = "<h1>Impressum</h1><p>Gesetzliche Anbieterkennung:</p>\
            <p><strong>Dennis Suitner</strong><br>TraveAntik Travemünde e.K.<br>Mühlenbrücke 1<br>\
            23552 Lübeck<br>Deutschland<br>Telefon: 0451 73993<br>E-Mail: info@edelmetallhandel-luebeck.de<br></p>";
        let info = super::extract_info(imp).expect("parses");
        assert_eq!(info.street, "Mühlenbrücke 1");
        assert_eq!(info.postcode, "23552");
        assert_eq!(info.city, "Lübeck");
        assert_eq!(info.phone, "0451 73993");
        assert_eq!(info.email, "info@edelmetallhandel-luebeck.de");
        assert!(super::extract_info("<p>Neu hier</p>").is_err());
    }
}
