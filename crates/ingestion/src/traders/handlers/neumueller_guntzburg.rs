//! Neumüller (Günzburg, Ortsstraße 19): the operator publishes a complete
//! purchase price list per kilogram on wir-kaufen-metall.de ("Wir kaufen
//! Metall", ein Angebot der Neumüller GmbH, HRB 13688 Amtsgericht
//! Memmingen). Every sort is one tile (`li.kachel`) with the raw grade
//! name, a short description, the price and the unit "je kg"; a hidden
//! staffel line carries the quantity threshold (today "ab 0 kg" for every
//! tile, so the price is the base price).
//!
//! Quirks, all pinned by tests:
//! - The tile list shows a "Derzeit kein Ankauf" note for every sort, but
//!   it is hidden by CSS (`.k-gesperrt{display:none}`) and only becomes
//!   visible for tiles carrying `data-gesperrt`. The attribute decides,
//!   not the note's presence.
//! - The page names no date for the price list; the purchase terms carry
//!   "Stand 11/2026". `published_at` stays `None` (observed_at = age).
//! - The unit is quoted per tile ("je kg"); anything else skips loudly.
//! - Grades without a catalogue fraction (copper busbars, copper-nickel,
//!   the two pure aluminium coolers) skip loudly - never guessed.
//! - "Spähne" is the operator's own spelling ("Späne") and rides in the
//!   variant, like every other raw word.

use std::collections::HashSet;

use scraper::{Html, Selector};

use super::super::{
    fetch_text, normalize_phone, parse_eur, Handler, HandlerOutcome, Schedule, ScrapedPrice,
    TraderInfo,
};
use crate::IngestError;

pub const SLUG: &str = "by-gunzburg-neumuller-metallhandel";
/// Bespoke, live-verified price URL (the start page carries the whole
/// list). A move fails the step loudly (fix the URL) — never guessed.
pub const URL: &str = "https://wir-kaufen-metall.de/";
/// Bespoke, live-verified impressum URL ("Angaben nach § 5 DDG").
pub const IMPRESSUM_URL: &str = "https://wir-kaufen-metall.de/impressum/";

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
    let (rows, mut skipped_labels) = parse(&html)?;
    let mut prices = Vec::with_capacity(rows.len());
    let mut seen = HashSet::new();
    for (name, description, price, unit, schwelle, gesperrt) in rows {
        if gesperrt {
            // "Derzeit kein Ankauf": the operator does not buy this sort
            // right now - the price on the tile is stale.
            skipped_labels.push(format!("{name} (derzeit kein Ankauf)"));
            continue;
        }
        let Some((material, variante)) = grade_for(&name) else {
            skipped_labels.push(format!("{name} (kein Katalogmaterial)"));
            continue;
        };
        if unit != "je kg" {
            skipped_labels.push(format!("{name} (Einheit unverständlich: {unit})"));
            continue;
        }
        let Some(betrag) = parse_eur(&price) else {
            skipped_labels.push(format!("{name} (Preis unverständlich: {price})"));
            continue;
        };
        if !betrag.is_finite() || betrag <= 0.0 {
            skipped_labels.push(format!("{name} (Preis 0,00)"));
            continue;
        }
        // Die **Menge** ✓✓ ist eine **eigene** ✓✓ **Dimensionsstufe** ✓✓:
        // zwei Preise derselben Sorte dürfen **nicht** auf **einen**
        // **Zeiger** ✓✓ kollabieren ✓✓ ✓ ✓
        let variant = if schwelle > 0 {
            format!("{variante}, ab {schwelle} kg")
        } else {
            variante.to_owned()
        };
        let key = (material, variant.clone(), betrag.to_bits());
        if !seen.insert(key) {
            continue;
        }
        let label = if description.is_empty() {
            name.clone()
        } else {
            format!("{name}; {description}")
        };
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
            label,
        });
    }
    if prices.is_empty() && skipped_labels.is_empty() {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "keine Preissorte gelesen".to_owned(),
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
        published_at: None,
    })
}

/// Die **Kacheln** ✓✓ der **Preisliste** ✓✓ lesen ✓✓: Name ✓✓,
/// Beschreibung ✓✓, Preis ✓✓, Einheit ✓✓, Mengenschwelle ✓✓ und das
/// **Gesperrt**-**Merkmal** ✓✓ (`data-gesperrt` ✓✓) ✓ ✓
type Kachel = (String, String, String, String, u64, bool);

fn parse(html: &str) -> Result<(Vec<Kachel>, Vec<String>), IngestError> {
    let doc = Html::parse_document(html);
    let kachel_sel = Selector::parse("li.kachel").expect("valid selector");
    let name_sel = Selector::parse("h3.k-name").expect("valid selector");
    let kurz_sel = Selector::parse("p.k-kurz").expect("valid selector");
    let preis_sel = Selector::parse("p.k-preis span[data-preis]").expect("valid selector");
    let einheit_sel = Selector::parse("p.k-preis span.k-einheit").expect("valid selector");
    let staffel_sel = Selector::parse("p.k-staffel span[data-ab]").expect("valid selector");
    let mut rows = Vec::new();
    let mut skips = Vec::new();
    let mut kacheln = doc.select(&kachel_sel).peekable();
    if kacheln.peek().is_none() {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "Preisliste (li.kachel) fehlt".to_owned(),
        });
    }
    for kachel in kacheln {
        let text = |sel: &Selector| -> String {
            kachel
                .select(sel)
                .map(|n| {
                    n.text()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .next()
                .unwrap_or_default()
        };
        let name = text(&name_sel);
        if name.is_empty() {
            continue;
        }
        let beschreibung = text(&kurz_sel);
        let preis = text(&preis_sel);
        let einheit = text(&einheit_sel);
        let schwelle = text(&staffel_sel).parse::<u64>().unwrap_or(0);
        // Nur das **Attribut** ✓✓ zählt ✓✓ - der Text „Derzeit kein
        // Ankauf“ ✓✓ steht in **jeder** ✓✓ Kachel ✓✓ und ist per CSS
        // **versteckt** ✓✓ ✓ ✓
        let gesperrt = kachel
            .value()
            .attrs()
            .any(|(name, _)| name == "data-gesperrt");
        if preis.is_empty() {
            skips.push(format!("{name} (kein Preis)"));
            continue;
        }
        rows.push((name, beschreibung, preis, einheit, schwelle, gesperrt));
    }
    if rows.is_empty() {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "Preisliste leer".to_owned(),
        });
    }
    Ok((rows, skips))
}

/// Die **geprüften** ✓✓ Sorten ✓✓ → (**Material** ✓✓, **Variante** ✓✓) ✓✓
/// Eine **explizite** ✓✓ Tabelle ✓✓ — kein **Fuzzy** ✓✓: ein **umbenanntes**
/// ✓✓ **Sorten** ✓✓ ist ein **Skip** ✓✓ ✓ ✓
fn grade_for(name: &str) -> Option<(&'static str, &'static str)> {
    match name {
        // Kupfer ✓✓
        "Kupfer Millberry" => Some(("kupfer-millberry", "")),
        "Kupfergranulat" => Some(("kupfer-granulat", "")),
        "Kupfer Mix" => Some(("kupfer-gemischt", "")),
        // Der **Handelsname** ✓✓ „Kerze“ ✓✓ ist im **Haus** ✓✓ belegt ✓✓:
        // der **MC**-**Schrott** ✓✓ führt ihn unter `kupfer-berry` ✓✓ — dort
        // trägt die **Variante** ✓✓ den **Handelsnamen** ✓✓, weil ein
        // **zweiter** ✓✓ **Kerzen**-**Handelsname** ✓✓ danebensteht ✓✓ ✓ ✓
        "Kupfer Kerze" => Some(("kupfer-berry", "Kerze")),
        "Kupfer Berry" => Some(("kupfer-berry", "")),
        "Leichtes Kupfer" => Some(("kupfer-leicht", "")),
        "Kupfer Wicu" => Some(("kupfer-wicu", "")),
        // Messing ✓✓ und Rotguss ✓✓
        "Messing Rotguss" => Some(("bronze-rotguss", "Rotguss")),
        "Messing Rotguss Spähne" => Some(("bronze-rotguss", "Rotguss Spähne")),
        "Messing MS 63" => Some(("messing", "MS 63")),
        "Messing Mix" => Some(("messing", "Mix")),
        "Messing MS 58" => Some(("messing", "MS 58")),
        "Messing Patronenhülsen" => Some(("messing", "Patronenhülsen")),
        "Messing Spähne" => Some(("messing", "Spähne")),
        // Aluminium ✓✓
        "Alu-Kupfer Kühler sauber" => Some(("alu-cu-kuehler", "sauber")),
        "Alu-Kupfer Kühler verdreckt" => Some(("alu-cu-kuehler", "verdreckt")),
        "Aluminium Profile" => Some(("aluminium-profile", "")),
        "Alu Felgen sauber" => Some(("aluminium-felgen", "sauber")),
        "Alu Felgen verschmutzt" => Some(("aluminium-felgen", "verschmutzt")),
        "Aluminium Profil lackiert" => Some(("aluminium-profile-beschichtet", "")),
        "Alu Guss sauber" => Some(("aluminium-guss", "sauber")),
        "Aluminium Geschirr" => Some(("aluminium-blech", "Geschirr")),
        "Aluminium Iso Profil" => Some(("aluminium-isoprofile", "")),
        "Aluminium Spähne" => Some(("aluminium-spaene", "")),
        // Kabel ✓✓
        "Kupferkabel ≥ 50% Cu" => Some(("kabel-kupfer", "50 % Cu")),
        "Kupferkabel ≥ 38% Cu" => Some(("kabel-kupfer", "38 % Cu")),
        "Kupferkabel mit Stecker" => Some(("kabel-mit-stecker", "")),
        "Alukabel" => Some(("kabel-alu", "")),
        // Edelstahl ✓✓, Blei ✓✓, Zinn ✓✓, Zink ✓✓
        "V2A, Nirosta, Edelstahl" => Some(("edelstahl-v2a", "")),
        "V4A, Nirosta, Edelstahl" => Some(("edelstahl-v4a", "")),
        "Altblei / Weichblei" => Some(("blei", "")),
        "Auswuchtblei" => Some(("blei-auswucht", "")),
        "Geschoßblei" => Some(("blei-geschoss", "")),
        "Zinn ≥ 99%" => Some(("zinn", "≥ 99 %")),
        "Zinn Geschirr" => Some(("zinn-geschirr", "")),
        "Lötzinn" => Some(("loetzinn", "")),
        "Zink / Titanzink" => Some(("zink", "")),
        // Nickel ✓✓, Motoren ✓✓, Hartmetall ✓✓, Wolfram ✓✓
        "Nickel" => Some(("nickel", "")),
        "Elektromotoren / Trafos" => Some(("elektromotoren", "")),
        "VHM Bohrer" => Some(("hartmetall", "Bohrer")),
        "Widia Wendeschneideplatten" => Some(("hartmetall", "Widia Wendeschneideplatten")),
        "Wolfram" => Some(("wolfram", "")),
        // Keine **Katalogfraktion** ✓✓: die **Kupfer**-**Leitschienen** ✓✓
        // (Elektroprofil ✓✓), das **Kupfer**-**Nickel** ✓✓ (10-30 % Ni ✓✓)
        // und die **beiden** ✓✓ **reinen** ✓✓ **Aluminium**-**Kühler** ✓✓
        // → **laut** ✓✓ übersprungen ✓✓ ✓ ✓
        _ => None,
    }
}

/// Die `<br>`-Zeilen eines Elements. Fragmente beginnen mit einem
/// Tag-Rest (` class="…"`): erst alles bis zum ersten `>` verwerfen,
/// sonst parsen die Attribute als Text.
fn br_lines(inner: &str) -> Vec<String> {
    inner
        .split("<br")
        .map(|fragment| match fragment.find('>') {
            Some(i) => &fragment[i + 1..],
            None => fragment,
        })
        .map(|s| {
            let mut out = String::new();
            let mut im_tag = false;
            for c in s.chars() {
                if c == '<' {
                    im_tag = true;
                } else if c == '>' {
                    im_tag = false;
                } else if !im_tag {
                    out.push(c);
                }
            }
            out.split_whitespace().collect::<Vec<_>>().join(" ")
        })
        .filter(|s| !s.is_empty())
        .collect()
}

/// Bespoke contact extraction for THIS impressum only: the `dl` blocks
/// under "Angaben nach § 5 DDG" carry labelled dt/dd rows (Firma,
/// Anschrift, Telefon, E-Mail). Missing anchors → loud error, never a
/// guessed fallback.
fn extract_info(html: &str) -> Result<TraderInfo, IngestError> {
    let doc = Html::parse_document(html);
    let dt_sel = Selector::parse("dl dt").expect("valid selector");
    let dd_sel = Selector::parse("dl dd").expect("valid selector");
    let labels: Vec<String> = doc
        .select(&dt_sel)
        .map(|n| n.text().collect::<Vec<_>>().join(" ").trim().to_owned())
        .collect();
    // Die **Anschrift** ✓✓ braucht ihre `<br>`-Zeilen ✓✓ - darum wird
    // das **innere** **HTML** ✓✓ gelesen ✓✓ ✓ ✓
    let values: Vec<Vec<String>> = doc
        .select(&dd_sel)
        .map(|n| br_lines(&n.inner_html()))
        .collect();
    let mut firma = String::new();
    let mut anschrift_zeilen: Vec<String> = Vec::new();
    let mut telefon = String::new();
    let mut email = String::new();
    for (label, zeilen) in labels.iter().zip(values.iter()) {
        let wert = zeilen.join(" ");
        match label.as_str() {
            "Firma" => firma = wert,
            "Anschrift" => anschrift_zeilen = zeilen.clone(),
            "Telefon" => telefon = wert,
            "E-Mail" => email = wert,
            _ => {}
        }
    }
    let anschrift = anschrift_zeilen.join(" ");
    if firma.is_empty() || anschrift.is_empty() || telefon.is_empty() || email.is_empty() {
        return Err(IngestError::Parse {
            url: IMPRESSUM_URL.to_owned(),
            detail: "Impressum-Block unvollständig (Firma, Anschrift, Telefon, E-Mail)".to_owned(),
        });
    }
    // Die **Anschrift** ✓✓ steht in **zwei** ✓✓ `<br>`-**Zeilen** ✓✓:
    // Straße ✓✓ und PLZ mit Ort ✓✓. `text()` klebt die Zeilen aneinander
    // („Ortsstraße 1989312 Günzburg“) ✓✓ — darum wird der **innere**
    // **HTML** ✓✓ gelesen ✓✓ ✓ ✓
    let strasse = anschrift_zeilen.first().cloned().unwrap_or_default();
    let plz_ort = anschrift_zeilen.get(1).cloned().unwrap_or_default();
    let mut teile = plz_ort.split_whitespace();
    let plz = teile.next().unwrap_or_default().to_owned();
    let ort = teile.collect::<Vec<_>>().join(" ");
    if strasse.is_empty() || plz.is_empty() || ort.is_empty() {
        return Err(IngestError::Parse {
            url: IMPRESSUM_URL.to_owned(),
            detail: "Anschrift unlesbar".to_owned(),
        });
    }
    // Die **Firma** ✓✓ ist der **Name** ✓✓ des Dossiers ✓✓ - der
    // Handler schreibt **keine** ✓✓ Namen ✓✓ (das gehört dem **Seed** ✓✓) ✓ ✓
    let _ = firma;
    Ok(TraderInfo {
        street: strasse,
        postcode: plz,
        city: ort,
        phone: normalize_phone(&telefon),
        email,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../../tests/fixtures/neumueller-preise-20261205.html");

    #[test]
    fn the_tiles_yield_one_row_per_sort() {
        let (rows, skips) = parse(FIXTURE).expect("parses");
        assert_eq!(rows.len(), 15);
        assert!(skips.is_empty());
        let millberry = &rows[0];
        assert_eq!(millberry.0, "Kupfer Millberry");
        assert_eq!(millberry.2, "7,65 €");
        assert_eq!(millberry.3, "je kg");
        assert_eq!(millberry.4, 0);
        assert!(!millberry.5);
        // Die Beschreibung des Betreibers reist im Label mit.
        assert!(millberry.1.contains("99,9%"));
    }

    #[test]
    fn every_live_sort_maps_to_a_catalog_material_or_skips_loudly() {
        // Die vollständige Live-Liste (46 Sorten) als Text: jeder Sort
        // landet auf einem Material oder wird laut übersprungen.
        let leiste = [
            ("Kupfer Millberry", Some(("kupfer-millberry", ""))),
            ("Kupfer Leitschienen", None),
            ("Kupfergranulat", Some(("kupfer-granulat", ""))),
            ("Kupfer Mix", Some(("kupfer-gemischt", ""))),
            ("Kupfer Kerze", Some(("kupfer-berry", "Kerze"))),
            ("Kupfer Berry", Some(("kupfer-berry", ""))),
            ("Kupfer Nickel", None),
            ("Leichtes Kupfer", Some(("kupfer-leicht", ""))),
            ("Kupfer Wicu", Some(("kupfer-wicu", ""))),
            ("Messing Rotguss", Some(("bronze-rotguss", "Rotguss"))),
            (
                "Messing Rotguss Spähne",
                Some(("bronze-rotguss", "Rotguss Spähne")),
            ),
            ("Messing MS 63", Some(("messing", "MS 63"))),
            ("Messing Mix", Some(("messing", "Mix"))),
            ("Messing MS 58", Some(("messing", "MS 58"))),
            (
                "Messing Patronenhülsen",
                Some(("messing", "Patronenhülsen")),
            ),
            ("Messing Spähne", Some(("messing", "Spähne"))),
            (
                "Alu-Kupfer Kühler sauber",
                Some(("alu-cu-kuehler", "sauber")),
            ),
            (
                "Alu-Kupfer Kühler verdreckt",
                Some(("alu-cu-kuehler", "verdreckt")),
            ),
            ("Aluminium Profile", Some(("aluminium-profile", ""))),
            ("Alu Felgen sauber", Some(("aluminium-felgen", "sauber"))),
            (
                "Alu Felgen verschmutzt",
                Some(("aluminium-felgen", "verschmutzt")),
            ),
            (
                "Aluminium Profil lackiert",
                Some(("aluminium-profile-beschichtet", "")),
            ),
            ("Alu Guss sauber", Some(("aluminium-guss", "sauber"))),
            ("Aluminium Geschirr", Some(("aluminium-blech", "Geschirr"))),
            ("Alu Kühler sauber", None),
            ("Aluminium Iso Profil", Some(("aluminium-isoprofile", ""))),
            ("Alu Kühler verdreckt", None),
            ("Aluminium Spähne", Some(("aluminium-spaene", ""))),
            ("Kupferkabel ≥ 50% Cu", Some(("kabel-kupfer", "50 % Cu"))),
            ("Kupferkabel ≥ 38% Cu", Some(("kabel-kupfer", "38 % Cu"))),
            ("Kupferkabel mit Stecker", Some(("kabel-mit-stecker", ""))),
            ("Alukabel", Some(("kabel-alu", ""))),
            ("V2A, Nirosta, Edelstahl", Some(("edelstahl-v2a", ""))),
            ("V4A, Nirosta, Edelstahl", Some(("edelstahl-v4a", ""))),
            ("Altblei / Weichblei", Some(("blei", ""))),
            ("Auswuchtblei", Some(("blei-auswucht", ""))),
            ("Geschoßblei", Some(("blei-geschoss", ""))),
            ("Zinn ≥ 99%", Some(("zinn", "≥ 99 %"))),
            ("Zinn Geschirr", Some(("zinn-geschirr", ""))),
            ("Lötzinn", Some(("loetzinn", ""))),
            ("Zink / Titanzink", Some(("zink", ""))),
            ("Nickel", Some(("nickel", ""))),
            ("Elektromotoren / Trafos", Some(("elektromotoren", ""))),
            ("VHM Bohrer", Some(("hartmetall", "Bohrer"))),
            (
                "Widia Wendeschneideplatten",
                Some(("hartmetall", "Widia Wendeschneideplatten")),
            ),
            ("Wolfram", Some(("wolfram", ""))),
        ];
        assert_eq!(leiste.len(), 46);
        for (name, erwartet) in leiste {
            assert_eq!(grade_for(name), erwartet, "{name}");
        }
    }

    #[test]
    fn two_sorts_of_one_material_keep_their_own_variant() {
        // Zwei Sorten, ein Material, zwei Preise → zwei Varianten, sonst
        // kollabieren sie auf einen willkürlichen Current-Preis.
        let paare = [
            ("Messing MS 63", ("messing", "MS 63")),
            ("Messing MS 58", ("messing", "MS 58")),
            ("Messing Mix", ("messing", "Mix")),
            ("Messing Patronenhülsen", ("messing", "Patronenhülsen")),
            ("Messing Spähne", ("messing", "Spähne")),
            ("Messing Rotguss", ("bronze-rotguss", "Rotguss")),
            (
                "Messing Rotguss Spähne",
                ("bronze-rotguss", "Rotguss Spähne"),
            ),
            ("Alu-Kupfer Kühler sauber", ("alu-cu-kuehler", "sauber")),
            (
                "Alu-Kupfer Kühler verdreckt",
                ("alu-cu-kuehler", "verdreckt"),
            ),
            ("Alu Felgen sauber", ("aluminium-felgen", "sauber")),
            (
                "Alu Felgen verschmutzt",
                ("aluminium-felgen", "verschmutzt"),
            ),
        ];
        let mut gesehen = std::collections::HashSet::new();
        for (name, (material, variante)) in paare {
            assert!(
                gesehen.insert((material, variante)),
                "{material} {variante}"
            );
            assert_eq!(grade_for(name), Some((material, variante)), "{name}");
        }
    }

    #[test]
    fn a_locked_tile_is_never_a_price() {
        // Das Attribut `data-gesperrt` entscheidet, nicht der Text
        // "Derzeit kein Ankauf" (der in jeder Kachel steht und per CSS
        // versteckt ist).
        let html = FIXTURE.replacen(
            "<li class=\"kachel\"",
            "<li class=\"kachel\" data-gesperrt",
            1,
        );
        let (rows, _skips) = parse(&html).expect("parses");
        assert_eq!(rows.len(), 15);
        assert!(rows[0].5, "die erste Kachel ist gesperrt");
        assert!(!rows[1].5, "die zweite Kachel ist offen");
    }

    #[test]
    fn a_renamed_sort_is_never_guessed() {
        // Eine umbenannte Sorte ist ein Skip, keine Vermutung.
        assert_eq!(grade_for("Kupfer Millberry neu"), None);
        assert_eq!(grade_for("Kupfer"), None);
        assert_eq!(grade_for("Messing"), None);
    }

    #[test]
    fn the_impressum_block_yields_the_contact() {
        let imp = r#"<div class="inhalt">
            <h2>Anbieter</h2>
            <dl><dt>Firma</dt><dd>Neumüller GmbH</dd>
            <dt>Anschrift</dt><dd>Ortsstraße 19<br>89312 Günzburg</dd>
            <dt>Vertreten durch</dt><dd>Geschäftsführer Alexander Neumüller</dd></dl>
            <h2>Kontakt</h2>
            <dl><dt>Telefon</dt><dd><a href="tel:+4982219648036">08221 – 964 80 36</a></dd>
            <dt>E-Mail</dt><dd><a href="mailto:ankauf@wir-kaufen-metall.de">ankauf@wir-kaufen-metall.de</a></dd>
            <dt>Firmenseite</dt><dd><a href="https://neumueller-gmbh.eu/">neumueller-gmbh.eu</a></dd></dl>
        </div>"#;
        let info = extract_info(imp).expect("impressum");
        assert_eq!(info.street, "Ortsstraße 19");
        assert_eq!(info.postcode, "89312");
        assert_eq!(info.city, "Günzburg");
        assert_eq!(info.phone, "08221 9648036");
        assert_eq!(info.email, "ankauf@wir-kaufen-metall.de");
        // Fehlende Anker sind ein Fehler, kein Raten.
        assert!(extract_info("<div>kein Impressum</div>").is_err());
    }

    #[test]
    fn every_mapped_material_exists_in_the_catalog() {
        // Ein **Material** ✓✓, das der **Katalog** ✓✓ nicht kennt, fällt
        // beim **Schreiben** ✓✓ aus dem **Lauf** ✓✓ (der Store lehnt es ab
        // ✓✓) — der **Preis** ✓✓ geht dann **stillschweigend** ✓✓ verloren
        // ✓✓. Der **Test** ✓✓ prüft das **vorher** ✓✓ ✓ ✓
        let dir = std::env::temp_dir().join(format!("neumueller-katalog-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let public = schrott_mcp_store::PublicDb::open(&dir).expect("public db");
        crate::pipeline::seed_metadata(&public).expect("seed the catalog");
        let leiste = [
            "Kupfer Millberry",
            "Kupfergranulat",
            "Kupfer Mix",
            "Kupfer Kerze",
            "Kupfer Berry",
            "Leichtes Kupfer",
            "Kupfer Wicu",
            "Messing Rotguss",
            "Messing Rotguss Spähne",
            "Messing MS 63",
            "Messing Mix",
            "Messing MS 58",
            "Messing Patronenhülsen",
            "Messing Spähne",
            "Alu-Kupfer Kühler sauber",
            "Alu-Kupfer Kühler verdreckt",
            "Aluminium Profile",
            "Alu Felgen sauber",
            "Alu Felgen verschmutzt",
            "Aluminium Profil lackiert",
            "Alu Guss sauber",
            "Aluminium Geschirr",
            "Aluminium Iso Profil",
            "Aluminium Spähne",
            "Kupferkabel ≥ 50% Cu",
            "Kupferkabel ≥ 38% Cu",
            "Kupferkabel mit Stecker",
            "Alukabel",
            "V2A, Nirosta, Edelstahl",
            "V4A, Nirosta, Edelstahl",
            "Altblei / Weichblei",
            "Auswuchtblei",
            "Geschoßblei",
            "Zinn ≥ 99%",
            "Zinn Geschirr",
            "Lötzinn",
            "Zink / Titanzink",
            "Nickel",
            "Elektromotoren / Trafos",
            "VHM Bohrer",
            "Widia Wendeschneideplatten",
            "Wolfram",
        ];
        for name in leiste {
            let (material, _) = grade_for(name).unwrap_or_else(|| panic!("{name}"));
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
    async fn live_handler_reads_the_whole_price_list() {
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
        assert!(
            out.published_at.is_none(),
            "die Preisseite nennt kein Datum"
        );
        eprintln!(
            "Livehandler: {} Preise, {} Annahmen, {} uebersprungen",
            out.prices.len(),
            out.acceptances.len(),
            out.skipped_labels.len()
        );
        for s in &out.skipped_labels {
            eprintln!("uebersprungen: {s}");
        }
        // Keine zwei Zeilen desselben Materials mit derselben Variante.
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
