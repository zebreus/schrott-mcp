//! VHM Hartmetall Ankauf (Remscheid): the page's script loads current
//! prices from `/vhm-preise-aktuell.php`, not the placeholder HTML cards.
//! Every bought grade carries a price: the fixed EUR/kg shape and the
//! tiered shape are both read, each with its own variant. API errors,
//! contradictory amounts or unknown units fail loudly without HTML/old-
//! price fallbacks.
//!
//! Since 01.12.2026 the operator publishes a price for the sludge as well:
//! the tier "32,00-40,00 EUR/kg je nach Menge". Before that the sludge was
//! an acceptance-only grade ("nach Analyse"). The published price proves
//! the acceptance of the material, so the recorded acceptance of that
//! grade is replaced by the price-derived one.
//!
//! Mapping: all five bought grades map to the `hartmetall` catalog
//! material, each with its own `variant` (conditions) so nothing
//! collapses. Cramming tungsten carbide into Kupfer/Messing would corrupt
//! those histories, hence a dedicated material or nothing.

use scraper::{ElementRef, Html, Selector};
use serde::Deserialize;
use std::collections::BTreeMap;

use super::super::{
    fetch_text, parse_eur, Handler, HandlerOutcome, Schedule, ScrapedAcceptance, ScrapedPrice,
    TraderInfo,
};
use crate::IngestError;

pub const SLUG: &str = "nw-remscheid-vhm-hartmetall-ankauf";
/// Bespoke, live-verified impressum URL (the site's own `/impressum` link).
/// A move fails the step loudly — never guessed, never shared.
pub const IMPRESSUM_URL: &str = "https://www.vhm-hartmetall.de/impressum";

pub const URL: &str = "https://www.vhm-hartmetall.de/aktueller-hartmetall-preis";
pub const API_URL: &str = "https://www.vhm-hartmetall.de/vhm-preise-aktuell.php";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PriceApi {
    ok: bool,
    prices: BTreeMap<String, ApiPrice>,
    fields: ApiFields,
    updated_at: String,
    revision: String,
    #[serde(default)]
    labels: Option<Vec<String>>,
    #[serde(default)]
    discount_cents: Option<Vec<u64>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiPrice {
    text: String,
    amount: serde_json::Value,
    schema_amount: serde_json::Value,
    #[serde(default)]
    tier_cents: Option<Vec<u64>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiFields {
    einheit: String,
    markt_hinweis: String,
}

fn parse_api(body: &str) -> Result<HandlerOutcome, IngestError> {
    let error = |detail: String| IngestError::Parse {
        url: API_URL.to_owned(),
        detail,
    };
    let mut api: PriceApi =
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
    for (key, label) in [
        ("wendeschneidplatten", "Wendeschneidplatten"),
        ("hartmetallGemischt", "Hartmetall gemischt"),
        ("vhmFraeserBohrer", "VHM-Fräser & VHM-Bohrer"),
        ("widia", "Widia"),
        ("hartmetallschlamm", "Hartmetallschlamm"),
    ] {
        let row = api
            .prices
            .remove(key)
            .ok_or_else(|| error(format!("Preis-API Sorte fehlt: {key}")))?;
        let (material, variant) = grade_for(label).expect("explicit mapped API label");
        if let Some(tier_len) = expected_tiers {
            let tiers = row
                .tier_cents
                .as_ref()
                .filter(|t| t.len() == tier_len && t.iter().all(|&c| c > 0))
                .ok_or_else(|| error(format!("Preis-API Staffelpreise fehlen/ungültig: {key}")))?;
            if !tiers.windows(2).all(|w| w[0] <= w[1]) {
                return Err(error(format!(
                    "Preis-API Staffelpreise nicht monoton: {key}"
                )));
            }
            let min_cents = tiers[0];
            let max_cents = *tiers.last().expect("len >= 2 checked");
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
                .and_then(|(lo, hi)| Some((parse_eur(lo)?, parse_eur(hi)?)));
            if !amount.is_finite()
                || (amount - max).abs() > 1e-6
                || text_bounds
                    .is_none_or(|(lo, hi)| (lo - min).abs() > 1e-6 || (hi - max).abs() > 1e-6)
            {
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
                .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == ','))
                .and_then(|s| s.replace(',', ".").parse::<f64>().ok());
            if !price.is_finite()
                || price <= 0.0
                || row.schema_amount.as_f64() != Some(price)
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
        api.prices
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

    // Verbatim API response, read-only verified on 2026-10-08.
    const API_FIXTURE: &str = r#"{"ok":true,"prices":{"wendeschneidplatten":{"text":"53,00 €/kg","amount":53,"schemaAmount":53},"hartmetallGemischt":{"text":"50,00 €/kg","amount":50,"schemaAmount":50},"vhmFraeserBohrer":{"text":"53,00 €/kg","amount":53,"schemaAmount":53},"widia":{"text":"50,00 €/kg","amount":50,"schemaAmount":50},"hartmetallschlamm":{"text":"28,00 €/kg","amount":28,"schemaAmount":28}},"fields":{"marktHinweis":"Aktuelle Ankaufspreise pro kg bei passender Sorte und sauber sortiertem Material","einheit":"alle Preise pro kg","kontakt":"info@vhm-hartmetall.de"},"updatedAt":"2026-10-05T08:51:01+00:00","revision":"b850f7af0b621ab51967ade0ecdb6f69f2714b5146e4e3b3cb41fb3b611ff49a"}"#;

    // Verbatim tiered API response, read-only verified on 2026-11-15.
    const API_STAFFEL_FIXTURE: &str = r#"{"ok":true,"prices":{"wendeschneidplatten":{"text":"48,00–56,00 €/kg je nach Menge","amount":56,"schemaAmount":null,"tierCents":[4800,5100,5300,5600]},"hartmetallGemischt":{"text":"48,00–56,00 €/kg je nach Menge","amount":56,"schemaAmount":null,"tierCents":[4800,5100,5300,5600]},"vhmFraeserBohrer":{"text":"48,00–56,00 €/kg je nach Menge","amount":56,"schemaAmount":null,"tierCents":[4800,5100,5300,5600]},"widia":{"text":"43,00–51,00 €/kg je nach Menge","amount":51,"schemaAmount":null,"tierCents":[4300,4600,4800,5100]},"hartmetallschlamm":{"text":"32,00–40,00 €/kg je nach Menge","amount":40,"schemaAmount":null,"tierCents":[3200,3500,3700,4000]}},"discountCents":[800,500,300,0],"labels":["1 bis unter 30 kg","30 bis unter 60 kg","60 bis unter 100 kg","100–200 kg"],"fields":{"marktHinweis":"Aktuelle Ankaufspreise pro kg bei passender Sorte und sauber sortiertem Material","kontakt":"info@vhm-hartmetall.de","einheit":"Preise je kg nach Mengenstaffel"},"revision":"3963298c06e10ed73293fc913b26eee6a4fe2485a558e511a5a2866683abd414","updatedAt":"2026-11-13T08:10:41+00:00"}"#;

    #[test]
    fn api_staffel_records_tiered_ranges_and_source_date() {
        let out = super::parse_api(API_STAFFEL_FIXTURE).expect("live tiered API structure");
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
    fn api_restores_four_stable_variants_and_source_date() {
        let out = super::parse_api(API_FIXTURE).expect("live API structure");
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
        assert_eq!(out.prices.len(), 5);
        assert!(out.prices.iter().all(|p| p.price > 0.0));
        assert!(out
            .prices
            .iter()
            .any(|p| p.variant == "Schlamm" && p.price_kind == "range"));
        assert!(out.acceptances.is_empty());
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
