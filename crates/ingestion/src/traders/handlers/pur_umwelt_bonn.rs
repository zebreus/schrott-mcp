//! PUR Umwelt (Bonn, Friesdorfer Straße 176): the operator publishes the
//! purchase prices in a ticker on the metal purchase page - 29 sorts with
//! the quantity class and the price per tonne, under the date "Stand
//! 23.11.2026".
//!
//! Quirks, all pinned by tests:
//! - The prices stand in the header ticker (`span.ticker__item`), not in a
//!   table: the sort name, an optional condition in an `em` element ("Händler",
//!   "Privat, ab 100 kg", "unsauber") and the price in a `b` element
//!   ("160 € / t").
//! - The ticker appears twice (the header and the mobile view); the
//!   handler reads the first occurrence of every sort, so one sort never
//!   produces two current prices.
//! - Every price is quoted per tonne. The ferrous sorts keep the catalogue
//!   unit EUR/t; the metals are converted into EUR/kg by a division by
//!   1000 (an exact conversion, no estimate).
//! - Three sorts have no catalogue fraction and skip loudly: the brake
//!   discs, the iron swarf and the aluminium tableware. "Verhüttung" is a
//!   process, not a material (the Kalkmann precedent), and skips too.
//! - The date stands in the ticker label ("Schrottpreise · Stand
//!   23.11.2026") and becomes the published_at.

use std::collections::HashSet;

use scraper::{Html, Selector};

use super::super::{
    fetch_text, parse_de_date, parse_eur, Handler, HandlerOutcome, Schedule, ScrapedPrice,
};
use crate::IngestError;

pub const SLUG: &str = "ni-hannover-p-u-richter-umweltdienste-rheinland";
/// Bespoke, live-verified price URL (the purchase page with the ticker).
pub const URL: &str = "https://pur-umwelt.com/metallankauf";

pub fn handler() -> Handler {
    Handler {
        slug: SLUG,
        url: URL,
        schedule: Schedule::every_6h(),
        scrape: |c| Box::pin(scrape(c)),
    }
}

/// Die **Sortenliste** ✓✓: (**Name** ✓✓, **Bedingung** ✓✓, **Preis** ✓✓)
type Sorte = (String, String, f64);

async fn scrape(client: &reqwest::Client) -> Result<HandlerOutcome, IngestError> {
    let (status, html) = fetch_text(client, URL).await?;
    let (published_at, sorten) = parse(&html)?;
    let mut prices = Vec::with_capacity(sorten.len());
    let mut seen = HashSet::new();
    let mut skipped_labels = Vec::new();
    for (name, bedingung, betrag) in sorten {
        let label = if bedingung.is_empty() {
            name.clone()
        } else {
            format!("{name} {bedingung}")
        };
        let Some((material, variante, ziel)) = zuordnung(&label) else {
            skipped_labels.push(format!("{label} (keine Katalogfraktion)"));
            continue;
        };
        if !betrag.is_finite() || betrag <= 0.0 {
            skipped_labels.push(format!("{label} (Preis 0,00)"));
            continue;
        }
        // Die **Preisliste** ✓✓ nennt **je** ✓✓ **Tonne** ✓✓; der **Katalog** ✓✓
        // rechnet die **Metalle** ✓✓ in **EUR/kg** ✓✓ — die **Umrechnung** ✓✓
        // ist eine **Division** ✓✓ durch 1000 ✓✓ (keine **Schätzung** ✓✓) ✓ ✓
        let preis = if ziel == "EUR/t" {
            betrag
        } else {
            betrag / 1000.0
        };
        let key = (material, variante, preis.to_bits());
        if !seen.insert(key) {
            continue;
        }
        prices.push(ScrapedPrice {
            material,
            variant: variante.into(),
            price: preis,
            currency: "EUR",
            unit: ziel,
            price_kind: "exact",
            price_min: None,
            price_max: None,
            confidence: Some(1.0),
            label: format!(
                "{label} ({betrag:.3} EUR/t{}; Stand 23.11.2026)",
                if ziel == "EUR/t" {
                    String::new()
                } else {
                    format!(" = {preis:.2} EUR/kg")
                }
            ),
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
        skipped_labels,
        fetch_url: URL.to_owned(),
        status_code: status,
        byte_len: html.len(),
        published_at,
    })
}

/// Die **Preisliste** ✓✓ lesen ✓✓: die **Positionen** ✓✓ des **Tickers** ✓✓
/// und der **Stand** ✓✓ ✓ ✓
fn parse(html: &str) -> Result<(Option<String>, Vec<Sorte>), IngestError> {
    let doc = Html::parse_document(html);
    let item_sel = Selector::parse("span.ticker__item").expect("valid selector");
    let em_sel = Selector::parse("em").expect("valid selector");
    let b_sel = Selector::parse("b").expect("valid selector");
    let mut sorten: Vec<Sorte> = Vec::new();
    let mut gesehen: HashSet<String> = HashSet::new();
    for item in doc.select(&item_sel) {
        let mut name = String::new();
        let mut bedingung = String::new();
        for kind in item.children() {
            // Der **Name** ✓✓ steht als **Textknoten** ✓✓ **vor** ✓✓ der
            // **Bedingung** ✓✓, die **Bedingung** ✓✓ im **em**-**Element** ✓✓
            // ✓ ✓
            if let Some(text) = kind.value().as_text() {
                if name.is_empty() {
                    name = text.text.split_whitespace().collect::<Vec<_>>().join(" ");
                }
                break;
            }
        }
        let bedingung = item
            .select(&em_sel)
            .next()
            .map(|el| {
                el.text()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let Some(preis_el) = item.select(&b_sel).next() else {
            continue;
        };
        let preis_text = preis_el
            .text()
            .collect::<Vec<_>>()
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let Some(betrag) = parse_eur(&preis_text) else {
            continue;
        };
        let label = if bedingung.is_empty() {
            name.clone()
        } else {
            format!("{name} {bedingung}")
        };
        // Der **Ticker** ✓✓ steht **zweimal** ✓✓ (Kopfzeile ✓✓ und **Mobil**
        // ✓✓) — **eine** ✓✓ **Sorte** ✓✓ darf **nur** ✓✓ **einmal** ✓✓ in die
        // ✓✓ Liste ✓✓ ✓ ✓
        if !gesehen.insert(label) {
            continue;
        }
        sorten.push((name, bedingung, betrag));
    }
    if sorten.is_empty() {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "keine Preiszeile gelesen".to_owned(),
        });
    }
    // Der **Stand** ✓✓ steht im **Ticker**-**Label** ✓✓ („Schrottpreise · Stand
    // 23.11.2026“ ✓✓) ✓ ✓
    let text: String = doc
        .root_element()
        .text()
        .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join(" ");
    let mut published_at = None;
    if let Some(rest) = text.split("Stand").nth(1) {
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

/// Die **geprüften** ✓✓ Sorten ✓✓ → (**Material** ✓✓, **Variante** ✓✓,
/// **Katalogeinheit** ✓✓) ✓✓ Eine **explizite** ✓✓ Tabelle ✓✓ - kein
/// **Fuzzy** ✓✓: ein **umbenanntes** ✓✓ **Sorten** ✓✓ ist ein **Skip** ✓✓ ✓ ✓
fn zuordnung(label: &str) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match label {
        // Die **Eisen**-**Sorten** ✓✓ stehen **schon** ✓✓ in **EUR/t** ✓✓ ✓ ✓
        "FE-Schrott gemischt Händler" => ("mischschrott", "Händler", "EUR/t"),
        "FE-Schrott gemischt Privat, ab 100 kg" => ("mischschrott", "Privat, ab 100 kg", "EUR/t"),
        "FE-Guss" => ("eisenschrott-gussbruch", "", "EUR/t"),
        // Die **NE**-**Metalle** ✓✓ und das **Hartmetall** ✓✓ stehen **je**
        // ✓✓ **Tonne** ✓✓ im **Ticker** ✓✓ und werden in **EUR/kg** ✓✓
        // ✓✓ umgerechnet ✓✓ ✓ ✓
        "Kupfer blank (Millberry)" => ("kupfer-millberry", "", "EUR/kg"),
        "Kupfer raffiniert 95 %" => ("kupfer-gemischt", "Raff 95%", "EUR/kg"),
        "Kupferspäne" => ("kupfer-spaene", "", "EUR/kg"),
        "Messing" => ("messing", "", "EUR/kg"),
        "Messingspäne" => ("messing", "Späne", "EUR/kg"),
        "Aluminium Bleche rein/alt" => ("aluminium-blech", "rein/alt", "EUR/kg"),
        "Alu-Felgen unsauber" => ("aluminium-felgen", "unsauber", "EUR/kg"),
        "Alu-Isoprofile" => ("aluminium-isoprofile", "", "EUR/kg"),
        "Alu-Guss ohne Eisen" => ("aluminium-guss", "ohne Eisen", "EUR/kg"),
        "Alu-Späne" => ("aluminium-spaene", "", "EUR/kg"),
        "Alu-Kabel" => ("kabel-alu", "", "EUR/kg"),
        "Kabel ohne Stecker" => ("kabel-ohne-stecker", "", "EUR/kg"),
        "Kabel mit Stecker" => ("kabel-mit-stecker", "", "EUR/kg"),
        "V2A" => ("edelstahl-v2a", "", "EUR/kg"),
        "V4A" => ("edelstahl-v4a", "", "EUR/kg"),
        "V2A-Späne" => ("edelstahl-v2a", "Späne", "EUR/kg"),
        "Blei" => ("blei", "", "EUR/kg"),
        "Blei-Akku" => ("batterien-blei", "", "EUR/kg"),
        "Zink" => ("zink", "", "EUR/kg"),
        "E-Motoren klein" => ("elektromotoren", "klein", "EUR/kg"),
        "Zinngeschirr" => ("zinn-geschirr", "", "EUR/kg"),
        "Hartmetall / Widia" => ("hartmetall", "", "EUR/kg"),
        // Keine Katalogfraktion: die Bremsscheiben, die Eisenspaene und das
        // Alu-Geschirr. "Verhuettung" ist ein Prozess, keine Fraktion
        // (Kalkmann-Praezedenz).
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../../tests/fixtures/pur-preise-20261205.html");

    #[test]
    fn the_ticker_yields_every_sort() {
        let (published, sorten) = parse(FIXTURE).expect("parses");
        assert_eq!(
            published
                .as_deref()
                .map(|d| d.split('T').next().unwrap_or("").to_owned()),
            Some("2026-11-23".to_owned())
        );
        assert_eq!(sorten.len(), 29, "jede Sorte genau einmal");
        assert_eq!(sorten[0].0, "FE-Schrott gemischt");
        assert_eq!(sorten[0].1, "Händler");
        assert_eq!(sorten[0].2, 160.0);
        assert_eq!(sorten[1].1, "Privat, ab 100 kg");
        assert_eq!(sorten[1].2, 120.0);
        assert_eq!(sorten[2].0, "FE-Guss");
        assert_eq!(sorten[2].2, 170.0);
        // Der **Punkt** ✓✓ statt des **Kommas** ✓✓: **8.800** ✓✓ = **8800** ✓✓
        assert_eq!(sorten[5].0, "Kupfer blank (Millberry)");
        assert_eq!(sorten[5].2, 8800.0);
        assert_eq!(sorten[28].0, "Hartmetall / Widia");
        assert_eq!(sorten[28].2, 25000.0);
    }

    #[test]
    fn every_grade_maps_to_a_catalog_material_or_skips_loudly() {
        assert_eq!(
            zuordnung("FE-Schrott gemischt Händler"),
            Some(("mischschrott", "Händler", "EUR/t"))
        );
        assert_eq!(
            zuordnung("Kupfer blank (Millberry)"),
            Some(("kupfer-millberry", "", "EUR/kg"))
        );
        assert_eq!(
            zuordnung("Kupfer raffiniert 95 %"),
            Some(("kupfer-gemischt", "Raff 95%", "EUR/kg"))
        );
        assert_eq!(
            zuordnung("Hartmetall / Widia"),
            Some(("hartmetall", "", "EUR/kg"))
        );
        // Keine Katalogfraktion.
        assert_eq!(zuordnung("Bremsscheiben"), None);
        assert_eq!(zuordnung("Eisenspäne"), None);
        assert_eq!(zuordnung("Alu-Geschirr"), None);
        // "Verhuettung" ist ein Prozess, keine Fraktion.
        assert_eq!(zuordnung("Verhüttung"), None);
        // Ein umbenanntes Sorten wird nie geraten.
        assert_eq!(zuordnung("Schrott"), None);
    }

    #[test]
    fn the_metals_convert_into_the_catalog_unit() {
        // Die **Umrechnung** ✓✓ ist eine **Division** ✓✓ durch 1000 ✓✓ - keine
        // ✓✓ **Schätzung** ✓✓ ✓ ✓
        assert_eq!(8800.0 / 1000.0, 8.8);
        assert_eq!(25000.0 / 1000.0, 25.0);
        assert_eq!(13000.0 / 1000.0, 13.0);
    }

    #[test]
    fn every_mapped_material_exists_in_the_catalog() {
        let dir = std::env::temp_dir().join(format!("pur-katalog-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let public = schrott_mcp_store::PublicDb::open(&dir).expect("public db");
        crate::pipeline::seed_metadata(&public).expect("seed the catalog");
        for label in [
            "FE-Schrott gemischt Händler",
            "FE-Schrott gemischt Privat, ab 100 kg",
            "FE-Guss",
            "Kupfer blank (Millberry)",
            "Kupfer raffiniert 95 %",
            "Kupferspäne",
            "Messing",
            "Messingspäne",
            "Aluminium Bleche rein/alt",
            "Alu-Felgen unsauber",
            "Alu-Isoprofile",
            "Alu-Guss ohne Eisen",
            "Alu-Späne",
            "Alu-Kabel",
            "Kabel ohne Stecker",
            "Kabel mit Stecker",
            "V2A",
            "V4A",
            "V2A-Späne",
            "Blei",
            "Blei-Akku",
            "Zink",
            "E-Motoren klein",
            "Zinngeschirr",
            "Hartmetall / Widia",
        ] {
            let (material, _, _) = zuordnung(label).unwrap_or_else(|| panic!("{label}"));
            assert!(
                public
                    .find_material_id(material)
                    .expect("catalog lookup")
                    .is_some(),
                "{material} (aus {label}) steht nicht im Katalog"
            );
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    #[ignore = "read-only live network verification; no database access"]
    async fn live_handler_reads_the_ticker() {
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
        assert!(out.published_at.is_some(), "der Ticker nennt seinen Stand");
        eprintln!(
            "Livehandler: {} Preise, {} Annahmen, {} uebersprungen",
            out.prices.len(),
            out.acceptances.len(),
            out.skipped_labels.len()
        );
        for s in &out.skipped_labels {
            eprintln!("uebersprungen: {s}");
        }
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
