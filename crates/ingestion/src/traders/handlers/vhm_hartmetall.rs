//! VHM Hartmetall Ankauf (Remscheid): read the price page's own API,
//! `/vhm-preise-aktuell.php`. Each priced grade is a distinct `hartmetall`
//! variant, whether the API publishes fixed EUR/kg prices or ranges.
//! In the tiered format only, the operator may explicitly quote sludge
//! after analysis instead. Never infer that condition from a missing row,
//! or substitute a price from HTML, history or another grade.

use scraper::{ElementRef, Html, Selector};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

use super::super::{
    fetch_text, Handler, HandlerOutcome, Schedule, ScrapedAcceptance, ScrapedPrice, TraderInfo,
};
use crate::IngestError;

pub const SLUG: &str = "nw-remscheid-vhm-hartmetall-ankauf";
/// Bespoke, live-verified impressum URL (the site's own `/impressum` link).
/// A move fails the step loudly — never guessed, never shared.
pub const IMPRESSUM_URL: &str = "https://www.vhm-hartmetall.de/impressum";

pub const URL: &str = "https://www.vhm-hartmetall.de/aktueller-hartmetall-preis";
pub const API_URL: &str = "https://www.vhm-hartmetall.de/vhm-preise-aktuell.php";
/// Material acceptances are not keyed by variant; name the affected grade here.
pub(crate) const SLUDGE_REQUEST_CONDITIONS: &str = "Hartmetallschlamm: Preis nach Analyse";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PriceApi {
    ok: bool,
    prices: ApiPrices,
    fields: ApiFields,
    updated_at: String,
    revision: String,
    #[serde(default)]
    labels: Option<Vec<String>>,
    #[serde(default)]
    discount_cents: Option<Vec<u64>>,
}

// Required fields rather than last-write-wins map entries: a duplicate
// sludge key must not hide a contradictory price behind a request row.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiPrices {
    wendeschneidplatten: ApiPrice,
    hartmetall_gemischt: ApiPrice,
    vhm_fraeser_bohrer: ApiPrice,
    widia: ApiPrice,
    hartmetallschlamm: ApiPrice,
    #[serde(flatten)]
    other: BTreeMap<String, ApiPrice>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiPrice {
    text: String,
    amount: serde_json::Value,
    schema_amount: serde_json::Value,
    #[serde(default)]
    tier_cents: TierCents,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_json::Value>,
}

/// The fixed format omits this field; only an explicit JSON null can attest
/// to the documented request row in the tiered format.
#[derive(Default, Deserialize)]
#[serde(untagged)]
enum TierCents {
    #[default]
    #[serde(skip)]
    Missing,
    Null,
    Prices(Vec<u64>),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiFields {
    einheit: String,
    markt_hinweis: String,
}

// A VHM display token is unsigned ASCII euros, a comma and two cent digits.
// Read the entire token, not the first number found in surrounding text.
fn parse_display_cents(token: &str) -> Option<u64> {
    let (euros, cents) = token.split_once(',')?;
    if euros.is_empty()
        || !euros.bytes().all(|b| b.is_ascii_digit())
        || cents.len() != 2
        || !cents.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let euros: u64 = euros.parse().ok()?;
    let cents: u64 = cents.parse().ok()?;
    euros.checked_mul(100)?.checked_add(cents)
}

pub(in crate::traders) fn parse_api(body: &str) -> Result<HandlerOutcome, IngestError> {
    let error = |detail: String| IngestError::Parse {
        url: API_URL.to_owned(),
        detail,
    };
    let api: PriceApi =
        serde_json::from_str(body).map_err(|e| error(format!("Preis-API JSON: {e}")))?;
    if !api.ok {
        return Err(error("Preis-API ok ist nicht true".to_owned()));
    }
    let tiered = match api.fields.einheit.trim() {
        "alle Preise pro kg" => false,
        "Preise je kg nach Mengenstaffel" => true,
        other => return Err(error(format!("Preis-API Einheit unverständlich: {other}"))),
    };
    let expected_tiers = if tiered {
        let labels = api
            .labels
            .as_ref()
            .filter(|l| l.len() >= 2 && l.iter().all(|s| !s.trim().is_empty()))
            .ok_or_else(|| {
                error("Preis-API Staffel-Labels fehlen oder unvollständig".to_owned())
            })?;
        let mut distinct = BTreeSet::new();
        for label in labels {
            let normalized = label
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase();
            if !distinct.insert(normalized) {
                return Err(error(format!("Preis-API doppeltes Staffel-Label: {label}")));
            }
        }
        if let Some(discounts) = &api.discount_cents {
            if discounts.len() != labels.len() {
                return Err(error(
                    "Preis-API discountCents passt nicht zu Staffel-Labels".to_owned(),
                ));
            }
        }
        Some(labels.len())
    } else {
        None
    };
    if api.fields.markt_hinweis.trim().is_empty() || api.revision.trim().is_empty() {
        return Err(error(
            "Preis-API Markthinweis oder Revision leer".to_owned(),
        ));
    }
    let date = chrono::DateTime::parse_from_rfc3339(&api.updated_at)
        .map_err(|e| error(format!("Preis-API updatedAt: {e}")))?;
    let mut out = HandlerOutcome {
        published_at: Some(date.format("%Y-%m-%d").to_string()),
        ..HandlerOutcome::default()
    };
    let prices = api.prices;
    for (key, label, row) in [
        (
            "wendeschneidplatten",
            "Wendeschneidplatten",
            prices.wendeschneidplatten,
        ),
        (
            "hartmetallGemischt",
            "Hartmetall gemischt",
            prices.hartmetall_gemischt,
        ),
        (
            "vhmFraeserBohrer",
            "VHM-Fräser & VHM-Bohrer",
            prices.vhm_fraeser_bohrer,
        ),
        ("widia", "Widia", prices.widia),
        (
            "hartmetallschlamm",
            "Hartmetallschlamm",
            prices.hartmetallschlamm,
        ),
    ] {
        let (material, variant) = grade_for(label).expect("explicit mapped API label");
        if let Some(tier_len) = expected_tiers {
            if key == "hartmetallschlamm" && row.text == "Nach Analyse" {
                if !row.amount.is_null()
                    || !row.schema_amount.is_null()
                    || !matches!(row.tier_cents, TierCents::Null)
                    || !row.extra.is_empty()
                {
                    return Err(error(format!(
                        "Preis-API Anfragezeile widersprüchlich: {key}"
                    )));
                }
                // An unmapped row could still quote sludge under a new key.
                if let Some(unknown) = prices.other.keys().next() {
                    return Err(error(format!(
                        "Preis-API Schlamm-Anfrage mit unbekannter Sorte: {unknown}"
                    )));
                }
                // The four other prices share this material ID. Do not let
                // them produce an unconditional material-wide acceptance.
                out.skip_price_acceptances = true;
                out.acceptances.push(ScrapedAcceptance {
                    material,
                    conditions: SLUDGE_REQUEST_CONDITIONS.to_owned(),
                    label: label.to_owned(),
                });
                continue;
            }
            if !row.schema_amount.is_null() {
                return Err(error(format!(
                    "Preis-API Staffel/schemaAmount widersprüchlich: {key}"
                )));
            }
            let tiers = match &row.tier_cents {
                TierCents::Prices(t) if t.len() == tier_len && t.iter().all(|&c| c > 0) => t,
                _ => {
                    return Err(error(format!(
                        "Preis-API Staffelpreise fehlen/ungültig: {key}"
                    )))
                }
            };
            if !tiers.windows(2).all(|w| w[0] <= w[1]) {
                return Err(error(format!(
                    "Preis-API Staffelpreise nicht monoton: {key}"
                )));
            }
            let min_cents = tiers[0];
            let max_cents = *tiers.last().expect("len >= 2 checked");
            // The retained tiered fixtures use discountCents for the
            // per-tier difference from each numeric grade's highest tier.
            if let Some(discounts) = &api.discount_cents {
                if tiers
                    .iter()
                    .zip(discounts)
                    .any(|(&tier, &discount)| max_cents - tier != discount)
                {
                    return Err(error(format!(
                        "Preis-API discountCents/Staffel widersprüchlich: {key}"
                    )));
                }
            }
            let min = min_cents as f64 / 100.0;
            let max = max_cents as f64 / 100.0;
            let amount = row
                .amount
                .as_f64()
                .ok_or_else(|| error(format!("Preis-API Höchstpreis fehlt: {key}")))?;
            let text_bounds = row
                .text
                .trim()
                .strip_suffix(" €/kg je nach Menge")
                .and_then(|s| s.split_once('–'))
                .and_then(|(lo, hi)| Some((parse_display_cents(lo)?, parse_display_cents(hi)?)));
            if !amount.is_finite() || amount != max || text_bounds != Some((min_cents, max_cents)) {
                return Err(error(format!(
                    "Preis-API Staffel/Text widersprüchlich: {key}"
                )));
            }
            let (price_kind, confidence, price_min, price_max) = if min_cents == max_cents {
                ("exact", Some(1.0), None, None)
            } else {
                ("range", Some(0.5), Some(min), Some(max))
            };
            out.prices.push(ScrapedPrice {
                material,
                variant: variant.into(),
                price: max,
                currency: "EUR",
                unit: "EUR/kg",
                price_kind,
                price_min,
                price_max,
                confidence,
                label: label.to_owned(),
            });
        } else {
            let price = row
                .amount
                .as_f64()
                .ok_or_else(|| error(format!("Preis-API Festpreis fehlt: {key}")))?;
            // Require three agreeing source representations, not a guessed
            // unit or an old HTML/JSON-LD fallback. Prefixes such as "bis zu"
            // are not exact prices.
            let displayed = row
                .text
                .trim()
                .strip_suffix(" €/kg")
                .and_then(parse_display_cents)
                .map(|cents| cents as f64 / 100.0);
            if !price.is_finite()
                || price <= 0.0
                || row.schema_amount.as_f64() != Some(price)
                || !matches!(row.tier_cents, TierCents::Missing | TierCents::Null)
                || displayed != Some(price)
            {
                return Err(error(format!(
                    "Preis-API Preis/Einheit widersprüchlich: {key}"
                )));
            }
            out.prices.push(ScrapedPrice {
                material,
                variant: variant.into(),
                price,
                currency: "EUR",
                unit: "EUR/kg",
                price_kind: "exact",
                price_min: None,
                price_max: None,
                confidence: Some(1.0),
                label: label.to_owned(),
            });
        }
    }
    out.skipped_labels.extend(
        prices
            .other
            .into_keys()
            .map(|key| format!("{key} (unbekannte API-Sorte)")),
    );
    Ok(out)
}

pub fn handler() -> Handler {
    Handler {
        slug: SLUG,
        url: URL,
        schedule: Schedule::every_6h(),
        scrape: |c| Box::pin(scrape(c)),
    }
}

async fn scrape(client: &reqwest::Client) -> Result<HandlerOutcome, IngestError> {
    // Match the site's Date.now() cache buster and fetch cache: no-store.
    // Keep the canonical API URL in provenance rather than the transient _.
    let response = client
        .get(API_URL)
        .query(&[("_", chrono::Utc::now().timestamp_millis())])
        .header(reqwest::header::CACHE_CONTROL, "no-cache, no-store")
        .header(reqwest::header::ACCEPT, "application/json")
        .send()
        .await
        .map_err(|source| IngestError::Fetch {
            url: API_URL.to_owned(),
            source,
        })?;
    let status = response.status().as_u16();
    if !response.status().is_success() {
        return Err(IngestError::Parse {
            url: API_URL.to_owned(),
            detail: format!("HTTP {status}"),
        });
    }
    let body = response.text().await.map_err(|source| IngestError::Body {
        url: API_URL.to_owned(),
        source,
    })?;
    let mut out = parse_api(&body)?;
    // Impressum failure fails the whole step on purpose: a moved contact
    // page means the site changed and needs eyeballs before we trust
    // anything from it again.
    let (_, imp_html) = fetch_text(client, IMPRESSUM_URL).await?;
    out.trader_info = extract_info(&imp_html)?;
    out.website_alive = true;
    out.fetch_url = API_URL.to_owned();
    out.status_code = status;
    out.byte_len = body.len();
    Ok(out)
}

/// Explicit label → (material, conditions) mapping. All five bought
/// grades land on `hartmetall` with the trader's own grade wording as
/// conditions (nothing collapses). Anything unlisted is skipped loudly,
/// never guessed.
fn grade_for(label: &str) -> Option<(&'static str, &'static str)> {
    let l = label.to_lowercase();
    let l = l.as_str();
    if l.contains("fräser") || l.contains("fraeser") || l.contains("bohrer") {
        Some(("hartmetall", "VHM-Fräser & Bohrer"))
    } else if l.contains("wende") || l.contains("wsp") || l.contains("insert") {
        Some(("hartmetall", "Wendeschneidplatten"))
    } else if l.contains("widia") || l.contains("stück") || l.contains("stueck") {
        Some(("hartmetall", "Widia"))
    } else if l.contains("schlamm") || l.contains("rückstand") || l.contains("rueckstand") {
        Some(("hartmetall", "Schlamm"))
    } else if l.contains("gemischt") {
        Some(("hartmetall", "gemischt"))
    } else {
        None
    }
}

/// Bespoke contact extraction for THIS impressum only: the `<p>` after the
/// "Angaben gemäß § 5 DDG" heading holds firm / name / street / PLZ city /
/// country lines, and the `<p>` after the "Kontakt" heading holds the
/// "Telefon:" / "E-Mail:" lines (numbers inside tel:/mailto: links).
/// Missing headings → loud error, never a guessed fallback.
fn extract_info(imp: &str) -> Result<TraderInfo, IngestError> {
    let doc = Html::parse_document(imp);
    let h2 = Selector::parse("h2").expect("valid selector");
    let headings: Vec<ElementRef> = doc.select(&h2).collect();
    let block_after = |title: &str| -> Option<Vec<String>> {
        headings
            .iter()
            .find(|h| h.text().collect::<String>().trim() == title)
            .and_then(|h| {
                h.next_siblings()
                    .filter_map(ElementRef::wrap)
                    .find(|e| e.value().name() == "p")
                    .map(|p| block_lines(&p.inner_html()))
            })
    };
    let Some(addr) = block_after("Angaben gemäß § 5 DDG") else {
        return Err(IngestError::Parse {
            url: IMPRESSUM_URL.to_owned(),
            detail: "Angaben-Block fehlt".to_owned(),
        });
    };
    let Some(contact) = block_after("Kontakt") else {
        return Err(IngestError::Parse {
            url: IMPRESSUM_URL.to_owned(),
            detail: "Kontakt-Block fehlt".to_owned(),
        });
    };
    // "... Grünenplatzstraße 1a / 42899 Remscheid / Deutschland": the PLZ
    // line carries postcode + city, street is the line right before it.
    let (mut street, mut postcode, mut city) = (String::new(), String::new(), String::new());
    for (k, line) in addr.iter().enumerate() {
        let mut it = line.split_whitespace();
        if let (Some(pc), Some(ci)) = (it.next(), it.next()) {
            if pc.len() == 5 && pc.chars().all(|c| c.is_ascii_digit()) {
                postcode = pc.to_owned();
                city = it.fold(ci.to_owned(), |a, w| a + " " + w);
                if k > 0 {
                    street = addr[k - 1].clone();
                }
                break;
            }
        }
    }
    let mut phone = String::new();
    let mut email = String::new();
    for line in &contact {
        if let Some(v) = line.strip_prefix("Telefon:") {
            phone = v
                .split_whitespace()
                .take_while(|t| {
                    t.chars()
                        .all(|c| c.is_ascii_digit() || "+/().-".contains(c))
                })
                .collect::<Vec<_>>()
                .join(" ");
        } else if let Some(v) = line.strip_prefix("E-Mail:") {
            // Email needs its own rule: the phone-style take_while above
            // would stop at the first letter.
            email = v.split_whitespace().next().unwrap_or_default().to_owned();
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

/// Split an inner-HTML block on `<br` into plain-text lines. Newlines are
/// planted BEFORE stripping tags so the "Telefon:"/"E-Mail:" labels survive
/// (a drop-to-first-'>' strip would eat them together with the `<a ...>`
/// opener), and `<br/>` tag remnants (`/>`) are trimmed per line.
fn block_lines(inner: &str) -> Vec<String> {
    inner
        .replace("<br", "\n")
        .split('\n')
        .map(|part| {
            let part = part.trim_start_matches("/>").trim_start_matches('>').trim();
            let mut out = String::new();
            let mut in_tag = false;
            for c in part.chars() {
                if c == '<' {
                    in_tag = true;
                } else if c == '>' {
                    in_tag = false;
                } else if !in_tag {
                    out.push(c);
                }
            }
            out.split_whitespace().collect::<Vec<_>>().join(" ")
        })
        .filter(|s| !s.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{extract_info, grade_for};

    // Modified compatibility fixture for five fixed prices, not the original
    // October response bytes. Commit 5f54ad91 replaced the sludge inquiry
    // ("nach Analyse", null amounts) with 28,00 €/kg, retaining updatedAt and revision.
    const API_FIXTURE: &str = r#"{"ok":true,"prices":{"wendeschneidplatten":{"text":"53,00 €/kg","amount":53,"schemaAmount":53},"hartmetallGemischt":{"text":"50,00 €/kg","amount":50,"schemaAmount":50},"vhmFraeserBohrer":{"text":"53,00 €/kg","amount":53,"schemaAmount":53},"widia":{"text":"50,00 €/kg","amount":50,"schemaAmount":50},"hartmetallschlamm":{"text":"28,00 €/kg","amount":28,"schemaAmount":28}},"fields":{"marktHinweis":"Aktuelle Ankaufspreise pro kg bei passender Sorte und sauber sortiertem Material","einheit":"alle Preise pro kg","kontakt":"info@vhm-hartmetall.de"},"updatedAt":"2026-10-05T08:51:01+00:00","revision":"b850f7af0b621ab51967ade0ecdb6f69f2714b5146e4e3b3cb41fb3b611ff49a"}"#;

    // Modified compatibility fixture, not the original November response bytes.
    // Commit 5f54ad91 replaced the sludge inquiry with 32,00–40,00 €/kg,
    // retaining November updatedAt and revision. For separate live evidence
    // of numeric sludge, see research/vhm-schlamm-preis-20261204.md.
    const API_STAFFEL_FIXTURE: &str = r#"{"ok":true,"prices":{"wendeschneidplatten":{"text":"48,00–56,00 €/kg je nach Menge","amount":56,"schemaAmount":null,"tierCents":[4800,5100,5300,5600]},"hartmetallGemischt":{"text":"48,00–56,00 €/kg je nach Menge","amount":56,"schemaAmount":null,"tierCents":[4800,5100,5300,5600]},"vhmFraeserBohrer":{"text":"48,00–56,00 €/kg je nach Menge","amount":56,"schemaAmount":null,"tierCents":[4800,5100,5300,5600]},"widia":{"text":"43,00–51,00 €/kg je nach Menge","amount":51,"schemaAmount":null,"tierCents":[4300,4600,4800,5100]},"hartmetallschlamm":{"text":"32,00–40,00 €/kg je nach Menge","amount":40,"schemaAmount":null,"tierCents":[3200,3500,3700,4000]}},"discountCents":[800,500,300,0],"labels":["1 bis unter 30 kg","30 bis unter 60 kg","60 bis unter 100 kg","100–200 kg"],"fields":{"marktHinweis":"Aktuelle Ankaufspreise pro kg bei passender Sorte und sauber sortiertem Material","kontakt":"info@vhm-hartmetall.de","einheit":"Preise je kg nach Mengenstaffel"},"revision":"3963298c06e10ed73293fc913b26eee6a4fe2485a558e511a5a2866683abd414","updatedAt":"2026-11-13T08:10:41+00:00"}"#;

    // Public API bytes fetched on 2026-12-18; updatedAt is the source date.
    const API_SLUDGE_REQUEST: &str = include_str!("fixtures/vhm-preise-aktuell-20261218.json");

    #[test]
    fn api_staffel_records_four_ranges_and_only_sludge_after_analysis() {
        let out = super::parse_api(API_SLUDGE_REQUEST).unwrap();
        let rows: Vec<_> = out
            .prices
            .iter()
            .map(|p| {
                assert_eq!(
                    (p.material, p.currency, p.unit),
                    ("hartmetall", "EUR", "EUR/kg")
                );
                assert_eq!(
                    (p.price_kind, p.confidence, p.price_max),
                    ("range", Some(0.5), Some(p.price))
                );
                (p.variant.as_ref(), p.price_min, p.price)
            })
            .collect();
        assert_eq!(
            rows,
            [
                ("Wendeschneidplatten", Some(54.0), 62.0),
                ("gemischt", Some(52.5), 60.5),
                ("VHM-Fräser & Bohrer", Some(54.0), 62.0),
                ("Widia", Some(54.0), 62.0),
            ]
        );
        assert_eq!(out.published_at.as_deref(), Some("2026-12-16"));
        assert!(out.skipped_labels.is_empty());
        assert!(out.skip_price_acceptances);
        let [a] = &out.acceptances[..] else {
            panic!("expected only the sludge condition")
        };
        assert_eq!(a.material, "hartmetall");
        assert_eq!(a.label, "Hartmetallschlamm");
        assert_eq!(a.conditions, "Hartmetallschlamm: Preis nach Analyse");
    }

    #[test]
    fn api_request_requires_the_exact_tiered_sludge_row() {
        use serde_json::{json, Value};
        let source: Value = serde_json::from_str(API_SLUDGE_REQUEST).unwrap();
        for field in ["text", "amount", "schemaAmount", "tierCents"] {
            let mut body = source.clone();
            body["prices"]["hartmetallschlamm"]
                .as_object_mut()
                .unwrap()
                .remove(field);
            assert!(
                super::parse_api(&body.to_string()).is_err(),
                "missing {field}"
            );
        }
        for (field, invalid) in [
            ("text", json!("Auf Anfrage")),
            ("text", json!("nach Analyse")),
            ("amount", json!(0)),
            ("schemaAmount", json!(40)),
            ("tierCents", json!([])),
            ("tierCents", json!([3200, 3500, 3700, 4000])),
            ("tierCents", json!("null")),
            ("price", json!(40)), // unreviewed extra field in the request row
        ] {
            let mut body = source.clone();
            body["prices"]["hartmetallschlamm"][field] = invalid;
            assert!(
                super::parse_api(&body.to_string()).is_err(),
                "invalid {field}"
            );
        }
        let sludge = &source["prices"]["hartmetallschlamm"];
        let mut no_sludge = source.clone();
        no_sludge["prices"]
            .as_object_mut()
            .unwrap()
            .remove("hartmetallschlamm");
        assert!(super::parse_api(&no_sludge.to_string()).is_err());
        let mut other_grade = source.clone();
        other_grade["prices"]["widia"] = sludge.clone();
        assert!(super::parse_api(&other_grade.to_string()).is_err());
        let mut fixed: Value = serde_json::from_str(API_FIXTURE).unwrap();
        fixed["prices"]["hartmetallschlamm"] = sludge.clone();
        assert!(super::parse_api(&fixed.to_string()).is_err());

        // Value/maps discard duplicate keys, so exercise these as raw JSON.
        let numeric: Value = serde_json::from_str(API_STAFFEL_FIXTURE).unwrap();
        let priced_sludge = &numeric["prices"]["hartmetallschlamm"];
        let duplicate_row = API_SLUDGE_REQUEST.replace(
            "\"hartmetallschlamm\":",
            &format!("\"hartmetallschlamm\":{priced_sludge},\"hartmetallschlamm\":"),
        );
        assert!(super::parse_api(&duplicate_row).is_err());
        let duplicate_amount =
            API_SLUDGE_REQUEST.replace("\"amount\":null", "\"amount\":40,\"amount\":null");
        assert!(super::parse_api(&duplicate_amount).is_err());
    }

    #[test]
    fn api_request_rejects_unknown_grades_but_numeric_tiers_still_report_them() {
        use serde_json::Value;
        let numeric: Value = serde_json::from_str(API_STAFFEL_FIXTURE).unwrap();
        let request: Value = serde_json::from_str(API_SLUDGE_REQUEST).unwrap();
        for key in ["hartmetallschlammFein", "neueSorte"] {
            let mut with_extra = request.clone();
            with_extra["prices"][key] = numeric["prices"]["hartmetallschlamm"].clone();
            assert!(
                super::parse_api(&with_extra.to_string()).is_err(),
                "accepted a sludge request with extra grade {key}"
            );

            let mut with_extra = numeric.clone();
            with_extra["prices"][key] = numeric["prices"]["hartmetallschlamm"].clone();
            let out = super::parse_api(&with_extra.to_string()).unwrap();
            assert_eq!(out.prices.len(), 5);
            assert!(!out.skip_price_acceptances);
            assert_eq!(
                out.skipped_labels,
                vec![format!("{key} (unbekannte API-Sorte)")]
            );
        }
    }

    #[test]
    fn api_rejects_duplicate_normalized_tier_labels() {
        use serde_json::{json, Value};
        for fixture in [API_STAFFEL_FIXTURE, API_SLUDGE_REQUEST] {
            for duplicate in ["1 bis unter 30 kg", "  1\u{00a0}BIS  unter 30 KG\t"] {
                let mut body: Value = serde_json::from_str(fixture).unwrap();
                body["labels"][1] = json!(duplicate);
                assert!(
                    super::parse_api(&body.to_string()).is_err(),
                    "accepted duplicate tier label {duplicate:?}"
                );
            }
        }
    }

    #[test]
    fn api_checks_optional_discounts_against_all_numeric_tiers() {
        use serde_json::{json, Value};
        for fixture in [API_STAFFEL_FIXTURE, API_SLUDGE_REQUEST] {
            let mut body: Value = serde_json::from_str(fixture).unwrap();
            let mid_tier = &mut body["prices"]["widia"]["tierCents"][1];
            *mid_tier = json!(mid_tier.as_u64().unwrap() + 1);
            assert!(
                super::parse_api(&body.to_string()).is_err(),
                "unchanged discount disagrees with a middle tier"
            );

            // Accept a different discount schedule if all numeric rows agree.
            let prices = body["prices"].as_object_mut().unwrap();
            for (key, row) in prices {
                if key != "widia" && !row["tierCents"].is_null() {
                    let mid_tier = &mut row["tierCents"][1];
                    *mid_tier = json!(mid_tier.as_u64().unwrap() + 1);
                }
            }
            body["discountCents"][1] = json!(499);
            assert!(super::parse_api(&body.to_string()).is_ok());

            body.as_object_mut().unwrap().remove("discountCents");
            assert!(super::parse_api(&body.to_string()).is_ok());
        }
    }

    #[test]
    fn api_rejects_noncanonical_fixed_and_tiered_price_displays() {
        use serde_json::{json, Value};
        let fixed = [
            "-50,00 €/kg",
            "+50,00 €/kg",
            "ab 50,00 €/kg",
            "50,00 €/t €/kg",
            "50,00 Zusatz 1 €/kg",
            "50,000 €/kg",
        ];
        let tiered = [
            "-43,00–51,00 €/kg je nach Menge",
            "43,00–+51,00 €/kg je nach Menge",
            "ab 43,00–51,00 €/kg je nach Menge",
            "43,00 €/t–51,00 €/kg je nach Menge",
            "43,00–51,00 €/t €/kg je nach Menge",
            "43,00–51,00 Zusatz 1 €/kg je nach Menge",
            "43,00–51,00 €/kg je nach Menge 2",
            "43,000–51,00 €/kg je nach Menge",
            "43,00–51,000 €/kg je nach Menge",
        ];
        // The numeric maximum must match its cent tier even for sub-cent differences.
        let mut body: Value = serde_json::from_str(API_SLUDGE_REQUEST).unwrap();
        body["prices"]["widia"]["amount"] = json!(62.0000001);
        assert!(super::parse_api(&body.to_string()).is_err());
        for (fixture, invalid) in [
            (API_FIXTURE, fixed.as_slice()),
            (API_STAFFEL_FIXTURE, tiered.as_slice()),
        ] {
            let source: Value = serde_json::from_str(fixture).unwrap();
            for display in invalid {
                let mut body = source.clone();
                body["prices"]["widia"]["text"] = json!(display);
                assert!(
                    super::parse_api(&body.to_string()).is_err(),
                    "accepted invalid display: {display:?}"
                );
            }
        }
    }

    #[test]
    fn api_rejects_contradictory_schema_amounts_and_fixed_tiers() {
        use serde_json::{json, Value};
        for fixture in [API_STAFFEL_FIXTURE, API_SLUDGE_REQUEST] {
            for schema in [json!(51), json!("51"), json!([])] {
                let mut body: Value = serde_json::from_str(fixture).unwrap();
                body["prices"]["widia"]["schemaAmount"] = schema;
                assert!(
                    super::parse_api(&body.to_string()).is_err(),
                    "tiered prices must explicitly leave schemaAmount null"
                );
            }
        }
        let mut fixed: Value = serde_json::from_str(API_FIXTURE).unwrap();
        fixed["prices"]["widia"]["tierCents"] = json!([4300, 4600, 4800, 5100]);
        assert!(super::parse_api(&fixed.to_string()).is_err());
    }

    #[test]
    fn api_can_return_to_numeric_sludge_without_sticky_request_state() {
        let request = super::parse_api(API_SLUDGE_REQUEST).unwrap();
        assert_eq!(request.prices.len(), 4);
        assert!(request.skip_price_acceptances);
        let numeric = super::parse_api(API_STAFFEL_FIXTURE).unwrap();
        assert_eq!(numeric.prices.len(), 5);
        assert_eq!(numeric.prices[4].variant, "Schlamm");
        assert_eq!(numeric.prices[4].price, 40.0);
        assert!(numeric.acceptances.is_empty());
        assert!(!numeric.skip_price_acceptances);
        let repeated = super::parse_api(API_SLUDGE_REQUEST).unwrap();
        assert_eq!(repeated.prices.len(), 4);
        assert_eq!(repeated.acceptances.len(), 1);
        assert!(repeated.skip_price_acceptances);
    }

    #[test]
    fn api_staffel_records_tiered_ranges_and_source_date() {
        let out = super::parse_api(API_STAFFEL_FIXTURE).expect("tiered compatibility fixture");
        let rows: Vec<_> = out
            .prices
            .iter()
            .map(|p| {
                (
                    p.material,
                    p.variant.as_ref(),
                    p.price,
                    p.price_min,
                    p.price_max,
                    p.price_kind,
                    p.confidence,
                )
            })
            .collect();
        assert_eq!(
            rows,
            vec![
                (
                    "hartmetall",
                    "Wendeschneidplatten",
                    56.0,
                    Some(48.0),
                    Some(56.0),
                    "range",
                    Some(0.5)
                ),
                (
                    "hartmetall",
                    "gemischt",
                    56.0,
                    Some(48.0),
                    Some(56.0),
                    "range",
                    Some(0.5)
                ),
                (
                    "hartmetall",
                    "VHM-Fräser & Bohrer",
                    56.0,
                    Some(48.0),
                    Some(56.0),
                    "range",
                    Some(0.5)
                ),
                (
                    "hartmetall",
                    "Widia",
                    51.0,
                    Some(43.0),
                    Some(51.0),
                    "range",
                    Some(0.5)
                ),
                (
                    "hartmetall",
                    "Schlamm",
                    40.0,
                    Some(32.0),
                    Some(40.0),
                    "range",
                    Some(0.5)
                ),
            ]
        );
        assert_eq!(out.published_at.as_deref(), Some("2026-11-13"));
        assert!(!out.skip_price_acceptances);
        assert!(out.acceptances.is_empty());
        assert!(out.skipped_labels.is_empty());

        // Reject inconsistent tiered payloads without fallback.
        for (pointer, value) in [
            ("/prices/widia/amount", serde_json::json!(50)),
            (
                "/prices/widia/tierCents",
                serde_json::json!([5100, 4800, 4600, 4300]),
            ),
            ("/prices/widia/tierCents", serde_json::json!([4300, 5100])),
            (
                "/prices/widia/text",
                serde_json::json!("43,00–51,00 €/t je nach Menge"),
            ),
            (
                "/prices/hartmetallschlamm/tierCents",
                serde_json::json!([4300, 4600, 4800, 5100]),
            ),
            ("/labels", serde_json::json!([])),
        ] {
            let mut body: serde_json::Value = serde_json::from_str(API_STAFFEL_FIXTURE).unwrap();
            *body.pointer_mut(pointer).unwrap() = value;
            assert!(
                super::parse_api(&body.to_string()).is_err(),
                "accepted invalid tiered {pointer}: {body}"
            );
        }
    }

    #[test]
    fn api_fixed_records_five_stable_variants_and_source_date() {
        let out = super::parse_api(API_FIXTURE).expect("fixed-price compatibility fixture");
        let rows: Vec<_> = out
            .prices
            .iter()
            .map(|p| {
                (
                    p.material,
                    p.variant.as_ref(),
                    p.price,
                    p.currency,
                    p.unit,
                    p.price_kind,
                )
            })
            .collect();
        assert_eq!(
            rows,
            vec![
                (
                    "hartmetall",
                    "Wendeschneidplatten",
                    53.0,
                    "EUR",
                    "EUR/kg",
                    "exact"
                ),
                ("hartmetall", "gemischt", 50.0, "EUR", "EUR/kg", "exact"),
                (
                    "hartmetall",
                    "VHM-Fräser & Bohrer",
                    53.0,
                    "EUR",
                    "EUR/kg",
                    "exact"
                ),
                ("hartmetall", "Widia", 50.0, "EUR", "EUR/kg", "exact"),
                ("hartmetall", "Schlamm", 28.0, "EUR", "EUR/kg", "exact"),
            ]
        );
        assert_eq!(out.published_at.as_deref(), Some("2026-10-05"));
        assert!(!out.skip_price_acceptances);
        assert!(out.acceptances.is_empty());
        assert!(out.skipped_labels.is_empty());
    }

    #[test]
    fn api_rejects_invalid_responses_without_fallback_prices() {
        for (pointer, value) in [
            ("/ok", serde_json::json!(false)),
            ("/fields/einheit", serde_json::json!("alle Preise pro t")),
            ("/fields/marktHinweis", serde_json::json!("")),
            ("/updatedAt", serde_json::json!("heute")),
            ("/revision", serde_json::json!("")),
            ("/prices/widia/amount", serde_json::json!(null)),
            ("/prices/widia/amount", serde_json::json!("50")),
            ("/prices/widia/amount", serde_json::json!(0)),
            ("/prices/widia/amount", serde_json::json!(-50)),
            ("/prices/widia/schemaAmount", serde_json::json!(65)),
            ("/prices/widia/text", serde_json::json!("50,00 €/t")),
            ("/prices/widia/text", serde_json::json!("65,00 €/kg")),
            ("/prices/widia/text", serde_json::json!("bis zu 50,00 €/kg")),
            ("/prices/hartmetallschlamm/amount", serde_json::json!(50)),
            (
                "/prices/hartmetallschlamm/schemaAmount",
                serde_json::json!(50),
            ),
            (
                "/prices/hartmetallschlamm/text",
                serde_json::json!("50,00 €/kg"),
            ),
        ] {
            let mut body: serde_json::Value = serde_json::from_str(API_FIXTURE).unwrap();
            *body.pointer_mut(pointer).unwrap() = value;
            assert!(
                super::parse_api(&body.to_string()).is_err(),
                "accepted invalid {pointer}: {body}"
            );
        }
        for pointer in [
            "/prices",
            "/fields",
            "/prices/widia",
            "/prices/hartmetallschlamm",
            "/prices/hartmetallschlamm/amount",
            "/prices/hartmetallschlamm/schemaAmount",
        ] {
            let mut body: serde_json::Value = serde_json::from_str(API_FIXTURE).unwrap();
            let (parent, key) = pointer.rsplit_once('/').unwrap();
            body.pointer_mut(parent)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(key);
            assert!(
                super::parse_api(&body.to_string()).is_err(),
                "accepted missing {pointer}"
            );
        }
        for body in [
            "",
            "<html>Preis anfragen 65,00 €/kg</html>",
            "{}",
            r#"{"ok":false,"error":"unavailable"}"#,
        ] {
            assert!(super::parse_api(body).is_err());
        }
    }

    #[test]
    fn api_uses_changed_source_amounts_and_flags_unknown_grades() {
        let mut body: serde_json::Value = serde_json::from_str(API_FIXTURE).unwrap();
        body["prices"]["widia"] =
            serde_json::json!({"text":"49,25 €/kg", "amount":49.25, "schemaAmount":49.25});
        body["prices"]["neueSorte"] =
            serde_json::json!({"text":"99,00 €/kg", "amount":99, "schemaAmount":99});
        let out = super::parse_api(&body.to_string()).expect("new prices, no hardcoded fallback");
        assert_eq!(out.prices.len(), 5);
        assert_eq!(out.prices[3].price, 49.25);
        assert_eq!(out.prices[4].variant, "Schlamm");
        assert_eq!(out.skipped_labels, vec!["neueSorte (unbekannte API-Sorte)"]);
    }

    #[tokio::test]
    #[ignore = "read-only live network verification; no store or record()"]
    async fn live_handler_uses_api_prices_and_source_date() {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap();
        let out = (super::handler().scrape)(&client)
            .await
            .expect("exact public live handler");
        assert_eq!(out.fetch_url, super::API_URL);
        assert_eq!(out.status_code, 200);
        assert!(out.website_alive);
        assert!(out.byte_len > 0);
        assert!(out.published_at.is_some());
        assert_eq!(out.prices.len(), 4);
        assert!(out
            .prices
            .iter()
            .all(|p| p.price > 0.0 && p.variant != "Schlamm"));
        assert!(out.skip_price_acceptances);
        let [a] = &out.acceptances[..] else {
            panic!("expected only the sludge condition")
        };
        assert_eq!(a.material, "hartmetall");
        assert_eq!(a.label, "Hartmetallschlamm");
        assert_eq!(a.conditions, super::SLUDGE_REQUEST_CONDITIONS);
        assert!(out.skipped_labels.is_empty());
        assert_eq!(out.trader_info.postcode, "42899");
        assert_eq!(out.trader_info.email, "info@vhm-hartmetall.de");
        eprintln!("Livehandler: {:?}", out);
    }

    #[test]
    fn impressum_extracts_contact() {
        let imp = "<h2>Angaben gemäß § 5 DDG</h2>\
            <p><strong>VHM Hartmetall Ankauf</strong><br/>Yehya Jadouh<br/>\
            Grünenplatzstraße 1a<br/>42899 Remscheid<br/>Deutschland</p>\
            <h2>Kontakt</h2><p>Telefon: <a href=\"tel:+4917670524959\">017670524959</a><br/>\
            E-Mail: <a href=\"mailto:info@vhm-hartmetall.de\">info@vhm-hartmetall.de</a></p>";
        let info = extract_info(imp).expect("parses");
        assert_eq!(info.street, "Grünenplatzstraße 1a");
        assert_eq!(info.postcode, "42899");
        assert_eq!(info.city, "Remscheid");
        assert_eq!(info.phone, "017670524959");
        assert_eq!(info.email, "info@vhm-hartmetall.de");
        // Redesign without anchors fails loudly.
        assert!(extract_info("<h2>Neu</h2><p>x</p>").is_err());
    }

    #[test]
    fn mapping_resolves_all_grades() {
        // One material, five conditions: nothing collapses.
        assert_eq!(
            grade_for("VHM-Fräser & VHM-Bohrer"),
            Some(("hartmetall", "VHM-Fräser & Bohrer"))
        );
        assert_eq!(
            grade_for("Wendeschneidplatten"),
            Some(("hartmetall", "Wendeschneidplatten"))
        );
        assert_eq!(grade_for("Widia"), Some(("hartmetall", "Widia")));
        assert_eq!(
            grade_for("Hartmetall gemischt"),
            Some(("hartmetall", "gemischt"))
        );
        assert_eq!(
            grade_for("Hartmetallschlamm"),
            Some(("hartmetall", "Schlamm"))
        );
        assert_eq!(grade_for("Ankaufspreise gelten bei passender Sorte"), None);
    }
}
