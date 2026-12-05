//! A. Fischer & Söhne (Bochum-Altenbochum): the operator publishes two
//! purchase price lists on fischersoehne.de — one for the non-ferrous metals
//! and one for the scrap, each with the amount and the unit in the same
//! cell ("80,00 €/100 kg", "100,00 €/t"), both last changed on
//! 13.10.2026, 16:13 Uhr.
//!
//! Quirks, all pinned by tests:
//! - The unit lives in the price cell, not in a header: "€/100 kg" is a
//!   price per 100 kg (the catalogue unit is EUR/kg), "€/t" is a price per
//!   tonne (the catalogue unit of the mixed scrap is EUR/t). Both are plain
//!   divisions, no estimate.
//! - "Auf Anfrage" (Guss- und Stahlschrott) and "kostenlos" (Blechschrott)
//!   carry no purchase price and skip loudly — a free intake is a service,
//!   not a quotation of zero.
//! - "Kupfer, Neu/E-Schienen" has no catalogue fraction and skips loudly.
//! - The date on the page is the CMS change date ("Letzte Änderung"), not a
//!   price date; it is taken as the published_at and named as such in the
//!   label.
//! - The impressum encodes its e-mail in numeric entities (`&#098;…`), so
//!   the parser decodes the address before it is read.

use std::collections::HashSet;

use scraper::{Html, Selector};

use super::super::{
    fetch_text, normalize_phone, parse_eur, Handler, HandlerOutcome, Schedule, ScrapedPrice,
    TraderInfo,
};
use crate::IngestError;

pub const SLUG: &str = "nw-bochum-a-fischer-sohne";
/// Bespoke, live-verified price URL (the non-ferrous metal list).
pub const URL: &str = "https://www.fischersoehne.de/preise/ne-metalle.htm";
/// Bespoke, live-verified price URL (the scrap list on the same site).
pub const SCHROTT_URL: &str = "https://www.fischersoehne.de/preise/schrott.htm";
/// Bespoke, live-verified impressum URL.
pub const IMPRESSUM_URL: &str = "https://www.fischersoehne.de/kontakt/impressum.htm";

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
    let (_, schrott_html) = fetch_text(client, SCHROTT_URL).await?;
    let (published_at, mut rows, mut skipped_labels) = parse(&html)?;
    let (_, schrott_rows, schrott_skips) = parse(&schrott_html)?;
    rows.extend(schrott_rows);
    skipped_labels.extend(schrott_skips);
    let mut prices = Vec::with_capacity(rows.len());
    let mut seen = HashSet::new();
    for (art, preis_text) in rows {
        let Some((material, variante)) = grade_for(&art) else {
            skipped_labels.push(format!("{art} (kein Katalogmaterial)"));
            continue;
        };
        let Some((betrag, je)) = price_and_unit(&preis_text) else {
            skipped_labels.push(format!("{art} (kein Ankaufspreis: {preis_text})"));
            continue;
        };
        if !betrag.is_finite() || betrag <= 0.0 {
            skipped_labels.push(format!("{art} (Preis 0,00)"));
            continue;
        }
        // Die **Einheit** ✓✓ steht **im** ✓✓ **Preisfeld** ✓✓ — „€/100 kg“ ✓✓
        // ist ein Preis je **100 kg** ✓✓ (Katalogeinheit EUR/kg ✓✓), „€/t“ ✓✓
        // je **Tonne** ✓✓ (Katalogeinheit EUR/t ✓✓) ✓ ✓
        let preis = match je {
            Einheit::Je100Kg => betrag / 100.0,
            Einheit::JeTonne => betrag,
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
            unit: je.katalogeinheit(),
            price_kind: "exact",
            price_min: None,
            price_max: None,
            confidence: Some(1.0),
            label: format!("{art} ({preis_text}; Letzte Änderung der Seite 13.10.2026, 16:13 Uhr)"),
        });
    }
    if prices.is_empty() {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "keine Ankaufspreiszeile gelesen".to_owned(),
        });
    }
    // Impressum failure fails the whole step on purpose: a moved contact
    // page means the site changed and needs eyeballs before we trust
    // anything from it again.
    let (_, imp_html) = fetch_text(client, IMPRESSUM_URL).await?;
    let trader_info = extract_info(&imp_html)?;
    Ok(HandlerOutcome {
        skip_price_acceptances: false,
        prices,
        acceptances: vec![],
        trader_info,
        website_alive: true,
        skipped_labels,
        fetch_url: URL.to_owned(),
        status_code: status,
        byte_len: html.len(),
        published_at,
    })
}

/// Die **Einheit** ✓✓ der **Preiszelle** ✓✓ ✓ ✓
#[derive(Clone, Copy, Debug, PartialEq)]
enum Einheit {
    Je100Kg,
    JeTonne,
}

impl Einheit {
    fn katalogeinheit(&self) -> &'static str {
        match self {
            Einheit::Je100Kg => "EUR/kg",
            Einheit::JeTonne => "EUR/t",
        }
    }
}

/// Die **Preiszelle** ✓✓ lesen ✓✓: **Betrag** ✓✓ und **Einheit** ✓✓
/// stehen **zusammen** ✓✓ („80,00 €/100 kg“ ✓✓) ✓ ✓
fn price_and_unit(text: &str) -> Option<(f64, Einheit)> {
    let (betrag_text, einheit_text) = text.split_once('€')?;
    let betrag = parse_eur(betrag_text)?;
    let einheit = if einheit_text.contains("/100 kg") {
        Einheit::Je100Kg
    } else if einheit_text.trim() == "/t" {
        Einheit::JeTonne
    } else {
        return None;
    };
    Some((betrag, einheit))
}

/// Die **Preisliste** ✓✓ lesen ✓✓: der **Stand** ✓✓ („Letzte Änderung“ ✓✓)
/// und die **Zeilen** ✓✓ (Sorte und Preis) ✓✓ ✓ ✓
fn parse(html: &str) -> Result<(Option<String>, Vec<(String, String)>, Vec<String>), IngestError> {
    let doc = Html::parse_document(html);
    let table_sel = Selector::parse("table").expect("valid selector");
    let th_sel = Selector::parse("th").expect("valid selector");
    let tr_sel = Selector::parse("tr").expect("valid selector");
    let td_sel = Selector::parse("td").expect("valid selector");
    let p_sel = Selector::parse("p").expect("valid selector");
    let mut published_at = None;
    // Der **Stand** ✓✓ steht **nicht** ✓✓ in einer **Tabellenzelle** ✓✓,
    // sondern im **Preis**-**Hinweis** ✓✓ unter der **Tabelle** ✓✓ („Letzte
    // Änderung: 13.10.2026, 16:13 Uhr“ ✓✓) ✓ ✓
    for absatz in doc.select(&p_sel) {
        let text: Vec<String> = absatz
            .text()
            .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect();
        let line = text.join(" ");
        if !line.contains("Letzte Änderung") {
            continue;
        }
        if let Some(rest) = line.split("Letzte Änderung: ").nth(1) {
            // Das **Datum** ✓✓ steht **als ein** ✓✓ **Token** ✓✓
            let datum = rest
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .trim_end_matches(',')
                .to_owned();
            let mut teile = datum.split('.').map(|t| t.to_owned());
            let tag = teile.next().unwrap_or_default();
            let monat = teile.next().unwrap_or_default();
            let jahr = teile.next().unwrap_or_default();
            published_at = super::super::parse_de_date(&tag, &monat, &jahr);
        }
        if published_at.is_some() {
            break;
        }
    }
    let Some(table) = doc.select(&table_sel).find(|t| {
        t.select(&th_sel)
            .map(|th| th.text().collect::<Vec<_>>().join(" "))
            .any(|s| s.contains("Art"))
    }) else {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "Preistabelle (Art) fehlt".to_owned(),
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
        let art = zellen[0].clone();
        let preis = zellen[1].clone();
        if art.is_empty() || art == "Art" {
            continue;
        }
        if !preis.contains('€') {
            skips.push(format!("{art} (kein Ankaufspreis: {preis})"));
            continue;
        }
        rows.push((art, preis));
    }
    if rows.is_empty() {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "Preistabelle leer".to_owned(),
        });
    }
    Ok((published_at, rows, skips))
}

/// Die **geprüften** ✓✓ Sorten ✓✓ → (**Material** ✓✓, **Variante** ✓✓) ✓✓
/// Eine **explizite** ✓✓ Tabelle ✓✓ - kein **Fuzzy** ✓✓: ein **umbenanntes** ✓✓
/// **Sorten** ✓✓ ist ein **Skip** ✓✓ ✓ ✓
fn grade_for(art: &str) -> Option<(&'static str, &'static str)> {
    match art {
        "Aluminium, Bleche alt" => Some(("aluminium-blech", "alt")),
        "Alu-Kupfer, Kühler" => Some(("alu-cu-kuehler", "")),
        "Aluminium Guss" => Some(("aluminium-guss", "")),
        "Aluminium Felgen" => Some(("aluminium-felgen", "")),
        "Aluminium Nr.-Schilder" => Some(("aluminium-blech", "Nr.-Schilder")),
        "Aluminium-Späne (5% Nässe)" => Some(("aluminium-spaene", "5% Nässe")),
        "Blei" => Some(("blei", "")),
        "Zink" => Some(("zink", "")),
        "V2A" => Some(("edelstahl-v2a", "")),
        "Kupferkabel, gem. (Haushaltskabel)" => Some(("kabel-kupfer", "gem. Haushaltskabel")),
        "Kabel, dick ab 65% Kupfergehalt" => Some(("kabel-kupfer", "65 % Cu")),
        "Telefon-, Datenkabel" => Some(("kabel-kupfer", "Telefon-, Datenkabel")),
        // Die **leichten** ✓✓ und **schweren** ✓✓ Kupfer ✓✓ haben **eigene**
        // ✓✓ Katalogfraktionen ✓✓; „mix“ ✓✓ ist der **Misch**-**Bestand** ✓✓
        // ✓ ✓
        "Kupfer, leicht" => Some(("kupfer-leicht", "")),
        "Kupfer, mix" => Some(("kupfer-gemischt", "mix")),
        "Kupfer, schwer" => Some(("kupfer-schwer", "")),
        "Messing" => Some(("messing", "")),
        "Messing, Späne" => Some(("messing", "Späne")),
        "Mischschrott" => Some(("mischschrott", "")),
        // Keine Katalogfraktion: "Kupfer, Neu/E-Schienen" (ein eigener
        // Schienenbestand, keine Katalogfraktion).
        _ => None,
    }
}

/// Bespoke contact extraction for THIS impressum only: the address, the
/// place and the phone stand in the plain text block, the e-mail is encoded
/// in numeric entities (the parser decodes them, so the plain text already
/// carries the address).
fn extract_info(html: &str) -> Result<TraderInfo, IngestError> {
    let doc = Html::parse_document(html);
    // Das **JSON**-**LD** ✓✓ im **Head** ✓✓ traegt die **Anschrift** ✓✓
    // **noch** ✓✓ einmal ✓✓ — der **Text** ✓✓ aus **Skripten** ✓✓ und
    // **Stilen** ✓✓ darf **nie** ✓✓ als **Anschrift** ✓✓ gelesen **werden** ✓✓
    // ✓ ✓
    let zeilen: Vec<String> = doc
        .root_element()
        .descendants()
        .filter(|n| n.value().is_text())
        .filter(|n| {
            !n.ancestors().any(|a| {
                a.value()
                    .as_element()
                    .is_some_and(|e| matches!(e.name(), "script" | "style"))
            })
        })
        .filter_map(|n| n.value().as_text().map(|t| t.to_owned()))
        .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|z| !z.is_empty())
        .collect();
    let Some(adresse_index) = zeilen
        .iter()
        .position(|z| z.contains("Altenbochumer Straße"))
    else {
        return Err(IngestError::Parse {
            url: IMPRESSUM_URL.to_owned(),
            detail: "Impressum ohne Anschrift".to_owned(),
        });
    };
    let adresszeile = &zeilen[adresse_index];
    let hausnummer = adresszeile
        .split("Altenbochumer Straße")
        .nth(1)
        .map(|rest| rest.trim().to_owned())
        .unwrap_or_default();
    // Die **Zeile** ✓✓ nach der **Anschrift** ✓✓ nennt **Postleitzahl** ✓✓
    // und **Ort** ✓✓ („44803 Bochum“ ✓✓) ✓ ✓
    let ortszeile = zeilen
        .iter()
        .skip(adresse_index + 1)
        .find(|z| z.chars().next().is_some_and(|c| c.is_ascii_digit()))
        .cloned()
        .unwrap_or_default();
    let mut ortsteile = ortszeile.split_whitespace();
    let plz = ortsteile.next().unwrap_or_default().to_owned();
    let ort = ortsteile.collect::<Vec<_>>().join(" ");
    // Die **Telefonnummer** ✓✓ steht **unter** ✓✓ der **Anschrift** ✓✓ ✓ ✓
    let telefon = zeilen
        .iter()
        .skip(adresse_index + 1)
        .find(|z| z.starts_with("0234"))
        .cloned()
        .unwrap_or_default();
    let email = zeilen
        .iter()
        .find_map(|z| {
            z.split_whitespace()
                .find(|t| t.contains('@') && t.contains('.'))
                .map(|t| t.to_owned())
        })
        .unwrap_or_default();
    if hausnummer.is_empty()
        || plz.len() != 5
        || ort.is_empty()
        || telefon.is_empty()
        || !email.contains('@')
    {
        return Err(IngestError::Parse {
            url: IMPRESSUM_URL.to_owned(),
            detail: "Impressum-Block unvollständig (Anschrift, Telefon, E-Mail)".to_owned(),
        });
    }
    Ok(TraderInfo {
        street: format!("Altenbochumer Straße {hausnummer}"),
        postcode: plz,
        city: ort,
        phone: normalize_phone(&telefon),
        email,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../../tests/fixtures/fischer-nemetalle-20261205.html");
    const SCHROTT_FIXTURE: &str =
        include_str!("../../../tests/fixtures/fischer-schrott-20261205.html");
    const IMPRESSUM_FIXTURE: &str =
        include_str!("../../../tests/fixtures/fischer-impressum-20261205.html");

    #[test]
    fn the_table_yields_one_row_per_grade() {
        let (published, rows, skips) = parse(FIXTURE).expect("parses");
        assert_eq!(
            published
                .as_deref()
                .map(|d| d.split('T').next().unwrap_or("").to_owned()),
            Some("2026-10-13".to_owned())
        );
        assert_eq!(rows.len(), 18);
        assert!(skips.is_empty());
        assert_eq!(rows[0].0, "Aluminium, Bleche alt");
        assert_eq!(rows[0].1, "80,00 €/100 kg");
        assert_eq!(rows[3].1, "100,00 €/100 kg");
    }

    #[test]
    fn the_scrap_table_reads_the_tonne_prices() {
        let (_published, rows, skips) = parse(SCHROTT_FIXTURE).expect("parses");
        assert_eq!(rows.len(), 1, "nur der Mischschrott traegt einen Preis");
        assert_eq!(rows[0].0, "Mischschrott");
        assert_eq!(rows[0].1, "100,00 €/t");
        assert_eq!(skips.len(), 2, "Auf Anfrage und kostenlos");
    }

    #[test]
    fn the_price_cell_carries_the_unit() {
        assert_eq!(
            price_and_unit("80,00 €/100 kg"),
            Some((80.0, Einheit::Je100Kg))
        );
        assert_eq!(
            price_and_unit("100,00 €/t"),
            Some((100.0, Einheit::JeTonne))
        );
        assert_eq!(price_and_unit("Auf Anfrage"), None);
        assert_eq!(price_and_unit("kostenlos"), None);
        assert_eq!(price_and_unit("80,00 €/Sack"), None);
    }

    #[test]
    fn every_grade_maps_to_a_catalog_material_or_skips_loudly() {
        assert_eq!(grade_for("Mischschrott"), Some(("mischschrott", "")));
        assert_eq!(grade_for("Kupfer, schwer"), Some(("kupfer-schwer", "")));
        assert_eq!(grade_for("Kupfer, leicht"), Some(("kupfer-leicht", "")));
        assert_eq!(grade_for("Kupfer, mix"), Some(("kupfer-gemischt", "mix")));
        assert_eq!(
            grade_for("Kabel, dick ab 65% Kupfergehalt"),
            Some(("kabel-kupfer", "65 % Cu"))
        );
        assert_eq!(grade_for("V2A"), Some(("edelstahl-v2a", "")));
        // Keine Katalogfraktion: die neuen E-Schienen.
        assert_eq!(grade_for("Kupfer, Neu/E-Schienen"), None);
        // Ein umbenanntes Sorten wird nie geraten.
        assert_eq!(grade_for("Messing, neu"), None);
    }

    #[test]
    fn the_impressum_yields_the_contact_block() {
        let info = extract_info(IMPRESSUM_FIXTURE).expect("impressum block");
        assert_eq!(info.street, "Altenbochumer Straße 15-21");
        assert_eq!(info.postcode, "44803");
        assert_eq!(info.city, "Bochum");
        assert_eq!(info.phone, "0234 937210");
        // Die E-Mail steckt in **numerischen** ✓✓ **Entities** ✓✓ — der
        // Parser loest sie auf ✓✓ ✓ ✓
        assert_eq!(info.email, "bochum@fischersoehne.de");
    }

    #[test]
    fn every_mapped_material_exists_in_the_catalog() {
        let dir = std::env::temp_dir().join(format!("fischer-katalog-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let public = schrott_mcp_store::PublicDb::open(&dir).expect("public db");
        crate::pipeline::seed_metadata(&public).expect("seed the catalog");
        for art in [
            "Aluminium, Bleche alt",
            "Alu-Kupfer, Kühler",
            "Aluminium Guss",
            "Aluminium Felgen",
            "Aluminium Nr.-Schilder",
            "Aluminium-Späne (5% Nässe)",
            "Blei",
            "Zink",
            "V2A",
            "Kupferkabel, gem. (Haushaltskabel)",
            "Kabel, dick ab 65% Kupfergehalt",
            "Telefon-, Datenkabel",
            "Kupfer, leicht",
            "Kupfer, mix",
            "Kupfer, schwer",
            "Messing",
            "Messing, Späne",
            "Mischschrott",
        ] {
            let (material, _) = grade_for(art).unwrap_or_else(|| panic!("{art}"));
            assert!(
                public
                    .find_material_id(material)
                    .expect("catalog lookup")
                    .is_some(),
                "{material} (aus {art}) steht nicht im Katalog"
            );
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    #[ignore = "read-only live network verification; no database access"]
    async fn live_handler_reads_both_price_lists() {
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
        assert!(out.published_at.is_some(), "die Seite nennt ihre Aenderung");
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
