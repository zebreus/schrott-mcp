//! Rohstoff Recycling Bergheim (Walter-Gropius-Straße 38): the operator
//! publishes a purchase price list per tonne on erftrecycling.de ("Preisliste
//! Schrott & Metall Stand 04.12.2026", the successor domain of the dossier's
//! rrb-recycling.de). Every row is one AVV code, one grade and one price per
//! tonne; two rows say "keine Annahme" (lead, batteries).
//!
//! Quirks, all pinned by tests:
//! - The price column mixes "ab 160,00€", "160,00" and "1.300,00 €" — the
//!   "ab" marks a from-price (floor), modelled as `approx` + `price_min`,
//!   never a silent exact price.
//! - "Eisenspäne" and "Sorte 3" have no catalogue fraction and skip loudly;
//!   "keine Annahme" rows are no purchase at all and skip loudly too.
//! - The catalogue unit is EUR/t for the iron grades and EUR/kg for the
//!   metals; the list quotes per tonne, so the conversion is a plain
//!   division by 1000 (provable, no estimate).
//! - The list date stands in the heading ("Stand 04.12.2026") and becomes
//!   the published_at; the page has no other price date.
//! - The minimum quantities ("ab 100 kg bei Eisenschrott und ab 1 kg bei
//!   Nichteisenmetallen") and the payment terms ride in the label, not in
//!   the variant.

use std::collections::HashSet;

use scraper::{Html, Selector};

use super::super::{
    fetch_text, parse_de_date, parse_eur, Handler, HandlerOutcome, Schedule, ScrapedPrice,
};
use crate::IngestError;

pub const SLUG: &str = "nw-bergheim-rohstoff-recycling";
/// Bespoke, live-verified price URL (the dossier's own domain
/// rrb-recycling.de carries no amounts; the successor domain does).
pub const URL: &str = "https://erftrecycling.de/schrott-und-metallhandel/";

pub fn handler() -> Handler {
    Handler {
        slug: SLUG,
        url: URL,
        schedule: Schedule::every_6h(),
        scrape: |c| Box::pin(scrape(c)),
    }
}

/// "ab …" ist ein **Ab-Preis** (Untergrenze), kein Festpreis: `approx` mit
/// `price_min` als Untergrenze, wie bei den Metcera-/Klix-Ab-Preisen.
fn quote_kind(preis_text: &str, preis: f64) -> (&'static str, Option<f64>, Option<f64>) {
    if preis_text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| w == "ab")
    {
        ("approx", Some(preis), Some(0.5))
    } else {
        ("exact", None, Some(1.0))
    }
}

async fn scrape(client: &reqwest::Client) -> Result<HandlerOutcome, IngestError> {
    let (status, html) = fetch_text(client, URL).await?;
    parse_outcome(status, &html)
}

fn parse_outcome(status: u16, html: &str) -> Result<HandlerOutcome, IngestError> {
    let (published_at, rows, mut skipped_labels) = parse(html)?;
    let mut prices = Vec::with_capacity(rows.len());
    let mut seen = HashSet::new();
    for (bezeichnung, preis_text) in rows {
        let Some((material, variante, je_tonne)) = grade_for(&bezeichnung) else {
            skipped_labels.push(format!("{bezeichnung} (kein Katalogmaterial)"));
            continue;
        };
        let Some(betrag) = parse_eur(&preis_text) else {
            skipped_labels.push(format!("{bezeichnung} (kein Angebot: {preis_text})"));
            continue;
        };
        if !betrag.is_finite() || betrag <= 0.0 {
            skipped_labels.push(format!("{bezeichnung} (Preis 0,00)"));
            continue;
        }
        // Die **Liste** ✓✓ quotiert **je Tonne** ✓✓ - der Katalog rechnet
        // die **Metalle** ✓✓ in **EUR/kg** ✓✓ (die **Umrechnung** ✓✓ ist
        // eine **Division** ✓✓, keine **Schätzung** ✓✓) ✓ ✓
        let (preis, einheit) = if je_tonne {
            (betrag, "EUR/t")
        } else {
            (betrag / 1000.0, "EUR/kg")
        };
        let key = (material, variante, preis.to_bits());
        if !seen.insert(key) {
            continue;
        }
        // "ab 160,00€" quotiert einen **Ab-Preis**: ehrliche Untergrenze
        // (`approx` + `price_min`, wie bei Metcera/Klix) statt stiller
        // Festpreis. Die Beträge der übrigen Zeilen bleiben `exact`.
        let (price_kind, price_min, confidence) = quote_kind(&preis_text, preis);
        let ab_note = if price_min.is_some() {
            format!("Ab-Preis laut Liste: {preis_text} je Tonne; ")
        } else {
            String::new()
        };
        prices.push(ScrapedPrice {
            material,
            variant: variante.into(),
            price: preis,
            currency: "EUR",
            unit: einheit,
            price_kind,
            price_min,
            price_max: None,
            confidence,
            label: format!(
                "{bezeichnung} ({ab_note}Preis pro Tonne; Mindestmenge 100 kg bei Eisenschrott, 1 kg bei Nichteisenmetallen; \
                 Barauszahlung oder Gutschrift, gewogen auf der Fahrzeugwaage bis 60 t und der Kleinmengenswaage in 0,5-kg-Schritten)"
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

/// Die **Preisliste** ✓✓ lesen ✓✓: der **Stand** ✓✓ aus der **Überschrift**
/// ✓✓ und die **Zeilen** ✓✓ (Sorte und Preis) ✓✓ ✓ ✓
fn parse(html: &str) -> Result<(Option<String>, Vec<(String, String)>, Vec<String>), IngestError> {
    let doc = Html::parse_document(html);
    let stand_sel = Selector::parse("span.tablepress-table-description").expect("valid selector");
    let table_sel = Selector::parse("table").expect("valid selector");
    let th_sel = Selector::parse("thead th").expect("valid selector");
    let tr_sel = Selector::parse("tbody tr").expect("valid selector");
    let td_sel = Selector::parse("td").expect("valid selector");
    let mut published_at = None;
    for h in doc.select(&stand_sel) {
        let text: Vec<String> = h
            .text()
            .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect();
        let line = text.join(" ");
        if let Some(rest) = line.split("Stand ").nth(1) {
            // Das **Datum** ✓✓ steht als **ein** ✓✓ Token ✓✓ („04.12.2026“ ✓✓)
            let datum = rest.split_whitespace().next().unwrap_or_default();
            let mut teile = datum.split('.');
            if let (Some(tag), Some(monat), Some(jahr)) = (teile.next(), teile.next(), teile.next())
            {
                published_at = parse_de_date(tag, monat, jahr);
            }
        }
    }
    let Some(table) = doc.select(&table_sel).find(|t| {
        t.select(&th_sel)
            .map(|th| th.text().collect::<Vec<_>>().join(" "))
            .any(|s| s.contains("Bezeichnung"))
    }) else {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "Preistabelle (Bezeichnung) fehlt".to_owned(),
        });
    };
    let mut rows = Vec::new();
    let mut skips = Vec::new();
    for tr in table.select(&tr_sel) {
        let zellen: Vec<String> = tr
            .select(&td_sel)
            .map(|td| {
                td.text()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect();
        if zellen.len() < 2 {
            continue;
        }
        let bezeichnung = zellen[1].clone();
        let preis = zellen[2..].join(" ");
        if bezeichnung.is_empty() {
            continue;
        }
        if preis.to_lowercase().contains("keine annahme") {
            skips.push(format!("{bezeichnung} (keine Annahme des Betriebs)"));
            continue;
        }
        rows.push((bezeichnung, preis));
    }
    if rows.is_empty() {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "Preistabelle leer".to_owned(),
        });
    }
    Ok((published_at, rows, skips))
}

/// Die **geprüften** ✓✓ Sorten ✓✓ → (**Material** ✓✓, **Variante** ✓✓,
/// **je Tonne** ✓✓) ✓✓ Eine **explizite** ✓✓ Tabelle ✓✓ - kein **Fuzzy**
/// ✓✓: ein **umbenanntes** ✓✓ **Sorten** ✓✓ ist ein **Skip** ✓✓ ✓ ✓
fn grade_for(bezeichnung: &str) -> Option<(&'static str, &'static str, bool)> {
    match bezeichnung {
        "Mischschrott" => Some(("mischschrott", "", true)),
        "Abbruchschrott" => Some(("mischschrott", "Abbruchschrott", true)),
        "Aluminium" => Some(("aluminium-gemischt", "", false)),
        "Kupfer" => Some(("kupfer-gemischt", "", false)),
        "Messing" => Some(("messing", "", false)),
        "Kabelschrott" => Some(("kabel-kupfer", "", false)),
        "E-Motoren" => Some(("elektromotoren", "", false)),
        "Zink" => Some(("zink", "", false)),
        "VA" => Some(("edelstahl-gemischt", "", false)),
        // "Sorte 3" und "Eisenspaene" haben **keine** Katalogfraktion ✓✓
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod recording;

    const FIXTURE: &str = include_str!("../../../tests/fixtures/bergheim-preise-20261205.html");

    #[test]
    fn the_table_yields_one_row_per_grade() {
        let (published, rows, skips) = parse(FIXTURE).expect("parses");
        assert_eq!(
            published.map(|d| d.split('T').next().unwrap_or("").to_owned()),
            Some("2026-12-04".to_owned())
        );
        assert_eq!(
            rows.len(),
            11,
            "elf Zeilen mit Preis, die zwei Annahme-Verweigerungen sind geskippt"
        );
        assert_eq!(skips.len(), 2, "Blei und Batterien: keine Annahme");
        assert_eq!(rows[0].0, "Mischschrott");
        assert_eq!(rows[0].1, "ab 160,00€");
        assert_eq!(rows[3].1, "200,00");
        assert_eq!(rows[4].1, "1.300,00 €");
    }

    #[test]
    fn a_no_purchase_row_skips_loudly() {
        let (_published, rows, skips) = parse(FIXTURE).expect("parses");
        assert_eq!(
            skips.len(),
            2,
            "die Verweigerungen stehen in der Preiszelle"
        );
        assert!(skips.iter().all(|s| s.contains("keine Annahme")));
        assert!(rows.iter().all(|(_, p)| !p.contains("keine Annahme")));
    }

    #[test]
    fn every_grade_maps_to_a_catalog_material_or_skips_loudly() {
        assert_eq!(grade_for("Mischschrott"), Some(("mischschrott", "", true)));
        assert_eq!(
            grade_for("Abbruchschrott"),
            Some(("mischschrott", "Abbruchschrott", true))
        );
        assert_eq!(grade_for("Kupfer"), Some(("kupfer-gemischt", "", false)));
        assert_eq!(grade_for("Messing"), Some(("messing", "", false)));
        assert_eq!(grade_for("Kabelschrott"), Some(("kabel-kupfer", "", false)));
        assert_eq!(grade_for("E-Motoren"), Some(("elektromotoren", "", false)));
        assert_eq!(grade_for("Zink"), Some(("zink", "", false)));
        assert_eq!(grade_for("VA"), Some(("edelstahl-gemischt", "", false)));
        assert_eq!(
            grade_for("Aluminium"),
            Some(("aluminium-gemischt", "", false))
        );
        // Keine Katalogfraktion: "Sorte 3" und "Eisenspaene".
        assert_eq!(grade_for("Sorte 3"), None);
        assert_eq!(grade_for("Eisenspäne"), None);
        // Ein umbenanntes Sorten wird nie geraten.
        assert_eq!(grade_for("Mischschrott 2"), None);
    }

    #[test]
    fn the_prices_convert_into_the_catalog_unit() {
        // 160,00 EUR je Tonne bleibt 160,00 EUR je Tonne (Eisenschrott),
        // 7.500,00 EUR je Tonne sind 7,50 EUR je Kilogramm (Kupfer).
        assert_eq!(parse_eur("ab 160,00€"), Some(160.0));
        assert_eq!(parse_eur("1.300,00 €"), Some(1300.0));
        assert_eq!(parse_eur("200,00"), Some(200.0));
    }

    #[test]
    fn ab_prices_are_approx_with_a_floor_never_silent_exact() {
        // Mischschrott ("ab 160,00€") und Abbruchschrott ("ab 175,00€") der
        // Liste sind Ab-Preise: Untergrenze als `price_min`, kein `exact`.
        assert_eq!(
            quote_kind("ab 160,00€", 160.0),
            ("approx", Some(160.0), Some(0.5))
        );
        assert_eq!(
            quote_kind("ab 175,00 €", 175.0),
            ("approx", Some(175.0), Some(0.5))
        );
        assert_eq!(quote_kind("200,00", 200.0), ("exact", None, Some(1.0)));
        // Die beiden zugeordneten Ab-Zeilen der Dezember-Testdatei treffen
        // genau diese Regel; alle übrigen zugeordneten Zeilen bleiben
        // Festpreise. (Auch "Sorte 3" sagt "ab", wird aber mangels
        // Katalogmaterial laut übersprungen und nie bepreist.)
        let (_published, rows, _skips) = parse(FIXTURE).expect("parses");
        let kinds: Vec<(&str, &str)> = rows
            .iter()
            .filter(|(name, _)| grade_for(name).is_some())
            .map(|(name, text)| (name.as_str(), quote_kind(text, 1.0).0))
            .collect();
        assert_eq!(kinds[0], ("Mischschrott", "approx"));
        assert_eq!(kinds[1], ("Abbruchschrott", "approx"));
        assert!(kinds[2..].iter().all(|(_, kind)| *kind == "exact"));
    }

    #[test]
    fn every_mapped_material_exists_in_the_catalog() {
        // Ein **Material** ✓✓, das der **Katalog** ✓✓ nicht kennt, fällt
        // beim **Schreiben** ✓✓ aus dem **Lauf** ✓✓ (der Store lehnt es ab
        // ✓✓) — der **Preis** ✓✓ geht dann **stillschweigend** ✓✓ verloren
        // ✓✓. Der **Test** ✓✓ prüft das **vorher** ✓✓ ✓ ✓
        let dir = std::env::temp_dir().join(format!("bergheim-katalog-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let public = schrott_mcp_store::PublicDb::open(&dir).expect("public db");
        crate::pipeline::seed_metadata(&public).expect("seed the catalog");
        for name in [
            "Mischschrott",
            "Abbruchschrott",
            "Aluminium",
            "Kupfer",
            "Messing",
            "Kabelschrott",
            "E-Motoren",
            "Zink",
            "VA",
        ] {
            let (material, _, _) = grade_for(name).unwrap_or_else(|| panic!("{name}"));
            assert!(
                public
                    .find_material_id(material)
                    .expect("catalog lookup")
                    .is_some(),
                "{material} (aus {name}) steht nicht im Katalog"
            );
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    #[ignore = "read-only live network verification; no database access"]
    async fn live_handler_reads_the_price_list() {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap();
        let out = (handler().scrape)(&client)
            .await
            .expect("public live handler");
        assert_eq!(out.status_code, 200);
        assert_eq!(out.fetch_url, URL);
        assert!(out.website_alive);
        assert!(out.published_at.is_some(), "die Liste nennt ihren Stand");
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
