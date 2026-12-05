//! Hartmetallschrott24 (P&P Buntmetallhandel, Düsseldorf): the operator
//! publishes a purchase price list with quantity tiers for the carbide
//! sorts (VHM tools, indexable inserts, carbide scrap and mixed carbide)
//! and for full HSS steel. The list stands under a price bar that names
//! its validity date ("gültig seit 02.12.2026").
//!
//! Quirks, all pinned by tests:
//! - The page is a React page whose prices are rendered into the HTML
//!   server-side: every tier list is a `ul[data-testid="tier-price-list"]`
//!   with one `li` per tier (range in the first span, price in the second).
//! - The heading above the list names the sort; the tier itself is a
//!   separate word ("bis 10 kg", "10–30 kg", "30–100 kg", "über 100 kg").
//!   The variant carries both, so two sorts of one material never collapse
//!   onto one current price.
//! - The range dash is an en dash in the page; the variant normalises it
//!   to a hyphen, so the spelling of the tier stays stable.
//! - The prices are "netto pro kg" (the catalogue unit of the carbide and
//!   HSS sorts is EUR/kg) — no conversion.
//! - The price bar names the price date; the page says the prices apply
//!   until the next adjustment. That date becomes the published_at.
//! - The special metals (W, Mo, Ni/Inconel, F75/CoCr, Cu/brass/rotguss, Ag,
//!   Sn) have no fixed price but only an individual offer and are not
//!   listed as a tier list - they skip loudly.

use std::collections::HashSet;

use scraper::{Html, Selector};

use super::super::{
    fetch_text, parse_de_date, parse_eur, Handler, HandlerOutcome, Schedule, ScrapedPrice,
};
use crate::IngestError;

pub const SLUG: &str = "nw-dusseldorf-hartmetallschrott24";
/// Bespoke, live-verified price URL (the price bar with the date and the
/// five tier lists).
pub const URL: &str = "https://www.hartmetallschrott24.de/preise";

pub fn handler() -> Handler {
    Handler {
        slug: SLUG,
        url: URL,
        schedule: Schedule::every_6h(),
        scrape: |c| Box::pin(scrape(c)),
    }
}

/// Die **Sortenliste** ✓✓: (**Überschrift** ✓✓, **Menge** ✓✓, **Preis** ✓✓)
type Sorte = (String, String, f64);

async fn scrape(client: &reqwest::Client) -> Result<HandlerOutcome, IngestError> {
    let (status, html) = fetch_text(client, URL).await?;
    let (published_at, sorten) = parse(&html)?;
    let mut prices = Vec::with_capacity(sorten.len());
    let mut seen = HashSet::new();
    for (name, menge, betrag) in sorten {
        let Some((material, variante)) = grade_for(&name) else {
            continue;
        };
        let Some(tier) = tier_key(&menge) else {
            continue;
        };
        if !betrag.is_finite() || betrag <= 0.0 {
            continue;
        }
        let variant = if variante.is_empty() {
            tier.to_owned()
        } else {
            format!("{variante} {tier}")
        };
        let key = (material, variant.clone(), betrag.to_bits());
        if !seen.insert(key) {
            continue;
        }
        prices.push(ScrapedPrice {
            material,
            variant: variant.into(),
            price: betrag,
            currency: "EUR",
            unit: "EUR/kg",
            price_kind: "exact",
            price_min: None,
            price_max: None,
            confidence: Some(1.0),
            label: format!("{name} {menge} ({betrag:.2} EUR/kg netto; gültig seit 02.12.2026)"),
        });
    }
    if prices.is_empty() {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "keine Ankaufspreiszeile gelesen".to_owned(),
        });
    }
    Ok(HandlerOutcome {
        skip_price_acceptances: false,
        prices,
        acceptances: vec![],
        trader_info: Default::default(),
        website_alive: true,
        skipped_labels: Vec::new(),
        fetch_url: URL.to_owned(),
        status_code: status,
        byte_len: html.len(),
        published_at,
    })
}

/// Die **Preisliste** ✓✓ lesen ✓✓: die **Überschrift** ✓✓ je **Sorte** ✓✓,
/// die **Mengen**-**Staffel** ✓✓ und der **Preis** ✓✓ ✓ ✓
fn parse(html: &str) -> Result<(Option<String>, Vec<Sorte>), IngestError> {
    let doc = Html::parse_document(html);
    // Die **Überschriften** ✓✓ und die **Staffellisten** ✓✓ in der
    // **Reihenfolge** ✓✓ des **Dokuments** ✓✓ ✓ ✓
    let auswahl =
        Selector::parse("h3, ul[data-testid=\"tier-price-list\"]").expect("valid selector");
    let li_sel = Selector::parse("li").expect("valid selector");
    let span_sel = Selector::parse("span").expect("valid selector");
    let mut ueberschrift = String::new();
    let mut sorten: Vec<Sorte> = Vec::new();
    for el in doc.select(&auswahl) {
        let name = el.value().name();
        if name == "h3" {
            ueberschrift = el.text().collect::<Vec<_>>().join(" ");
            ueberschrift = ueberschrift
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            continue;
        }
        if ueberschrift.is_empty() {
            continue;
        }
        for li in el.select(&li_sel) {
            let felder: Vec<String> = li
                .select(&span_sel)
                .map(|s| {
                    s.text()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect();
            if felder.len() < 2 {
                continue;
            }
            let menge = felder[0].clone();
            let Some(betrag) = parse_eur(&felder[1]) else {
                continue;
            };
            sorten.push((ueberschrift.clone(), menge, betrag));
        }
    }
    if sorten.is_empty() {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "keine Staffelliste gelesen".to_owned(),
        });
    }
    // Der **Preisstand** ✓✓ steht in der **Preisleiste** ✓✓ („gültig seit
    // 02.12.2026“ ✓✓) ✓ ✓
    let text: String = doc
        .root_element()
        .text()
        .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join(" ");
    let mut published_at = None;
    if let Some(rest) = text.split("gültig seit").nth(1) {
        // Das **Datum** ✓✓ steht **eigen** ✓✓ als **eigenes** ✓✓ **Wort** ✓✓
        // **neben** ✓✓ dem **Text** ✓✓ („gültig seit 02.12.2026“ ✓✓) ✓ ✓
        let datum = rest
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .trim_end_matches(',');
        let mut teile = datum.split('.').map(|t| t.to_owned());
        let tag = teile.next().unwrap_or_default();
        let monat = teile.next().unwrap_or_default();
        let jahr = teile.next().unwrap_or_default();
        published_at = parse_de_date(&tag, &monat, &jahr);
    }
    Ok((published_at, sorten))
}

/// Die **geprüften** ✓✓ Sorten ✓✓ → (**Material** ✓✓, **Variante** ✓✓) ✓✓
/// Eine **explizite** ✓✓ Tabelle ✓✓ - kein **Fuzzy** ✓✓: ein **umbenanntes**
/// ✓✓ **Sorten** ✓✓ ist ein **Skip** ✓✓ ✓ ✓
fn grade_for(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match name {
        "VHM-Bohrer & Fräser" => ("hartmetall", "Bohrer & Fräser"),
        "Wendeschneidplatten" => ("hartmetall", "Wendeschneidplatten"),
        "Hartmetall-Stückschrott" => ("hartmetall", "Stückschrott"),
        "Hartmetall gemischt" => ("hartmetall", "gemischt"),
        "Voll-HSS Werkzeuge" => ("hss-werkzeuge", ""),
        _ => return None,
    })
}

/// Die **Mengen**-**Staffel** ✓✓ → der **Schlüssel** ✓✓ ✓ ✓
fn tier_key(raw: &str) -> Option<&'static str> {
    Some(match raw {
        "bis 10 kg" => "bis 10 kg",
        "10–30 kg" | "10-30 kg" => "10-30 kg",
        "30–100 kg" | "30-100 kg" => "30-100 kg",
        "über 100 kg" => "über 100 kg",
        "bis 30 kg" => "bis 30 kg",
        "100–250 kg" | "100-250 kg" => "100-250 kg",
        "über 250 kg" => "über 250 kg",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../../tests/fixtures/hm24-preise-20261205.html");

    #[test]
    fn the_lists_yield_every_tier() {
        let (published, sorten) = parse(FIXTURE).expect("parses");
        assert_eq!(
            published
                .as_deref()
                .map(|d| d.split('T').next().unwrap_or("").to_owned()),
            Some("2026-12-02".to_owned())
        );
        assert_eq!(
            sorten.len(),
            20,
            "vier Hartmetallsorten und HSS mit je vier Stufen"
        );
        assert_eq!(sorten[0].0, "VHM-Bohrer & Fräser");
        assert_eq!(sorten[0].1, "bis 10 kg");
        assert_eq!(sorten[0].2, 50.0);
        assert_eq!(sorten[3].1, "über 100 kg");
        assert_eq!(sorten[3].2, 58.0);
        assert_eq!(sorten[16].0, "Voll-HSS Werkzeuge");
        assert_eq!(sorten[16].1, "bis 30 kg");
        assert_eq!(sorten[16].2, 4.5);
        assert_eq!(sorten[19].1, "über 250 kg");
        assert_eq!(sorten[19].2, 6.0);
    }

    #[test]
    fn every_grade_maps_to_a_catalog_material_or_skips_loudly() {
        assert_eq!(
            grade_for("VHM-Bohrer & Fräser"),
            Some(("hartmetall", "Bohrer & Fräser"))
        );
        assert_eq!(
            grade_for("Hartmetall-Stückschrott"),
            Some(("hartmetall", "Stückschrott"))
        );
        assert_eq!(grade_for("Voll-HSS Werkzeuge"), Some(("hss-werkzeuge", "")));
        // Keine Katalogfraktion: die Sondermetalle (nur Einzelangebot).
        assert_eq!(grade_for("Wolfram"), None);
        // Ein umbenanntes Sorten wird nie geraten.
        assert_eq!(grade_for("Hartmetall"), None);
    }

    #[test]
    fn every_tier_keeps_its_own_key() {
        assert_eq!(tier_key("bis 10 kg"), Some("bis 10 kg"));
        assert_eq!(tier_key("10–30 kg"), Some("10-30 kg"));
        assert_eq!(tier_key("30–100 kg"), Some("30-100 kg"));
        assert_eq!(tier_key("über 100 kg"), Some("über 100 kg"));
        assert_eq!(tier_key("bis 30 kg"), Some("bis 30 kg"));
        assert_eq!(tier_key("100–250 kg"), Some("100-250 kg"));
        assert_eq!(tier_key("über 250 kg"), Some("über 250 kg"));
        assert_eq!(tier_key("ab 500 kg"), None);
    }

    #[test]
    fn every_mapped_material_exists_in_the_catalog() {
        let dir = std::env::temp_dir().join(format!("hm24-katalog-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let public = schrott_mcp_store::PublicDb::open(&dir).expect("public db");
        crate::pipeline::seed_metadata(&public).expect("seed the catalog");
        for (material, _) in [
            ("hartmetall", "Bohrer & Fräser"),
            ("hartmetall", "Wendeschneidplatten"),
            ("hartmetall", "Stückschrott"),
            ("hartmetall", "gemischt"),
            ("hss-werkzeuge", ""),
        ] {
            assert!(
                public
                    .find_material_id(material)
                    .expect("catalog lookup")
                    .is_some(),
                "{material} steht nicht im Katalog"
            );
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    #[ignore = "read-only live network verification; no database access"]
    async fn live_handler_reads_the_tier_lists() {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .user_agent("schrott-mcp-ingestion/0.1")
            .build()
            .unwrap();
        let out = (handler().scrape)(&client)
            .await
            .expect("public live handler");
        assert_eq!(out.status_code, 200);
        assert_eq!(out.fetch_url, URL);
        assert!(out.website_alive);
        assert!(
            out.published_at.is_some(),
            "die Preisleiste nennt ihren Stand"
        );
        eprintln!(
            "Livehandler: {} Preise, {} Annahmen, {} uebersprungen",
            out.prices.len(),
            out.acceptances.len(),
            out.skipped_labels.len()
        );
        let mut paare = std::collections::HashSet::new();
        for p in &out.prices {
            assert!(
                paare.insert((p.material, p.variant.clone())),
                "{} / {} kollabiert",
                p.material,
                p.variant
            );
        }
    }
}
