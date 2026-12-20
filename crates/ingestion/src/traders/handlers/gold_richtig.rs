//! GOLD richtig (Peter Zytelewski), Sulzbach: JS case — no static prices.
//! The "Unsere aktuellen Ankaufspreise" block ships placeholders only
//! (`<strong data-home-rate="gold-750">–</strong>`, `aria-busy="true"`;
//! the Gold-/Silber-Ankaufrechner pages likewise show "Rechner wird
//! geladen …" and "Kursgrundlage Feingold: –"). Prices appear only after
//! JS execution, so nothing is calculated or faked here: this handler is
//! contact + acceptance only (esh.rs pattern).
//!
//! Static acceptance evidence comes from the alloy chips
//! (`span.home-rate-alloy`: "750 Gold", "585 Gold", "333 Gold", "999
//! Silber") and the condition categories (`div.home-rates-percent-item`:
//! "Goldmünzen & Barren", "Tragbarer Goldschmuck", "Altgold, Zahngold &
//! Bruchgold"). Chips supply fineness conditions; the mixed category fans
//! out to gold + zahngold. All mapped alternatives and their source labels
//! are retained in one acceptance per material (the store's key). Later
//! unqualified category names stay loud skips, not inferred metal evidence.

use scraper::{ElementRef, Html, Node, Selector};

use super::super::{fetch_text, Handler, HandlerOutcome, Schedule, ScrapedAcceptance, TraderInfo};
use crate::IngestError;

pub const SLUG: &str = "sl-sulzbach-66280-gold-richtig-peter-zytelewski";
/// Bespoke, live-verified impressum URL. A move fails the step
/// loudly (fix the URL) — never guessed, never shared.
pub const IMPRESSUM_URL: &str = "https://www.sulzbach-goldankauf.de/impressum.html";

pub const URL: &str = "https://www.sulzbach-goldankauf.de/";
/// History: the rates block used to live at goldpit.de/gold-ankaufrechner.html
/// (30.09.2026: domain repurposed as marketplace, rechner 404). The trader's
/// own homepage carries the identical static block, live-verified.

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
    let (labels, mut skipped_labels) = parse(&html)?;
    let acceptances = map_acceptances(&labels, &mut skipped_labels);
    // Impressum failure fails the whole step on purpose: a moved contact
    // page means the site changed and needs eyeballs before we trust
    // anything from it again.
    let (_, imp_html) = fetch_text(client, IMPRESSUM_URL).await?;
    let trader_info = extract_info(&imp_html)?;
    Ok(HandlerOutcome {
        skip_price_acceptances: false,
        prices: vec![],
        acceptances,
        trader_info,
        // The storefront URL is not the stored Goldpit URL. Do not mark the
        // stored website active or refresh its check timestamp from this fetch.
        website_alive: false,
        skipped_labels,
        fetch_url: URL.to_owned(),
        status_code: status,
        byte_len: html.len(),
        published_at: None,
    })
}

/// The store has one acceptance per trader/material, not per fineness or
/// category. Preserve the mapped alternatives together instead of letting
/// the recorder overwrite the same key repeatedly. Canonical ordering also
/// prevents timestamp churn when the source reorders otherwise equal labels.
fn map_acceptances(labels: &[String], skipped_labels: &mut Vec<String>) -> Vec<ScrapedAcceptance> {
    use std::collections::{BTreeMap, BTreeSet};

    let mut grouped: BTreeMap<_, (BTreeSet<_>, BTreeSet<_>)> = BTreeMap::new();
    for label in labels {
        match grade_for(label) {
            Some(materials) => {
                for (material, condition) in materials {
                    let (conditions, source_labels) = grouped.entry(material).or_default();
                    if !condition.is_empty() {
                        conditions.insert(condition);
                    }
                    source_labels.insert(label.as_str());
                }
            }
            // No catalog material for precious metal: loud skip, kept
            // for traceability.
            None => skipped_labels.push(format!("{label} (kein Katalogmaterial: Edelmetall)")),
        }
    }
    grouped
        .into_iter()
        .map(|(material, (conditions, labels))| ScrapedAcceptance {
            material,
            conditions: conditions.into_iter().collect::<Vec<_>>().join("; "),
            label: labels.into_iter().collect::<Vec<_>>().join("; "),
        })
        .collect()
}

/// Explicit label → acceptances. Alloy chips map to fineness conditions
/// ("750 Gold" → `gold`/`750`, "999 Silber" → `silber`/`999`); the mixed
/// "Altgold, Zahngold & Bruchgold" category fans out to gold + zahngold
/// with the raw label as conditions. Anything else skips loudly.
fn grade_for(label: &str) -> Option<Vec<(&'static str, &'static str)>> {
    let l = label.to_lowercase();
    // Mixed category first: it names both metals, so it fans out.
    // (The raw label rides in the acceptance record itself.)
    if l.contains("altgold") {
        return Some(vec![
            ("gold", "Altgold & Bruchgold"),
            ("zahngold", "Dentalgold"),
        ]);
    }
    if l.contains("zahngold") {
        return Some(vec![("zahngold", "")]);
    }
    if l.contains("goldmünzen") || l.contains("barren") {
        return Some(vec![("gold", "Münzen & Barren")]);
    }
    if l.contains("schmuck") {
        return Some(vec![("gold", "Schmuck")]);
    }
    if l.contains("silber") {
        return Some(vec![("silber", fineness(&l))]);
    }
    if l.contains("gold") {
        return Some(vec![("gold", fineness(&l))]);
    }
    None
}

/// First fineness run in the label ("750 Gold" → "750").
fn fineness(l: &str) -> &'static str {
    for fin in ["999", "916", "900", "875", "750", "585", "375", "333"] {
        if l.contains(fin) {
            return fin;
        }
    }
    ""
}

/// Parse the static acceptance evidence in the rates window between
/// the purchase-price heading and "Kursgrundlage". Returns
/// (labels, js_notes): the JS placeholder cells carry no prices, so the
/// JS-only state is reported as one loud note, never a faked row.
fn parse(html: &str) -> Result<(Vec<String>, Vec<String>), IngestError> {
    // The heading was renamed ("Unsere aktuellen Ankaufspreise" ->
    // "Unsere aktuellen Gold-Ankaufspreise"), so the window opens at the
    // heading that mentions the purchase prices - not at a fixed string.
    let doc = Html::parse_document(html);
    let h2_sel = Selector::parse("h2").expect("valid selector");
    let heading = doc
        .select(&h2_sel)
        .find(|el| el.text().collect::<String>().contains("Ankaufspreise"))
        .ok_or_else(|| IngestError::Parse {
            url: URL.to_owned(),
            detail: "Ankaufsblock fehlt".to_owned(),
        })?;
    let heading_text = heading.text().collect::<String>();
    let start = html
        .find(heading_text.trim())
        .ok_or_else(|| IngestError::Parse {
            url: URL.to_owned(),
            detail: "Ankaufsblock fehlt".to_owned(),
        })?;
    let tail = &html[start..];
    let end = tail
        .find("Kursgrundlage")
        .ok_or_else(|| IngestError::Parse {
            url: URL.to_owned(),
            detail: "Ankaufsblock unvollständig".to_owned(),
        })?;
    let window = &tail[..end];
    let frag = Html::parse_fragment(&format!("<div>{window}</div>"));
    let alloy_sel = Selector::parse("span.home-rate-alloy").expect("valid selector");
    let cat_sel = Selector::parse("div.home-rates-percent-item > span").expect("valid selector");
    let rate_sel = Selector::parse("strong[data-home-rate]").expect("valid selector");
    let mut labels = Vec::new();
    for el in frag.select(&alloy_sel).chain(frag.select(&cat_sel)) {
        let t = el
            .text()
            .collect::<String>()
            .replace(['\u{a0}'], " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if !t.is_empty() && t.len() <= 120 && !labels.contains(&t) {
            labels.push(t);
        }
    }
    if labels.is_empty() {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "Annahmeliste leer".to_owned(),
        });
    }
    // JS evidence: rate cells hold "–" until the calculator script runs.
    let mut js_notes = Vec::new();
    let values: Vec<String> = frag
        .select(&rate_sel)
        .map(|el| el.text().collect::<String>().trim().to_owned())
        .collect();
    if !values.is_empty() && values.iter().all(|v| v == "–" || v == "-" || v.is_empty()) {
        js_notes.push(
            "Ankaufspreise nur per JS-Rechner (data-home-rate ohne statischen Wert), keine Grammpreise übernommen"
                .to_owned(),
        );
    }
    Ok((labels, js_notes))
}

/// Only the provider slot of this Impressum. On 18.12.2026 the site's
/// storefront and this card showed the same address. The current card has
/// `h3.t` followed directly by `p.p` (name, street, locality, country); the
/// legacy card had the marked span after the operator's name. Do not mix the
/// layouts or look for a usable address elsewhere on the page.
fn extract_info(imp: &str) -> Result<TraderInfo, IngestError> {
    const PROVIDER: &str = "Peter Zytelewski";
    const HEADING: &str = "Angaben gemäß § 5 Digitale-Dienste-Gesetz (DDG)";
    let fail = |detail: &str| IngestError::Parse {
        url: IMPRESSUM_URL.to_owned(),
        detail: detail.to_owned(),
    };
    let malformed = || fail("Adress-Block unvollständig oder ungültig");
    let ambiguous = || fail("Adress-Block mehrdeutig oder abweichend");
    let invalid_contacts = || fail("Kontakt-Block mehrdeutig oder ungültig");
    let doc = Html::parse_document(imp);
    let provider = Selector::parse("[data-impressum-module=\"anbieter\"]").expect("valid selector");
    let mut cards = doc.select(&provider);
    let card = cards.next().ok_or_else(|| fail("Anbieter-Block fehlt"))?;
    if cards.next().is_some() {
        return Err(fail("Anbieter-Block mehrdeutig"));
    }
    let ancestors = || card.ancestors().filter_map(ElementRef::wrap);
    // Stick to the observed containers. A card inside a dialog, template,
    // collapsed details, etc. is not the provider slot, even if unique.
    if card.value().name() != "div"
        || !has_class(card, "card")
        || ancestors().any(|el| {
            !matches!(
                el.value().name(),
                "html" | "body" | "main" | "div" | "aside"
            ) || outside_provider_layout(el)
        })
        // scraper's descendent_elements() includes the card itself.
        || card.descendent_elements().any(outside_provider_layout)
        || card
            .children()
            .any(|n| !n.value().is_element() && !layout_space(n.value()))
    {
        return Err(fail("Anbieter-Block hat unerwartete Struktur"));
    }
    let mut blocks = card.child_elements();
    let heading = blocks
        .next()
        .filter(|el| el.value().name() == "h3" && el.child_elements().next().is_none())
        .filter(|el| normalize(&el.text().collect::<String>()) == HEADING)
        .ok_or_else(|| fail("Anbieter-Überschrift fehlt"))?;
    let primary = blocks
        .next()
        .filter(|el| el.value().name() == "p")
        .ok_or_else(|| fail("Adress-Block fehlt"))?;
    let mut marked = card
        .descendent_elements()
        .filter(|el| el.attr("data-contact-address-html").is_some());
    let legacy = marked.next();
    if marked.next().is_some() {
        return Err(fail("Adress-Block mehrdeutig"));
    }

    let (address, contact_paragraph) = if let Some(span) = legacy {
        let mut content = primary.children().filter(|n| !layout_space(n.value()));
        let name = content.next().and_then(ElementRef::wrap);
        if !name.is_some_and(|el| {
            el.value().name() == "span"
                && el.child_elements().next().is_none()
                && normalize(&el.text().collect::<String>()) == PROVIDER
        }) {
            return Err(fail("Anbietername fehlt oder weicht ab"));
        }
        if content
            .next()
            .and_then(ElementRef::wrap)
            .is_none_or(|el| el.value().name() != "br")
            || span.value().name() != "span"
            || content.next().and_then(ElementRef::wrap) != Some(span)
            || blocks.next().is_some()
        {
            return Err(ambiguous());
        }
        (span, Some(primary))
    } else {
        if !ancestors().any(|el| el.value().name() == "main")
            || !has_class(heading, "t")
            || !has_class(primary, "p")
        {
            return Err(fail("Adress-Block fehlt"));
        }
        // Only this optional sibling can be a contact paragraph, never an
        // alternative address. Its lines are checked before using the address.
        let contacts = blocks.next();
        if contacts.is_some_and(|el| el.value().name() != "p" || !has_class(el, "p"))
            || blocks.next().is_some()
        {
            return Err(ambiguous());
        }
        (primary, contacts)
    };

    let (mut info, accepted_markers) = match contact_paragraph {
        Some(paragraph) => read_contact_slot(paragraph, legacy).ok_or_else(invalid_contacts)?,
        None => (TraderInfo::default(), 0),
    };
    if card
        .descendent_elements()
        .filter(|el| {
            el.attr("data-setting-text")
                .and_then(contact_marker)
                .is_some()
        })
        .count()
        != accepted_markers
    {
        return Err(invalid_contacts());
    }

    let lines = address_lines(address).ok_or_else(malformed)?;
    let (street, locality) = match (legacy.is_some(), lines.as_slice()) {
        (true, [street, locality]) => (street, locality),
        (false, [name, street, locality, country]) if country == "Deutschland" => {
            if name != PROVIDER {
                return Err(fail("Anbietername fehlt oder weicht ab"));
            }
            (street, locality)
        }
        _ => return Err(malformed()),
    };
    let has_street_and_number = street.split_once(' ').is_some_and(|(name, number)| {
        name.strip_suffix("str.")
            .or_else(|| name.strip_suffix("straße"))
            .is_some_and(|stem| !stem.is_empty() && stem.chars().all(char::is_alphabetic))
            && !number.is_empty()
            && number.bytes().all(|b| b.is_ascii_digit())
    });
    let (postcode, city) = locality.split_once(' ').ok_or_else(malformed)?;
    if !has_street_and_number
        || postcode != "66280"
        || !matches!(
            (legacy.is_some(), city),
            (_, "Sulzbach") | (true, "Sulzbach / Saar")
        )
    {
        return Err(malformed());
    }
    info.street.clone_from(street);
    info.postcode = postcode.to_owned();
    info.city = city.to_owned();
    Ok(info)
}

fn has_class(el: ElementRef<'_>, class: &str) -> bool {
    el.value().classes().any(|c| c == class)
}

fn outside_provider_layout(el: ElementRef<'_>) -> bool {
    // Neither provider layout overrides native roles. In particular a div
    // with role="contentinfo" is a footer, not a source of trader details.
    el.attr("role").is_some()
        || el.attr("hidden").is_some()
        || el.attr("inert").is_some()
        || el.attr("popover").is_some()
        || el
            .attr("aria-hidden")
            .is_some_and(|value| value.trim().eq_ignore_ascii_case("true"))
        // This is a structural check, not a CSS renderer. Unknown classes
        // and inline styles are outside the two checked layouts.
        || el.attr("style").is_some_and(|value| !value.trim().is_empty())
        || el.value().classes().any(|class| {
            !matches!(
                class,
                "page" | "main" | "main-pad" | "hero" | "panel" | "inner" | "section" | "grid"
                    | "card" | "t" | "p" | "textlink"
            )
        })
}

fn layout_space(node: &Node) -> bool {
    node.is_comment() || node.as_text().is_some_and(|text| text.trim().is_empty())
}

fn normalize(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn address_lines(el: ElementRef<'_>) -> Option<Vec<String>> {
    let mut lines = vec![String::new()];
    for child in el.children() {
        match child.value() {
            Node::Text(text) => lines.last_mut().expect("at least one line").push_str(text),
            Node::Element(el) if el.name() == "br" => lines.push(String::new()),
            Node::Comment(_) => {}
            _ => return None,
        }
    }
    Some(lines.iter().map(|line| normalize(line)).collect())
}

// Labels, old bindings, and link schemes for this provider card only.
const CONTACT_FIELDS: [(&str, &str, &str); 3] = [
    ("E-Mail:", "firma.email", "mailto:"),
    ("Festnetz:", "firma.festnetz", "tel:"),
    ("Mobiltelefon:", "firma.mobil", "tel:"),
];

fn contact_marker(key: &str) -> Option<usize> {
    CONTACT_FIELDS
        .iter()
        .position(|&(_, marker, _)| marker == key)
}

/// The new sibling contains labelled links; only the legacy tail can provide
/// contact values, from its explicitly marked direct links or spans.
fn read_contact_slot(
    paragraph: ElementRef<'_>,
    after_address: Option<ElementRef<'_>>,
) -> Option<(TraderInfo, usize)> {
    let mut children = paragraph.children();
    if let Some(address) = after_address {
        children.find(|node| ElementRef::wrap(*node) == Some(address))?;
    }
    let mut label = None;
    let mut line_complete = false;
    let mut seen = [false; CONTACT_FIELDS.len()];
    let mut info = TraderInfo::default();
    let mut accepted_markers = 0;
    for node in children.filter(|node| !layout_space(node.value())) {
        if let Some(text) = node.value().as_text() {
            if line_complete || label.is_some() {
                return None;
            }
            label = Some(
                CONTACT_FIELDS
                    .iter()
                    .position(|&(name, _, _)| name == text.trim())?,
            );
            continue;
        }
        let element = ElementRef::wrap(node)?;
        let (tag, marker) = (element.value().name(), element.attr("data-setting-text"));
        if tag == "br" && marker.is_none() && label.is_none() {
            line_complete = false;
            continue;
        }
        if line_complete || element.child_elements().next().is_some() {
            return None;
        }
        let field = match (tag, marker, after_address.is_some()) {
            ("a" | "span", Some(key), true) => contact_marker(key)?,
            ("a", None, _) => label?,
            _ => return None,
        };
        if label.take().is_some_and(|expected| expected != field) || seen[field] {
            return None;
        }
        let (_, key, scheme) = CONTACT_FIELDS[field];
        if element
            .attr("data-setting-href")
            .is_some_and(|binding| binding.strip_suffix("Href") != Some(key))
        {
            return None;
        }
        let visible = normalize(&element.text().collect::<String>());
        let target = match element.attr("href") {
            Some(href) if tag == "a" => href.strip_prefix(scheme)?,
            None if marker.is_some() => &visible,
            _ => return None,
        };
        if !contact_matches(scheme, &visible, target) {
            return None;
        }
        if marker.is_some() {
            accepted_markers += 1;
            match key {
                "firma.email" => info.email = visible,
                "firma.festnetz" => info.phone = visible,
                _ => {}
            }
        }
        seen[field] = true;
        line_complete = true;
    }
    (label.is_none() && (after_address.is_some() || seen.into_iter().any(|field| field)))
        .then_some((info, accepted_markers))
}

// Never pick one side of a disagreement between a label and its link.
fn contact_matches(scheme: &str, visible: &str, target: &str) -> bool {
    if scheme == "tel:" {
        return phone_key(visible).is_some_and(|key| phone_key(target) == Some(key));
    }
    // Only a single plain recipient, optionally with a simple subject. Do
    // not silently discard additional recipients or other mailto headers.
    let recipient = match target.split_once('?') {
        None => target,
        Some((recipient, query)) => {
            if !query.strip_prefix("subject=").is_some_and(|subject| {
                subject
                    .replace("%20", " ")
                    .chars()
                    .all(|c| c.is_alphanumeric() || " +_-.,".contains(c))
            }) {
                return false;
            }
            recipient
        }
    };
    visible.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty()
            && !local.starts_with('.')
            && !local.ends_with('.')
            && !local.contains("..")
            && local
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
            && domain.contains('.')
            && domain.split('.').all(|part| {
                !part.is_empty()
                    && !part.starts_with('-')
                    && !part.ends_with('-')
                    && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
            && recipient
                .split_once('@')
                .is_some_and(|(name, host)| local == name && domain.eq_ignore_ascii_case(host))
    })
}

/// German trunk or country prefix; at most one area/subscriber separator.
/// Do not concatenate an arbitrary list of numbers into a single contact.
fn phone_key(value: &str) -> Option<String> {
    let national = if let Some(rest) = value
        .strip_prefix("+49")
        .or_else(|| value.strip_prefix("0049"))
    {
        let rest = rest.trim_start();
        rest.strip_prefix("(0)").unwrap_or(rest).trim_start()
    } else {
        value.strip_prefix('0')?
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let key = match national.split_once([' ', '-', '/']) {
        Some((area, number)) if (2..=5).contains(&area.len()) && digits(area) && digits(number) => {
            // Even the first group could already be a whole national number.
            if area.len() >= 5 && number.starts_with('0') && number.len() >= 6 {
                return None;
            }
            format!("{area}{number}")
        }
        None if digits(national) => national.to_owned(),
        _ => return None,
    };
    (5..=13).contains(&key.len()).then_some(key)
}

#[cfg(test)]
mod tests {
    use super::{grade_for, parse};

    /// The live page of 07.11.2026: the heading now reads "Unsere aktuellen
    /// Gold-Ankaufspreise" (it was "Unsere aktuellen Ankaufspreise").
    const LIVE: &str = include_str!("fixtures/gold_richtig_20261107.html");

    // Real shape of the live rates block (data-home-rate placeholders
    // with "–", alloy chips, percent categories), trimmed.
    const FIXTURE: &str = "<h2>Unsere aktuellen Ankaufspreise</h2>\
        <div class=\"home-rates-grid\" role=\"list\">\
        <div class=\"home-rate-item\"><span class=\"home-rate-alloy\">750 Gold</span>\
        <span class=\"home-rate-value\">bis zu <strong data-home-rate=\"gold-750\">–</strong></span></div>\
        <div class=\"home-rate-item\"><span class=\"home-rate-alloy\">999 Silber</span>\
        <span class=\"home-rate-value\">bis zu <strong data-home-rate=\"silver-999\">–</strong></span></div>\
        </div><div class=\"home-rates-percentages-grid\" role=\"list\">\
        <div class=\"home-rates-percent-item\"><span>Goldmünzen &amp; Barren</span>\
        <strong data-home-gold-percent=\"anlagegold\">–</strong></div>\
        <div class=\"home-rates-percent-item\"><span>Altgold, Zahngold &amp; Bruchgold</span>\
        <strong data-home-gold-percent=\"altgold\">–</strong></div>\
        </div><div class=\"home-rates-stand\">Kursgrundlage</div>";

    #[test]
    fn die_live_seite_vom_07_11_2026_wird_geparst() {
        // The renamed heading must not break the acceptance evidence.
        let (labels, notes) = parse(LIVE).expect("parses");
        assert!(!labels.is_empty(), "no acceptance labels");
        assert!(labels.iter().any(|l| l.contains("750 Gold")), "{labels:?}");
        // The JS-only state stays a loud note, never a faked price.
        assert!(!notes.is_empty(), "the JS state must be reported");
    }

    #[test]
    fn acceptance_labels_and_js_note() {
        let (labels, notes) = parse(FIXTURE).expect("parses");
        assert_eq!(labels.len(), 4);
        assert!(labels.contains(&"750 Gold".to_owned()));
        assert!(labels.contains(&"999 Silber".to_owned()));
        assert!(labels.contains(&"Goldmünzen & Barren".to_owned()));
        assert!(labels.contains(&"Altgold, Zahngold & Bruchgold".to_owned()));
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains("JS-Rechner"));
        assert!(parse("<div>Redesign ohne Block</div>").is_err());
        assert!(parse("<div>Unsere aktuellen Ankaufspreise ohne Ende").is_err());
    }

    #[test]
    fn fineness_variants_and_fanout() {
        assert_eq!(grade_for("750 Gold"), Some(vec![("gold", "750")]));
        assert_eq!(grade_for("585 Gold"), Some(vec![("gold", "585")]));
        assert_eq!(grade_for("333 Gold"), Some(vec![("gold", "333")]));
        assert_eq!(grade_for("999 Silber"), Some(vec![("silber", "999")]));
        assert_eq!(
            grade_for("Goldmünzen & Barren"),
            Some(vec![("gold", "Münzen & Barren")])
        );
        assert_eq!(
            grade_for("Tragbarer Goldschmuck"),
            Some(vec![("gold", "Schmuck")])
        );
        assert_eq!(
            grade_for("Altgold, Zahngold & Bruchgold"),
            Some(vec![
                ("gold", "Altgold & Bruchgold"),
                ("zahngold", "Dentalgold"),
            ])
        );
        assert_eq!(grade_for("Ankaufsbedingungen"), None);
    }

    #[test]
    fn acceptance_alternatives_are_unique_and_order_independent() {
        let (mut labels, mut skipped) = parse(LIVE).unwrap();
        let expected = vec![
            (
                "gold",
                "333; 585; 750; Altgold & Bruchgold; Münzen & Barren; Schmuck".to_owned(),
                "333 Gold; 585 Gold; 750 Gold; Altgold, Zahngold & Bruchgold; Goldmünzen & Barren; Tragbarer Goldschmuck".to_owned(),
            ),
            ("zahngold", "Dentalgold".to_owned(), "Altgold, Zahngold & Bruchgold".to_owned()),
        ];
        labels.extend(["750 Gold".into(), "Platin".into()]);
        let mapped = super::map_acceptances(&labels, &mut skipped);
        assert_eq!(
            mapped
                .iter()
                .map(|a| (a.material, a.conditions.clone(), a.label.clone()))
                .collect::<Vec<_>>(),
            expected
        );
        assert!(skipped
            .iter()
            .any(|label| label == "Platin (kein Katalogmaterial: Edelmetall)"));
        labels.reverse();
        let reordered = super::map_acceptances(&labels, &mut Vec::new());
        assert_eq!(
            reordered
                .iter()
                .map(|a| (a.material, a.conditions.clone(), a.label.clone()))
                .collect::<Vec<_>>(),
            expected
        );
    }

    #[test]
    fn current_unqualified_categories_stay_loud_skips() {
        // Labels in the independently captured 20.12.2026 rates block.
        // Its category names alone do not prove Schmuck or Zahngold.
        let labels = [
            "750 Gold",
            "585 Gold",
            "333 Gold",
            "Barren & Münzen",
            "Tragbar / nutzbar",
            "Defekt / nicht nutzbar",
        ]
        .map(str::to_owned);
        let mut skipped = Vec::new();
        let mapped = super::map_acceptances(&labels, &mut skipped);
        assert_eq!(mapped.len(), 1);
        assert_eq!(mapped[0].material, "gold");
        assert_eq!(mapped[0].conditions, "333; 585; 750; Münzen & Barren");
        assert_eq!(
            skipped,
            [
                "Tragbar / nutzbar (kein Katalogmaterial: Edelmetall)",
                "Defekt / nicht nutzbar (kein Katalogmaterial: Edelmetall)",
            ]
        );
    }

    #[tokio::test]
    async fn recording_keeps_all_conditions_and_repeat_timestamps() {
        use crate::{seed_metadata, test_support::TempDbDir, traders::record};
        use schrott_mcp_store::{InternalDb, PublicDb};

        let dir = TempDbDir::new("gold-richtig-acceptances");
        let public = PublicDb::open(dir.path()).unwrap();
        let internal = InternalDb::open(dir.path()).unwrap();
        seed_metadata(&public).unwrap();
        let trader = public.find_trader_id(super::SLUG).unwrap().unwrap();
        let material = |slug| public.find_material_id(slug).unwrap().unwrap();
        let previous = "2026-12-19T00:00:00+00:00";
        // Synthetic baseline with the three condition values observed in
        // production. No production database is a test input.
        for (slug, conditions) in [
            ("gold", "Münzen & Barren"),
            ("silber", "999"),
            ("zahngold", "Dentalgold"),
        ] {
            public
                .set_acceptance(
                    trader,
                    material(slug),
                    true,
                    conditions,
                    None,
                    None,
                    previous,
                    previous,
                )
                .unwrap();
        }
        let before = public.existing_seed_state(super::SLUG).unwrap().unwrap();
        let (labels, mut skipped_labels) = parse(FIXTURE).unwrap();
        let outcome = super::HandlerOutcome {
            acceptances: super::map_acceptances(&labels, &mut skipped_labels),
            skipped_labels,
            fetch_url: super::URL.into(),
            ..Default::default()
        };
        let now = "2026-12-20T00:00:00Z".parse().unwrap();
        let first = record(&public, &internal, super::SLUG, &outcome, &now)
            .await
            .unwrap();
        assert_eq!(
            public
                .existing_acceptance(trader, material("gold"))
                .unwrap(),
            Some((true, "750; Altgold & Bruchgold; Münzen & Barren".into()))
        );
        assert_eq!(first.accepted, 3);
        assert_eq!(first.recorded, 0);
        assert_eq!(first.skipped, outcome.skipped_labels);
        assert!(first.canaries.is_empty());
        assert_eq!(
            public
                .existing_acceptance(trader, material("silber"))
                .unwrap(),
            Some((true, "999".into()))
        );
        assert_eq!(
            public
                .existing_acceptance(trader, material("zahngold"))
                .unwrap(),
            Some((true, "Dentalgold".into()))
        );
        let rows = || {
            public
                .query_sql(&format!(
                    "SELECT material_id,accepts,conditions,observed_at,updated_at \
                     FROM trader_materials WHERE trader_id={trader} ORDER BY material_id"
                ))
                .unwrap()
                .rows
        };
        let recorded = rows();
        let later = now + chrono::Duration::hours(6);
        let second = record(&public, &internal, super::SLUG, &outcome, &later)
            .await
            .unwrap();
        assert_eq!(second.accepted, 3);
        assert_eq!(second.recorded, 0);
        assert!(second.canaries.is_empty());
        assert_eq!(
            rows(),
            recorded,
            "unchanged scope must not churn timestamps"
        );
        let after = public.existing_seed_state(super::SLUG).unwrap().unwrap();
        assert_eq!(after.street, before.street);
        assert_eq!(after.postcode, before.postcode);
        assert_eq!(after.email, before.email);
        assert_eq!(after.phone, before.phone);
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

    // 18.12.2026: only the verified provider card, with invented street
    // and contact values. Unmarked links are not contact enrichment.
    const CURRENT_ADDRESS: &str =
        r#"<p class="p">Peter Zytelewski<br>Beispielstr. 7<br>66280 Sulzbach<br>Deutschland</p>"#;
    const CURRENT_CONTACTS: &str = r#"<p class="p">
        E-Mail: <a class="textlink" href="mailto:test@example.invalid">test@example.invalid</a><br>
        Festnetz: <a class="textlink" href="tel:+49000000000">0000-000000</a><br>
        Mobiltelefon: <a class="textlink" href="tel:+49000000001">0000-000001</a></p>"#;
    const LEGACY_ADDRESS: &str = r#"<p><span>Peter Zytelewski</span><br>
        <span data-contact-address-html="">Beispielstr. 8<br>66280 Sulzbach / Saar</span><br><br>
        E-Mail: <a data-setting-text="firma.email">alt@example.invalid</a></p>"#;

    fn provider_card(body: &str) -> String {
        format!(
            r#"<main><div class="card" data-impressum-module="anbieter">
            <h3 class="t">Angaben gemäß § 5 Digitale-Dienste-Gesetz (DDG)</h3>
            {body}</div></main>"#
        )
    }

    #[test]
    fn impressum_reads_address_without_contact_markers() {
        for contacts in [CURRENT_CONTACTS, ""] {
            let imp = provider_card(&format!("{CURRENT_ADDRESS}{contacts}"));
            let info = super::extract_info(&imp).expect("liest den Anbieter-Absatz");
            assert_eq!(info.street, "Beispielstr. 7");
            assert_eq!(info.postcode, "66280");
            assert_eq!(info.city, "Sulzbach");
            assert!(info.phone.is_empty());
            assert!(info.email.is_empty());
        }
    }

    fn assert_impressum_error(case: &str, html: &str) {
        assert!(
            matches!(super::extract_info(html), Err(crate::IngestError::Parse { url, .. }) if url == super::IMPRESSUM_URL),
            "{case}: expected an Impressum parse error"
        );
    }

    #[test]
    fn impressum_requires_a_unique_provider_address_slot() {
        let current = provider_card(CURRENT_ADDRESS);
        let legacy = provider_card(LEGACY_ADDRESS);
        let alternative = CURRENT_ADDRESS.replace("Beispielstr. 7", "Musterstr. 8");
        let footer = format!("<footer>{alternative}</footer>");
        for (case, input) in [
            ("duplicate provider blocks", format!("{legacy}{legacy}")),
            ("no provider block", current.replace("anbieter", "kontakt")),
            ("no address", provider_card(CURRENT_CONTACTS)),
            (
                "loose alternative paragraph",
                provider_card(&format!("<section>{alternative}</section>")),
            ),
            (
                "only footer address",
                format!("{}{footer}", provider_card("")),
            ),
            ("provider in footer", current.replace("main>", "footer>")),
            (
                "multiple address paragraphs",
                provider_card(&format!("{CURRENT_ADDRESS}{alternative}")),
            ),
            (
                "conflicting legacy and current paragraphs",
                provider_card(&format!("{LEGACY_ADDRESS}{CURRENT_ADDRESS}")),
            ),
        ] {
            assert_impressum_error(case, &input);
        }
        let info = super::extract_info(&format!("{current}{footer}"))
            .expect("a footer never competes with the anchored provider address");
        assert_eq!(info.street, "Beispielstr. 7");
    }

    #[test]
    fn impressum_rejects_incomplete_or_conflicting_address() {
        for (source, old, new) in [
            (CURRENT_ADDRESS, "Peter Zytelewski", "Andere Person"),
            (CURRENT_ADDRESS, "Peter Zytelewski", ""),
            (CURRENT_ADDRESS, "Beispielstr. 7", "Beispielstr."),
            (
                CURRENT_ADDRESS,
                "Beispielstr. 7",
                "Alternative: Beispielstr. 7",
            ),
            (CURRENT_ADDRESS, "66280 Sulzbach", "6628 Sulzbach"),
            (CURRENT_ADDRESS, "66280 Sulzbach", "12345 Sulzbach"),
            (CURRENT_ADDRESS, "66280 Sulzbach", "66280"),
            (CURRENT_ADDRESS, "66280 Sulzbach", "66280 Musterstadt"),
            (CURRENT_ADDRESS, "<br>Deutschland", ""),
            (LEGACY_ADDRESS, "Peter Zytelewski", "Andere Person"),
            (
                LEGACY_ADDRESS,
                "Beispielstr. 8<br>66280 Sulzbach / Saar",
                "Beispielstr. 8",
            ),
            (
                LEGACY_ADDRESS,
                "</span><br><br>",
                "</span><br><span data-contact-address-html>Musterstr. 9</span><br>",
            ),
        ] {
            assert_impressum_error(new, &provider_card(&source.replace(old, new)));
        }
    }

    const ALT_ADDRESS: &str = "Am Neuen Ufer 12 12345 Musterstadt";

    #[test]
    fn impressum_rejects_an_address_nested_inside_a_current_mail_link() {
        let contacts = r#"<p class="p">E-Mail: <a href="mailto:test@example.invalid">test@example.invalid<span>Am Neuen Ufer 12<br>12345 Musterstadt</span></a></p>"#;
        let imp = provider_card(&format!("{CURRENT_ADDRESS}{contacts}"));
        assert_impressum_error("nested second address in a contact link", &imp);
    }

    #[test]
    fn impressum_rejects_an_address_as_plain_current_phone_link_text() {
        let contacts =
            format!(r#"<p class="p">Festnetz: <a href="tel:+4900000000">{ALT_ADDRESS}</a></p>"#);
        let imp = provider_card(&format!("{CURRENT_ADDRESS}{contacts}"));
        assert_impressum_error("single-line second address in a phone link", &imp);
    }

    #[test]
    fn impressum_preserves_visible_legacy_contact_spans() {
        let body = LEGACY_ADDRESS.replace(
            r#"<a data-setting-text="firma.email">alt@example.invalid</a>"#,
            r#"<span data-setting-text="firma.email">alt@example.invalid</span><br>
            Festnetz: <span data-setting-text="firma.festnetz">0000-000000</span>"#,
        );
        let info = super::extract_info(&provider_card(&body)).expect("reads both marked spans");
        assert_eq!(info.street, "Beispielstr. 8");
        assert_eq!(info.email, "alt@example.invalid");
        assert_eq!(info.phone, "0000-000000");
    }

    #[test]
    fn impressum_rejects_duplicate_legacy_contact_markers() {
        for email in ["different@example.invalid", "alt@example.invalid"] {
            let line = format!(r#"<br>E-Mail: <a data-setting-text="firma.email">{email}</a></p>"#);
            let imp = provider_card(&LEGACY_ADDRESS.replace("</p>", &line));
            assert_impressum_error("conflicting or redundant legacy email marker", &imp);
        }
    }

    #[test]
    fn impressum_rejects_hidden_legacy_contact_markers() {
        for attribute in [
            "hidden",
            r#"aria-hidden="true""#,
            r#"style="display:none""#,
            "inert",
        ] {
            let body = LEGACY_ADDRESS.replace("<a ", &format!("<a {attribute} "));
            assert_impressum_error(attribute, &provider_card(&body));
        }
    }

    #[test]
    fn impressum_rejects_hidden_markup_inside_a_legacy_contact() {
        let body = LEGACY_ADDRESS.replace(
            "alt@example.invalid</a>",
            "alt@example.invalid<span hidden>Am Neuen Ufer 12<br>12345 Musterstadt</span></a>",
        );
        assert_impressum_error("nested hidden contact text", &provider_card(&body));
    }

    #[test]
    fn impressum_rejects_an_address_disguised_as_a_legacy_contact() {
        let body = LEGACY_ADDRESS.replace(
            r#"E-Mail: <a data-setting-text="firma.email">alt@example.invalid</a>"#,
            &format!(r#"Festnetz: <a data-setting-text="firma.festnetz">{ALT_ADDRESS}</a>"#),
        );
        assert_impressum_error(
            "single-line second address under a false marker",
            &provider_card(&body),
        );
    }

    #[test]
    fn impressum_rejects_contact_markers_outside_the_legacy_contact_slot() {
        let body = LEGACY_ADDRESS.replace(
            "<span>Peter Zytelewski",
            r#"<span data-setting-text="firma.email">Peter Zytelewski"#,
        );
        assert_impressum_error("second marker on the operator name", &provider_card(&body));
    }

    #[test]
    fn impressum_rejects_a_provider_in_an_unverified_container() {
        for tag in ["template", "dialog", "details", "canvas"] {
            let imp = provider_card(CURRENT_ADDRESS)
                .replace("<main>", &format!("<main><{tag}>"))
                .replace("</main>", &format!("</{tag}></main>"));
            assert_impressum_error(tag, &imp);
        }
    }

    #[test]
    fn impressum_rejects_a_semantic_footer_in_both_layouts() {
        for address in [CURRENT_ADDRESS, LEGACY_ADDRESS] {
            let card = provider_card(address);
            let footer = card
                .replace("<main>", r#"<main><div role="contentinfo">"#)
                .replace("</main>", "</div></main>");
            assert_impressum_error("provider inside a semantic footer", &footer);
            let footer = card.replace("<div ", r#"<div role="contentinfo" "#);
            assert_impressum_error("provider marked as footer", &footer);
        }
    }

    #[test]
    fn impressum_rejects_a_popover_or_hidden_line_break() {
        for tag in ["<main", "<div", "<h3", "<p", "<span", "<a", "<br"] {
            let imp = provider_card(LEGACY_ADDRESS).replacen(tag, &format!("{tag} popover"), 1);
            assert_impressum_error(tag, &imp);
        }
        let address = CURRENT_ADDRESS.replace("<br>", "<br hidden>");
        assert_impressum_error("hidden break", &provider_card(&address));
    }

    #[test]
    fn impressum_requires_the_same_single_mail_recipient() {
        for target in [
            "anders@example.invalid",
            "alt@example.invalid,other@example.invalid",
            "alt@example.invalid?subject=Goldankauf&amp;cc=other@example.invalid",
        ] {
            let body = LEGACY_ADDRESS.replace("<a ", &format!(r#"<a href="mailto:{target}" "#));
            assert_impressum_error(target, &provider_card(&body));
        }
    }

    #[test]
    fn impressum_preserves_a_marked_mail_link_with_subject() {
        let body = LEGACY_ADDRESS.replace(
            "<a ",
            r#"<a href="mailto:alt@example.invalid?subject=Goldankauf" "#,
        );
        let info = super::extract_info(&provider_card(&body)).expect("single recipient");
        assert_eq!(info.email, "alt@example.invalid");
    }

    fn with_phone(line: &str) -> String {
        provider_card(&LEGACY_ADDRESS.replace("</p>", &format!("<br>Festnetz: {line}</p>")))
    }

    #[test]
    fn impressum_requires_a_single_marked_phone_number() {
        for number in ["030 1234 / 040 5678", "0301234/0405678", "0301234 0405678"] {
            let line = format!(r#"<span data-setting-text="firma.festnetz">{number}</span>"#);
            assert_impressum_error(number, &with_phone(&line));
        }
    }

    #[test]
    fn impressum_compares_phone_links_after_formatting() {
        let link = |target: &str| {
            with_phone(&format!(
                r#"<a href="tel:{target}" data-setting-text="firma.festnetz">030-1234567</a>"#
            ))
        };
        for target in ["+49301234567", "0049301234567", "030/1234567"] {
            let info = super::extract_info(&link(target)).expect("same phone number");
            assert_eq!(info.phone, "030-1234567");
        }
        assert_impressum_error("different phone number", &link("+49401234567"));
    }

    #[test]
    fn impressum_accepts_a_spelled_out_street_in_both_layouts() {
        for source in [CURRENT_ADDRESS, LEGACY_ADDRESS] {
            let body = source.replace("Beispielstr.", "Beispielstraße");
            let info =
                super::extract_info(&provider_card(&body)).expect("reads the spelled-out street");
            assert!(matches!(
                info.street.as_str(),
                "Beispielstraße 7" | "Beispielstraße 8"
            ));
        }
    }

    #[test]
    fn impressum_anbieter_card() {
        let imp = "<div class=\"card\" data-impressum-module=\"anbieter\">\
            <h3>Angaben gemäß § 5 Digitale-Dienste-Gesetz (DDG)</h3><p>\
            <span>Peter Zytelewski</span><br>\
            <span data-contact-address-html=\"\">Bahnhofstr. 9<br>66280 Sulzbach / Saar</span>\
            <br><br>E-Mail: <a data-setting-href=\"firma.emailHref\" \
            data-setting-text=\"firma.email\">mail@sulzbach-goldankauf.de</a>\
            <br>Festnetz: <a data-setting-text=\"firma.festnetz\">06897-9388920</a></p></div>";
        let info = super::extract_info(imp).expect("parses");
        assert_eq!(info.street, "Bahnhofstr. 9");
        assert_eq!(info.postcode, "66280");
        assert_eq!(info.city, "Sulzbach / Saar");
        assert_eq!(info.phone, "06897-9388920");
        assert_eq!(info.email, "mail@sulzbach-goldankauf.de");
        assert!(super::extract_info("<div>Neu hier</div>").is_err());
    }
}
