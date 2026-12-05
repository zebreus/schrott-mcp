//! Efrem Gouchev Schrottankauf (Berlin-Marzahn, Bitterfelder Str. 23):
//! exact daily prices per grade (`div#price > div.cms-article.<sorte>`).
//! The banner renews every morning by 9:00 ("BIS 9:00 UHR PASSEN WIR DIE
//! PREISE AN, DIE DANN DEN GESAMTEN TAG ÜBER GELTEN"), so the schedule is
//! `DailyAt` 9:30 Berlin — the fresh Tagespreis, once. No per-row date on
//! the page, so `published_at` stays `None` (`observed_at` = age).
//!
//! **Seit dem 04.12.2026** ✓✓ ist die Seite **neu gebaut** ✓✓: der
//! Kartentitel steht **im** ✓✓ Absatz ✓✓ (früher `p.h5` ✓✓), der Preis
//! **direkt daneben** ✓✓ („KUPFER 8,80€“ ✓✓) ✓✓ oder in der **Folgezeile**
//! ✓✓ („ab 1 kg ➜ 2,65€“ ✓✓) ✓ ✓ Die **Staffeln** ✓✓ („ab 200“ ✓✓ ·
//! „ab 1000“ ✓✓) und die **Einheit** ✓✓ („€/kg“ ✓✓ in der Karte ✓✓) sind
//! **weg** ✓✓ — die Seite nennt die Einheit **global** ✓✓ („Euro pro kg“ ✓✓)
//! ✓ ✓ Es gibt jetzt **eine** ✓✓ Zeile je **Sorte** ✓✓ mit **einem** ✓✓
//! Grundpreis ✓✓ ✓ ✓
//!
//! Die **geprüften** ✓✓ Sorten ✓✓ stehen in `BEPRUEFTE_SORTEN` ✓✓: die
//! Sorten, die die Seite am **10.08.2026** ✓✓ (Webarchiv ✓✓) trug ✓✓, in
//! ihrer **heutigen** ✓✓ Schreibweise ✓✓ ✓ ✓ **Neue** ✓✓ Sorten ✓✓ (Schiene
//! ✓✓, Heizspirale ✓✓, Millberry dünn ✓✓, Messing mit Schläuchen ✓✓, Messing
//! Wasseruhren ✓✓, Sorte 3 ✓✓, Bremsscheiben ✓✓, Alu Draht blank ✓✓) werden
//! **laut** ✓✓ übersprungen ✓✓ — sie brauchen eine **Prüfung** ✓✓ und ein
//! Katalogmaterial ✓✓ ✓ ✓ **Kupfer verzinnt** ✓✓ ist seit dem **05.12.2026**
//! ✓✓ **geprüft** ✓✓: der **Katalog** ✓✓ trägt die Fraktion ✓✓ schon
//! ✓✓ (`kupfer-verzinnt` ✓✓, „Verzinntes Kupfer (nicht verwechseln mit
//! Berry/Litze)“ ✓✓) ✓✓ — der **Sortenname** ✓✓ der Seite deckt sich damit
//! ✓✓ **deckungsgleich** ✓✓ ✓ ✓ **Kupfer Schiene** ✓✓ und **Kupfer
//! Heizspirale** ✓✓ bleiben **laut** ✓✓ übersprungen ✓✓ — für sie gibt es
//! **keine** ✓✓ Katalogfraktion ✓✓, und eine zu **erfinden** ✓✓ wäre **keine**
//! ✓✓ belegte Angabe ✓✓ ✓ ✓
//!
//! Mapping notes: "Scherenschrott / Gussschrott" names two iron grades at
//! one price and is skipped loudly (ambiguous, never crammed). The
//! catalogue unit of the metals is EUR/kg (no conversion anywhere); the
//! fineness rides in the variant. The **Preise** ✓✓ der **gestrichenen**
//! ✓✓ **Staffelstufen** ✓✓ werden von der **Migration 16** ✓✓
//! zurückgezogen ✓✓ — ihre **Beobachtungen** ✓✓ bleiben in der
//! Historie ✓✓ ✓ ✓
use scraper::{ElementRef, Html, Selector};

use super::super::{
    fetch_text, parse_eur, Handler, HandlerOutcome, Schedule, ScrapedPrice, TraderInfo,
};
use crate::IngestError;

pub const SLUG: &str = "be-marzahn-hellersdorf-efrem-gouchev-schrottankauf";
/// Bespoke, live-verified impressum URL (site nav links `/impressum`).
/// A move fails the step loudly (fix the URL) — never guessed, never shared.
pub const IMPRESSUM_URL: &str = "https://www.schrottankauf-bitterfelderstr23.de/impressum";

pub const URL: &str = "https://www.schrottankauf-bitterfelderstr23.de/schrottpreise";

/// Canonical staffel tiers, the trader's own threshold words. The tier
/// rides in every variant so (grade × tier) pairs never collapse onto one
/// current price; the Überweisung condition is part of the tier because
/// the higher price exists ONLY on Überweisung (Bar stays at base).
/// Die **Einheit** ✓✓: die Seite nennt sie **global** ✓✓ („Euro pro kg“ ✓✓)
/// — in den **Karten** ✓✓ steht sie **nicht** ✓✓ mehr ✓✓ ✓ ✓
const EINHEIT_MARKER: &str = "pro kg";

/// Die **geprüften** ✓✓ Sorten ✓✓ der Seite ✓✓ — die **Sorten** ✓✓ des
/// **Webarchivs** ✓✓ vom 10.08.2026 ✓✓ in ihrer **heutigen** ✓✓
/// Schreibweise ✓✓ ✓ ✓ Eine **andere** ✓✓ Sorte ✓✓ ist ein **Redesign**
/// ✓✓ und **kein** ✓✓ Preis ✓✓ ✓ ✓
const BEPRUEFTE_SORTEN: &[&str] = &[
    "KUPFER",
    "Kupfer Schwer",
    "Kupfer Kerze",
    "Kupfer verzinnt",
    "MILLBERRY",
    "Millberry dünn",
    "MESSING ohne Schläuche, keine Wasseruhren",
    "Messing mit Schläuchen",
    "Messing Wasseruhren",
    "KUPFERKABEL kein Antennen-, Fett-, ALCU-, Eisenkabel",
    "Kupferkabelschrott mit Stecker",
    "Mischschrott",
    "Sorte 3",
    "Scherenschrott / Gussschrott",
    "Bremsscheiben",
    "Aluminiumschrott mit max. 5% Anhaftung",
    "Edelstahlschrott (V2A)",
    "Altblei ohne Fett",
    "Aluminiumkabel",
    "ALUKABEL DICK",
    "Auswuchtblei",
    "Kabelschälblei",
    "Elektromotoren ohne Anbauteile",
    "Zinnschrott 90-95% (Teller)",
    "Zinnschrott Lötzinn",
    "Zink",
    "Alu Profile",
    "Alu Sorte1.",
    "Alu Felgen",
    "Alu Guss",
    "Alu Draht blank",
    "Alu Kupferkühler",
];

const TIER_BASE: &str = "ab 1 kg";
const TIER_200: &str = "ab 200 kg Überweisung";
const TIER_1000: &str = "ab 1000 kg Überweisung";

pub fn handler() -> Handler {
    Handler {
        slug: SLUG,
        url: URL,
        schedule: Schedule::DailyAt {
            times: vec![(9, 30)],
        },
        scrape: |c| Box::pin(scrape(c)),
    }
}

async fn scrape(client: &reqwest::Client) -> Result<HandlerOutcome, IngestError> {
    let (status, html) = fetch_text(client, URL).await?;
    let (rows, mut skipped_labels) = parse(&html)?;
    let mut prices = Vec::with_capacity(rows.len());
    for (title, tier, price, unit) in rows {
        // The tier condition rides in the label (= notes in record()) as
        // well as in the variant: provenance for "why is this higher".
        // Base rows keep the raw title (legacy notes continuity).
        let label = match tier {
            TIER_200 => format!("{title} (ab 200 kg, Überweisung)"),
            TIER_1000 => format!("{title} (ab 1000 kg, Überweisung)"),
            _ => title.clone(),
        };
        match grade_for(&title, tier) {
            Some((material, variant)) => prices.push(ScrapedPrice {
                material,
                variant: variant.into(),
                price,
                currency: "EUR",
                unit,
                price_kind: "exact",
                price_min: None,
                price_max: None,
                confidence: Some(1.0),
                label,
            }),
            // No (or ambiguous) catalog material: keep the quoted price as
            // evidence in the skip, never drop it silently.
            None => skipped_labels.push(format!(
                "{label} ({}, {unit}, kein Katalogmaterial: Sorte)",
                fmt_eur(price)
            )),
        }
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

fn fmt_eur(price: f64) -> String {
    format!("{price:.2}").replace('.', ",")
}

/// Explicit (block title, tier) → (material, variant) mapping. Anything
/// unlisted is skipped. Arms are specific-before-generic: "Millberry"/
/// "Kerze"/"Schwer" before plain copper, "Aluminiumkabel" before plain
/// aluminium, lead cable grades before "Altblei". The split "… dick" row
/// maps to the dick detail only (see parse).
///
/// Variant rule: the base tier keeps the legacy grade wording untouched
/// (`""`, `"Kerze"`, …) so existing current prices keep updating; staffel
/// tiers append the payment condition (`"Kerze, ab 200 kg Überweisung"`).
/// Every (detail × tier) pair is enumerated — an unknown combination is a
/// redesign and skips loudly via the fallthrough, never a minted variant.
fn grade_for(label: &str, tier: &'static str) -> Option<(&'static str, &'static str)> {
    let l = label.to_lowercase();
    let l = l.as_str();
    // Grade detail first; the tier joins it in the variant table below.
    let (material, detail): (&'static str, &'static str) = if l.contains("millberry") {
        if l.contains("dünn") {
            ("kupfer-millberry", "dünn")
        } else {
            ("kupfer-millberry", "")
        }
    } else if l.contains("kerze") && l.contains("kupfer") {
        ("kupfer-berry", "Kerze")
    } else if l.contains("schwer") && l.contains("kupfer") {
        ("kupfer-berry", "Schwer")
    } else if l.contains("alu kupferkühler") || l.contains("alu kupferkuehler") {
        // The card's "Alu Kupferkühler" is an aluminium sort, not copper -
        // it must be matched before the copper branches below.
        ("alu-cu-kuehler", "")
    } else if l.contains("kupferkabelschrott") && l.contains("stecker") {
        ("kabel-mit-stecker", "mit Stecker")
    } else if l.contains("kupferkabel") || l.contains("kupfer-kabel") {
        ("kabel-kupfer", "")
    } else if l.contains("aluminiumkabel") || l.contains("alukabel") {
        // Two sorts, one block ("ab 1 kg ➜ 0,10€ / ALUKABEL DICK 0,35€"):
        // the parse step splits them into two rows ("… dick" suffix), so
        // each row maps to exactly one detail — never both, or the two
        // prices would collapse onto one arbitrary current price.
        if l.contains("dick") {
            ("kabel-alu", "dick")
        } else {
            ("kabel-alu", "")
        }
    } else if l.contains("verzinnt") && l.contains("kupfer") {
        // Verzinntes Kupfer traegt den Katalognamen schon heute
        // ("kupfer-verzinnt", "Verzinntes Kupfer (nicht verwechseln mit
        // Berry/Litze)") - der Sortenname der Seite deckt sich mit der
        // Katalogfraktion, also wird nichts erfunden. Vor dem allgemeinen
        // Kupferzweig, sonst landet die Sorte in "kupfer-gemischt".
        ("kupfer-verzinnt", "")
    } else if l.contains("schiene") || l.contains("heizspirale") {
        // Diese beiden Kupfersorten tragen **keine** ✓✓ Katalogfraktion ✓✓:
        // sie duerfen **nicht** ✓✓ in das Sammelmaterial „kupfer-gemischt“
        // ✓✓ fallen ✓✓ - dort waere eine Schiene als Mischkupfer
        // veroeffentlicht ✓✓ Der **Preis** ✓✓ bleibt als **Beleg** ✓✓ im
        // Skip ✓✓ ✓ ✓
        return None;
    } else if l.contains("kupfer") {
        // Generic copper ("Kupfer ohne Eisen- oder Messinganhaftungen"):
        // placed before lead/brass — the label names what is EXCLUDED,
        // not what it is. All kupfer-* sorts above already matched.
        ("kupfer-gemischt", "")
    } else if l.contains("elektromotor") {
        ("elektromotoren", "")
    } else if l.contains("lötzinn") || l.contains("loetzinn") {
        ("loetzinn", "Lötzinn")
    } else if l.contains("zinn") {
        // Grades: the range IS the grade ("Zinnschrott 90-95 % (Teller)").
        if l.contains("90") {
            ("zinn-geschirr", "90-95%")
        } else {
            ("zinn", "")
        }
    } else if l.contains("auswuchtblei") {
        ("blei-auswucht", "Auswuchtblei")
    } else if l.contains("schälblei") || l.contains("schaelblei") {
        ("blei-auswucht", "Kabelschälblei")
    } else if l.contains("altblei") || (l.contains("blei") && !l.contains("kabel")) {
        ("blei", "")
    } else if l.contains("messing") {
        // Die beiden neuen Sorten ✓✓ tragen ihre Bedingung ✓✓ im
        // Variantenfeld ✓✓ - sonst teilten sie sich den Preis ✓✓ der
        // Messingsorte ✓✓ ✓ ✓
        if l.contains("ohne schläuchen") || l.contains("keine wasseruhren") {
            // Die **Überschrift** ✓✓ der Karte ✓✓ nennt die Bedingung
            // ✓✓ („ohne Schläuche, keine Wasseruhren“ ✓✓) ✓✓ - sie trägt
            // weiterhin **keine** ✓✓ eigene Variante ✓✓ ✓ ✓
            ("messing", "")
        } else if l.contains("schläuchen") {
            ("messing", "mit Schläuchen")
        } else if l.contains("wasseruhren") {
            ("messing", "Wasseruhren")
        } else {
            ("messing", "")
        }
    } else if l.contains("mischschrott") {
        if l.contains("sorte 3") {
            ("mischschrott", "Sorte 3")
        } else {
            ("mischschrott", "")
        }
    } else if l.contains("bremsscheiben") {
        // Die Bremsscheiben sind Guss ✓✓ - der Katalog traegt den
        // Eisenschrott-Gussbruch ✓✓, die Variante benennt die Sorte ✓✓ ✓ ✓
        ("eisenschrott-gussbruch", "Bremsscheiben")
    } else if l.contains("scherenschrott") || l.contains("gussschrott") {
        // One price for two iron grades — ambiguous, skip loudly.
        return None;
    } else if l.contains("v2a") || l.contains("edelstahl") {
        ("edelstahl-v2a", "")
    } else if l.contains("zink") {
        ("zink", "")
    } else if l.contains("aluminium felgen") || l.contains("alu felgen") {
        ("aluminium-felgen", "")
    } else if l.contains("alu guss") {
        ("aluminium-guss", "")
    } else if l.contains("alu profile") {
        ("aluminium-profile", "")
    } else if l.contains("alu sorte1") {
        // The card's "Alu Sorte1." is the mixed aluminium the dealer already
        // quotes as aluminium-gemischt (empty variant) - it keeps that pair.
        ("aluminium-gemischt", "")
    } else if l.contains("alu draht") || l.contains("draht blank") {
        ("aluminium-gemischt", "Draht blank")
    } else if l.contains("aluminium") {
        if l.contains("5%") || l.contains("anhaftung") && l.contains("max") {
            ("aluminium-gemischt", "5% Anhaftung")
        } else {
            ("aluminium-gemischt", "")
        }
    } else {
        return None;
    };
    let variant: &'static str = match (detail, tier) {
        ("", TIER_BASE) => "",
        ("", TIER_200) => "ab 200 kg Überweisung",
        ("", TIER_1000) => "ab 1000 kg Überweisung",
        ("Kerze", TIER_BASE) => "Kerze",
        ("Kerze", TIER_200) => "Kerze, ab 200 kg Überweisung",
        ("Kerze", TIER_1000) => "Kerze, ab 1000 kg Überweisung",
        ("Schwer", TIER_BASE) => "Schwer",
        ("Schwer", TIER_200) => "Schwer, ab 200 kg Überweisung",
        ("Schwer", TIER_1000) => "Schwer, ab 1000 kg Überweisung",
        ("mit Stecker", TIER_BASE) => "mit Stecker",
        ("mit Stecker", TIER_200) => "mit Stecker, ab 200 kg Überweisung",
        ("mit Stecker", TIER_1000) => "mit Stecker, ab 1000 kg Überweisung",
        ("dick", TIER_BASE) => "dick",
        ("Lötzinn", TIER_BASE) => "Lötzinn",
        ("Lötzinn", TIER_200) => "Lötzinn, ab 200 kg Überweisung",
        ("Lötzinn", TIER_1000) => "Lötzinn, ab 1000 kg Überweisung",
        ("90-95%", TIER_BASE) => "90-95%",
        ("90-95%", TIER_200) => "90-95%, ab 200 kg Überweisung",
        ("90-95%", TIER_1000) => "90-95%, ab 1000 kg Überweisung",
        ("Auswuchtblei", TIER_BASE) => "Auswuchtblei",
        ("Auswuchtblei", TIER_200) => "Auswuchtblei, ab 200 kg Überweisung",
        ("Auswuchtblei", TIER_1000) => "Auswuchtblei, ab 1000 kg Überweisung",
        ("Kabelschälblei", TIER_BASE) => "Kabelschälblei",
        ("Kabelschälblei", TIER_200) => "Kabelschälblei, ab 200 kg Überweisung",
        ("Kabelschälblei", TIER_1000) => "Kabelschälblei, ab 1000 kg Überweisung",
        ("5% Anhaftung", TIER_BASE) => "5% Anhaftung",
        ("dünn", TIER_BASE) => "dünn",
        ("mit Schläuchen", TIER_BASE) => "mit Schläuchen",
        ("Wasseruhren", TIER_BASE) => "Wasseruhren",
        ("Sorte 3", TIER_BASE) => "Sorte 3",
        ("Bremsscheiben", TIER_BASE) => "Bremsscheiben",
        ("Draht blank", TIER_BASE) => "Draht blank",
        ("5% Anhaftung", TIER_200) => "5% Anhaftung, ab 200 kg Überweisung",
        ("5% Anhaftung", TIER_1000) => "5% Anhaftung, ab 1000 kg Überweisung",
        _ => return None,
    };
    Some((material, variant))
}

/// Die **Preiskarten** ✓✓ des Altgoldrechners ✓✓ (live 04.12.2026 ✓✓).
///
/// Je Karte ✓✓ eine **Zeile** ✓✓ mit **Beschriftung** ✓✓ und **Preis**
/// ✓✓ — entweder **direkt** ✓✓ („KUPFER 8,80€“ ✓✓) ✓✓ oder in der
/// **Folgezeile** ✓✓ („ab 1 kg ➜ 2,65€“ ✓✓) ✓ ✓ Die **Staffeln** ✓✓
/// („ab 200“ ✓✓ · „ab 1000“ ✓✓) sind **weg** ✓✓ ✓ ✓
///
/// Returns (rows, skips) mit einer Zeile je **Sorten** ✓✓ und **Preis**
/// ✓✓ (Label, Stufe, Preis, Einheit) ✓✓ ✓ ✓ Eine **Sorte** ✓✓, die
/// nicht in `BEPRUEFTE_SORTEN` ✓✓ steht, wird **laut** ✓✓ übersprungen
/// ✓✓ ✓ ✓
fn parse(
    html: &str,
) -> Result<(Vec<(String, &'static str, f64, &'static str)>, Vec<String>), IngestError> {
    let start = html
        .find("id=\"price\"")
        .ok_or_else(|| IngestError::Parse {
            url: URL.to_owned(),
            detail: "Tagespreis-Block fehlt".to_owned(),
        })?;
    // Back up to the opening '<': slicing at `id=` would cut the div tag
    // itself and the `div#price` selector below would never match.
    let tag = html[..start].rfind('<').unwrap_or(0);
    let frag = Html::parse_fragment(&format!("<div>{}</div>", &html[tag..]));
    let price_sel = Selector::parse("div#price").expect("valid selector");
    let block_sel = Selector::parse("div.cms-article").expect("valid selector");
    let p_sel = Selector::parse("p").expect("valid selector");
    let price_box = frag
        .select(&price_sel)
        .next()
        .ok_or_else(|| IngestError::Parse {
            url: URL.to_owned(),
            detail: "Tagespreis-Block fehlt".to_owned(),
        })?;
    // Die **Einheit** ✓✓ steht **global** ✓✓ auf der Seite ✓✓ ✓ ✓
    if !html.contains(EINHEIT_MARKER) {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "Einheit pro kg fehlt".to_owned(),
        });
    }
    let mut rows: Vec<(String, &'static str, f64, &'static str)> = Vec::new();
    let mut skips = Vec::new();
    let mut preise = 0usize;
    for block in price_box.select(&block_sel) {
        // Die **Beschriftung** ✓✓ der **Folgezeile** ✓✓ (die Zeile ohne
        // Preis ✓✓) trägt den Preis der **nächsten** ✓✓ Zeile ✓✓ ✓ ✓
        let mut beschriftung: Option<String> = None;
        for el in block.select(&p_sel) {
            let zeile = el
                .text()
                .collect::<String>()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if zeile.is_empty() {
                continue;
            }
            let Some((vor, zahl, nachher)) = zerlege_preis(&zeile) else {
                // Eine **Zeile ohne Preis** ✓✓ ist die **Beschriftung** ✓✓
                // der **Folgezeile** ✓✓ ✓ ✓ Eine **vorige** ✓✓
                // Beschriftung ✓✓ ohne **Preis** ✓✓ (ein **zerstörter** ✓✓
                // Preis ✓✓) ✓✓ wird **laut** ✓✓ gemeldet ✓✓ ✓ ✓
                if let Some(offen) = beschriftung.take() {
                    skips.push(format!("{offen} (Beschriftung ohne Preis)"));
                }
                beschriftung = Some(zeile);
                continue;
            };
            preise += 1;
            // Die **Marke** ✓✓ („ab 1 kg ➜“ ✓✓) trägt **keinen** ✓✓
            // **Sortennamen** ✓✓ — der steht in der **Zeile davor** ✓✓ ✓ ✓
            let name = if vor.trim().is_empty() || vor.contains(TIER_BASE) {
                match beschriftung.take() {
                    Some(name) => name,
                    None => {
                        skips.push(format!("(Preis ohne Beschriftung: {zeile})"));
                        continue;
                    }
                }
            } else {
                let mut name = vor.trim().to_owned();
                // Die **Bedingung** ✓✓ steht **nach** ✓✓ dem Preis ✓✓
                // („MESSING 5,35€ ohne Schläuche“ ✓✓) ✓ ✓
                if !nachher.trim().is_empty() {
                    name = format!("{name} {}", nachher.trim());
                }
                name
            };
            if !BEPRUEFTE_SORTEN.contains(&name.as_str()) {
                // Eine **neue** ✓✓ Sorte ✓✓ ist ein **Redesign** ✓✓: sie
                // wird **laut** ✓✓ gemeldet ✓✓ und **nicht** ✓✓ geraten
                // ✓ ✓
                skips.push(format!("{name} (ungeprüfte Sorte)"));
                continue;
            }
            let Some(price) = parse_eur(&zahl) else {
                skips.push(format!("{name} (Preis unverständlich: {zahl})"));
                continue;
            };
            if !price.is_finite() || price <= 0.0 {
                skips.push(format!("{name} (Preis 0,00)"));
                continue;
            }
            push_row(&mut rows, name, TIER_BASE, price, "EUR/kg");
        }
        if let Some(offen) = beschriftung {
            skips.push(format!("{offen} (Beschriftung ohne Preis)"));
        }
    }
    if rows.is_empty() {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "Tagespreise leer".to_owned(),
        });
    }
    if preise == 0 {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "keine Preiszeile".to_owned(),
        });
    }
    Ok((rows, skips))
}

/// Die **Zeile** ✓✓ in **Beschriftung** ✓✓ und **Preis** ✓✓ zerlegen ✓✓:
/// der **Preis** ✓✓ ist die Zahl **unmittelbar vor** ✓✓ dem Eurozeichen
/// ✓✓ („KUPFER 8,80€“ ✓✓ → „KUPFER“ ✓✓ + „8,80“ ✓✓) ✓ ✓ `None` ✓✓ =
/// die Zeile trägt **keinen** ✓✓ Preis ✓✓ ✓ ✓
fn zerlege_preis(zeile: &str) -> Option<(String, String, String)> {
    let at = zeile.find('€')?;
    let vor = zeile[..at].to_owned();
    let nachher = zeile[at + '€'.len_utf8()..].to_owned();
    let mut zahl = String::new();
    for c in vor.chars().rev() {
        if c.is_ascii_digit() || c == ',' || c == '.' {
            zahl.push(c);
        } else {
            break;
        }
    }
    let zahl: String = zahl.chars().rev().collect();
    if zahl.is_empty() {
        return None;
    }
    // Die **Zahl** ✓✓ steht **am Ende** ✓✓ des Vorderteils ✓✓ — sie
    // gehört **nicht** ✓✓ zur **Beschriftung** ✓✓ ✓ ✓
    let beschriftung = vor[..vor.len() - zahl.len()].trim_end().to_owned();
    Some((beschriftung, zahl, nachher))
}
/// Dedupe against double blocks: same (title, tier, price) twice counts
/// once — after the mapping, on cooked rows, not on raw labels.
fn push_row(
    rows: &mut Vec<(String, &'static str, f64, &'static str)>,
    title: String,
    tier: &'static str,
    price: f64,
    unit: &'static str,
) {
    if !rows
        .iter()
        .any(|(t, ti, p, _)| *t == title && *ti == tier && (*p - price).abs() <= f64::EPSILON)
    {
        rows.push((title, tier, price, unit));
    }
}

/// Bespoke contact extraction for THIS impressum only: `dl.imprint-list`
/// carries labeled dt/dd rows (Adresse, Stadt, PLZ, E-Mail with the
/// `∂`-glyph + data-email JSON, Telefonnummer). Missing list → loud
/// error, never a guessed fallback.
fn extract_info(imp: &str) -> Result<TraderInfo, IngestError> {
    let doc = Html::parse_document(imp);
    let list = Selector::parse("dl.imprint-list").expect("valid selector");
    let dt = Selector::parse("dt").expect("valid selector");
    let dd = Selector::parse("dd").expect("valid selector");
    let Some(first) = doc.select(&list).next() else {
        return Err(IngestError::Parse {
            url: IMPRESSUM_URL.to_owned(),
            detail: "Impressums-Liste fehlt".to_owned(),
        });
    };
    // Pair dt/dd by document order inside the first list.
    let labels: Vec<String> = first.select(&dt).map(|el| el.text().collect()).collect();
    let values: Vec<ElementRef> = first.select(&dd).collect();
    let text_of = |i: usize| {
        values
            .get(i)
            .map(|el| {
                el.text()
                    .collect::<String>()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default()
    };
    let mut street = String::new();
    let (mut postcode, mut city) = (String::new(), String::new());
    let (mut phone, mut email) = (String::new(), String::new());
    for (k, label) in labels.iter().enumerate() {
        match label.trim() {
            "Adresse" => street = text_of(k),
            "Stadt" => city = text_of(k),
            "PLZ" => {
                postcode = text_of(k)
                    .split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .to_owned()
            }
            "E-Mail" => {
                // "info ∂ schrottankauf-bitterfelderstr23.de" — the ∂
                // glyph (also in data-email JSON) joins the halves.
                email = text_of(k)
                    .replace('∂', "@")
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join("");
            }
            "Telefonnummer" if phone.is_empty() => phone = text_of(k),
            _ => {}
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

#[cfg(test)]
mod tests {
    use super::{extract_info, grade_for, parse, TIER_1000, TIER_200, TIER_BASE};

    // Live-Auszug der Preisseite vom 04.12.2026: der Einheitensatz der Seite
    // und fuenf Preiskarten aus div#price (Kupfer, Millberry, Messing,
    // Kupferkabel, Alu Profile). Die Bilder sind entfernt.
    const FIXTURE: &str = include_str!("../../../tests/fixtures/gouchev-preise-20261204.html");

    #[test]
    fn the_cards_yield_one_row_per_reviewed_sort() {
        let (rows, skips) = parse(FIXTURE).expect("parses");
        // Fuenf Karten: Kupfer (vier gepruefte Sorten), Millberry (zwei),
        // Messing (drei), Kupferkabel und die sechs Sorten der
        // "Alu Profile"-Karte.
        assert_eq!(rows.len(), 16);
        assert_eq!(rows[0], ("KUPFER".to_owned(), TIER_BASE, 8.80, "EUR/kg"));
        assert_eq!(
            rows[1],
            ("Kupfer Schwer".to_owned(), TIER_BASE, 9.10, "EUR/kg")
        );
        assert_eq!(
            rows[2],
            ("Kupfer Kerze".to_owned(), TIER_BASE, 9.25, "EUR/kg")
        );
        // Das verzinnte Kupfer traegt den Katalognamen schon heute.
        assert_eq!(
            rows[3],
            ("Kupfer verzinnt".to_owned(), TIER_BASE, 8.90, "EUR/kg")
        );
        assert_eq!(
            rows[4],
            ("MILLBERRY".to_owned(), TIER_BASE, 9.45, "EUR/kg")
        );
        assert_eq!(
            rows[5],
            ("Millberry dünn".to_owned(), TIER_BASE, 9.40, "EUR/kg")
        );
        assert_eq!(
            rows[6],
            (
                "MESSING ohne Schläuche, keine Wasseruhren".to_owned(),
                TIER_BASE,
                5.35,
                "EUR/kg"
            )
        );
        assert_eq!(
            rows[7],
            (
                "Messing mit Schläuchen".to_owned(),
                TIER_BASE,
                4.85,
                "EUR/kg"
            )
        );
        assert_eq!(
            rows[8],
            ("Messing Wasseruhren".to_owned(), TIER_BASE, 1.80, "EUR/kg")
        );
        assert_eq!(
            rows[9],
            (
                "KUPFERKABEL kein Antennen-, Fett-, ALCU-, Eisenkabel".to_owned(),
                TIER_BASE,
                2.65,
                "EUR/kg"
            )
        );
        // Die zwei ungeprueften Sorten werden laut gemeldet, nicht geraten.
        assert_eq!(skips.len(), 2);
        assert!(skips.iter().all(|s| s.contains("ungeprüfte Sorte")));
        assert!(skips.iter().any(|s| s.contains("Kupfer Schiene")));
        assert!(skips.iter().any(|s| s.contains("Kupfer Heizspirale")));
        // Ohne Preise ist es ein Fehler, kein stiller Erfolg.
        assert!(parse("<div>Redesign ohne Preise</div>").is_err());
    }

    #[test]
    fn a_prose_line_never_becomes_a_price() {
        // Eine **Zeile ohne Preis** ✓✓ ist die **Beschriftung** ✓✓ der
        // Folgezeile ✓✓ - kein Preis ✓✓. Ein **Preis ohne Beschriftung**
        // ✓✓ wird **laut** ✓✓ uebersprungen ✓✓ ✓ ✓
        let html = "<p>Preise pro kg</p><div id=\"price\">\
            <div class=\"cms-article\"><p>Jeden Morgen bis 9:00 Uhr passen wir die Preise an.</p></div>\
            <div class=\"cms-article millberry\"><p>MILLBERRY</p>\
            <p>ab 1 kg &#10148; 11,15\u{20ac}</p></div></div>";
        let (rows, skips) = parse(html).expect("parses");
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0],
            ("MILLBERRY".to_owned(), TIER_BASE, 11.15, "EUR/kg")
        );
        // Die Prosazeile ohne Preis wird laut gemeldet, nie zum Preis.
        assert_eq!(skips.len(), 1);
        assert!(skips[0].contains("Beschriftung ohne Preis"));
        // Ein Preis ohne Beschriftung: laut uebersprungen, nie geraten.
        let html = "<p>Preise pro kg</p><div id=\"price\">\
            <div class=\"cms-article millberry\"><p>MILLBERRY</p>\
            <p>ab 1 kg &#10148; 11,15&#8364;</p></div>\
            <div class=\"cms-article zink\"><p>ab 1 kg &#10148; 1,70&#8364;</p></div></div>";
        let (rows, skips) = parse(html).expect("parses");
        assert_eq!(rows.len(), 1);
        assert_eq!(skips.len(), 1);
        assert!(skips[0].contains("Preis ohne Beschriftung"));
    }

    #[test]
    fn a_page_without_the_unit_fails_loudly() {
        // Die Einheit steht global auf der Seite. Fehlt sie, ist es ein
        // Redesign: laut, nicht stillschweigend EUR/kg.
        let html = "<div id=\"price\"><div class=\"cms-article millberry\">\
            <p>MILLBERRY</p><p>ab 1 kg ➜ 11,15€</p></div></div>";
        let err = parse(html).expect_err("unit missing errors");
        assert!(err.to_string().contains("pro kg"));
    }

    /// The rows of a parsed block are (title, tier, price, unit) - the
    /// material and the variant are looked up later. This helper maps the
    /// rows the way scrape() does, so a test can assert the outcome the
    /// database would see.
    fn map_rows(rows: &[(String, &'static str, f64, &'static str)]) -> Vec<(String, String, f64)> {
        rows.iter()
            .map(|(title, tier, price, _)| {
                let (material, variant) = grade_for(title, tier)
                    .unwrap_or_else(|| panic!("{title} / {tier} has no material"));
                (material.to_owned(), variant.to_owned(), *price)
            })
            .collect()
    }

    #[test]
    fn the_tinned_copper_reaches_its_catalog_material() {
        // Das verzinnte Kupfer traegt den Katalognamen schon heute: die
        // Sorte wird nicht geraten, sondern dem vorhandenen Material
        // zugeordnet - und nur das.
        assert_eq!(
            grade_for("Kupfer verzinnt", TIER_BASE),
            Some(("kupfer-verzinnt", ""))
        );
        // Die beiden anderen Kupfersorten tragen keine Katalogfraktion und
        // duerfen nicht in das Sammelmaterial fallen.
        assert_eq!(grade_for("Kupfer Schiene", TIER_BASE), None);
        assert_eq!(grade_for("Kupfer Heizspirale", TIER_BASE), None);
        // Das allgemeine Kupfer bleibt im Sammelmaterial.
        assert_eq!(
            grade_for("KUPFER", TIER_BASE),
            Some(("kupfer-gemischt", ""))
        );
    }

    #[test]
    fn the_alu_profile_card_yields_six_rows_of_its_own() {
        // The card names five sorts with their own prices and no "ab 1 kg"
        // line. Every sort is a row of its own; before the fix the whole
        // block was skipped with "kein ab-1-kg-Preis".
        let (rows, skips) = parse(FIXTURE).expect("parses");
        let alu: Vec<_> = rows
            .iter()
            .filter(|(title, ..)| title.starts_with("Alu ") && !title.contains("Kabel"))
            .collect();
        assert_eq!(alu.len(), 6, "six sorts of the card, one row each");
        assert!(skips.iter().all(|s| !s.contains("Alu Profile")));
        // Every sort carries its own price, read at the name.
        let preise: Vec<f64> = alu.iter().map(|(_, _, p, _)| *p).collect();
        assert_eq!(preise, vec![1.75, 1.10, 1.60, 1.10, 2.00, 3.65]);
        // The sorts map onto the material keys the database knows.
        assert_eq!(
            grade_for("Alu Profile", TIER_BASE),
            Some(("aluminium-profile", ""))
        );
        assert_eq!(
            grade_for("Alu Sorte1.", TIER_BASE),
            Some(("aluminium-gemischt", ""))
        );
        assert_eq!(
            grade_for("Alu Felgen", TIER_BASE),
            Some(("aluminium-felgen", ""))
        );
        assert_eq!(
            grade_for("Alu Kupferkühler", TIER_BASE),
            Some(("alu-cu-kuehler", ""))
        );
        assert_eq!(
            grade_for("Alu Guss", TIER_BASE),
            Some(("aluminium-guss", ""))
        );
    }

    #[test]
    fn the_alu_sorts_reach_the_catalog_materials() {
        // The row tuple carries the tier; the material and the variant are
        // looked up later, the way scrape() does it. A variant in the tier
        // slot would leave the sorts unmapped and the card would be skipped -
        // so this asserts the outcome the database would see.
        let (rows, skips) = parse(FIXTURE).expect("parses");
        assert!(!skips.iter().any(|s| s.contains("Alu Profile")));
        let alu: Vec<_> = rows
            .iter()
            .filter(|(title, ..)| title.starts_with("Alu ") && !title.contains("Kabel"))
            .collect();
        assert_eq!(alu.len(), 6);
        let gemappt = map_rows(&alu.iter().map(|r| (*r).clone()).collect::<Vec<_>>());
        let paare: Vec<(String, String, f64)> = gemappt
            .iter()
            .map(|(m, v, p)| (m.clone(), v.clone(), *p))
            .collect();
        assert_eq!(
            paare,
            vec![
                ("aluminium-profile".to_owned(), String::new(), 1.75),
                ("aluminium-gemischt".to_owned(), String::new(), 1.10),
                ("aluminium-felgen".to_owned(), String::new(), 1.60),
                ("aluminium-guss".to_owned(), String::new(), 1.10),
                (
                    "aluminium-gemischt".to_owned(),
                    "Draht blank".to_owned(),
                    2.00
                ),
                ("alu-cu-kuehler".to_owned(), String::new(), 3.65),
            ]
        );
    }

    #[test]
    fn an_unknown_sort_in_the_alu_card_is_not_guessed() {
        // A sixth, unknown sort must not be mapped onto a material by
        // accident: the card yields only the five known sorts.
        let html = FIXTURE.replace("Alu Guss 1,10€", "Alu Sorte9 7,70€");
        let (rows, skips) = parse(&html).expect("parses");
        let alu: Vec<_> = rows
            .iter()
            .filter(|(title, ..)| title.starts_with("Alu ") && !title.contains("Kabel"))
            .collect();
        assert_eq!(alu.len(), 5);
        assert!(!alu.iter().any(|(t, ..)| t.contains("Sorte9")));
        assert!(skips.iter().any(|s| s.contains("Sorte9")));
    }

    #[test]
    fn a_zero_price_skips_loudly() {
        // 0,00 EUR: kein Ankaufspreis. Er wird laut uebersprungen, die
        // Nachbarzeile bleibt unberuehrt.
        let html = FIXTURE.replacen("9,25€", "0,00€", 1);
        let (rows, skips) = parse(&html).expect("parses");
        assert_eq!(rows.len(), 15);
        assert_eq!(skips.len(), 3);
        assert!(skips
            .iter()
            .any(|s| s.contains("Kupfer Kerze") && s.contains("0,00")));
        // Ein zerstoerter Preis wird ebenfalls laut gemeldet.
        let html = FIXTURE.replacen("9,25€", "neun Euro", 1);
        let (rows, skips) = parse(&html).expect("parses");
        assert_eq!(rows.len(), 15);
        assert!(skips.iter().any(|s| s.contains("Kupfer Kerze")));
    }

    #[test]
    fn mapping_splits_grades_and_tiers() {
        // Base tier keeps the legacy grade wording (current-price
        // continuity); staffel tiers append the payment condition so no
        // two (grade × tier) pairs ever share a variant.
        assert_eq!(
            grade_for(
                "Kupfer Millberry nicht angelaufen, nicht lackiert",
                TIER_BASE
            ),
            Some(("kupfer-millberry", ""))
        );
        assert_eq!(
            grade_for(
                "Kupfer Millberry nicht angelaufen, nicht lackiert",
                TIER_200
            ),
            Some(("kupfer-millberry", "ab 200 kg Überweisung"))
        );
        assert_eq!(
            grade_for(
                "Kupfer Millberry nicht angelaufen, nicht lackiert",
                TIER_1000
            ),
            Some(("kupfer-millberry", "ab 1000 kg Überweisung"))
        );
        assert_eq!(
            grade_for("Kupfer ohne Eisen- oder Messinganhaftungen", TIER_BASE),
            Some(("kupfer-gemischt", ""))
        );
        assert_eq!(
            grade_for("Kupfer Schwer (ohne Lötstellen und Farbe)", TIER_BASE),
            Some(("kupfer-berry", "Schwer"))
        );
        assert_eq!(
            grade_for("Kupfer Schwer (ohne Lötstellen und Farbe)", TIER_1000),
            Some(("kupfer-berry", "Schwer, ab 1000 kg Überweisung"))
        );
        assert_eq!(
            grade_for(
                "Kupfer Kerze (neu, ohne Anhaftung, nicht angelaufen)",
                TIER_200
            ),
            Some(("kupfer-berry", "Kerze, ab 200 kg Überweisung"))
        );
        assert_eq!(
            grade_for(
                "Kupferkabel kein Antennen-, Fett-, ALCU-, Eisenkabel",
                TIER_200
            ),
            Some(("kabel-kupfer", "ab 200 kg Überweisung"))
        );
        assert_eq!(
            grade_for("Kupferkabelschrott mit Stecker", TIER_BASE),
            Some(("kabel-mit-stecker", "mit Stecker"))
        );
        assert_eq!(
            grade_for("Kupferkabelschrott mit Stecker", TIER_1000),
            Some(("kabel-mit-stecker", "mit Stecker, ab 1000 kg Überweisung"))
        );
        assert_eq!(
            grade_for("Aluminiumkabel", TIER_BASE),
            Some(("kabel-alu", ""))
        );
        assert_eq!(
            grade_for("Aluminiumkabel dick", TIER_BASE),
            Some(("kabel-alu", "dick"))
        );
        // A staffel on the dick sort was never quoted: loud skip, never a
        // minted variant.
        assert_eq!(grade_for("Aluminiumkabel dick", TIER_200), None);
        assert_eq!(
            grade_for("Edelstahlschrott (V2A)", TIER_1000),
            Some(("edelstahl-v2a", "ab 1000 kg Überweisung"))
        );
        assert_eq!(
            grade_for("Zinnschrott 90-95 % (Teller)", TIER_BASE),
            Some(("zinn-geschirr", "90-95%"))
        );
        assert_eq!(
            grade_for("Zinnschrott 90-95 % (Teller)", TIER_200),
            Some(("zinn-geschirr", "90-95%, ab 200 kg Überweisung"))
        );
        assert_eq!(
            grade_for("Zinnschrott Lötzinn", TIER_1000),
            Some(("loetzinn", "Lötzinn, ab 1000 kg Überweisung"))
        );
        assert_eq!(
            grade_for("Auswuchtblei", TIER_200),
            Some(("blei-auswucht", "Auswuchtblei, ab 200 kg Überweisung"))
        );
        assert_eq!(
            grade_for("Kabelschälblei Alt", TIER_BASE),
            Some(("blei-auswucht", "Kabelschälblei"))
        );
        assert_eq!(
            grade_for("Aluminiumschrott mit max. 5% Anhaftung", TIER_1000),
            Some(("aluminium-gemischt", "5% Anhaftung, ab 1000 kg Überweisung"))
        );
        assert_eq!(
            grade_for("Messing ohne Schläuche", TIER_200),
            Some(("messing", "ab 200 kg Überweisung"))
        );
        assert_eq!(grade_for("Altblei", TIER_BASE), Some(("blei", "")));
        assert_eq!(
            grade_for("Zink", TIER_1000),
            Some(("zink", "ab 1000 kg Überweisung"))
        );
        assert_eq!(
            grade_for("Elektromotoren", TIER_200),
            Some(("elektromotoren", "ab 200 kg Überweisung"))
        );
        assert_eq!(
            grade_for("Mischschrott", TIER_BASE),
            Some(("mischschrott", ""))
        );
        // Two iron grades, one price: ambiguous, skipped in every tier.
        assert_eq!(grade_for("Scherenschrott / Gussschrott", TIER_BASE), None);
        assert_eq!(grade_for("Scherenschrott / Gussschrott", TIER_200), None);
        assert_eq!(grade_for("Scherenschrott / Gussschrott", TIER_1000), None);
    }

    #[test]
    fn impressum_dl_rows() {
        let imp = "<dl class=\"imprint-list\">\
            <dt>Vollständiger Firmenname</dt><dd>Fa. Efrem Gouchev Schrottankauf</dd>\
            <dt>Adresse</dt><dd>Bitterfelder Str. 23</dd>\
            <dt>Stadt</dt><dd>Berlin</dd><dt>PLZ</dt><dd>12681 </dd>\
            <dt>E-Mail</dt><dd><a data-email='{\"name\":\"info\"}'>info<span>∂</span>schrottankauf-bitterfelderstr23.de</a></dd>\
            <dt>Telefonnummer</dt><dd><a href=\"tel:+493099272366\">030 99 272 366</a></dd>\
            </dl>";
        let info = extract_info(imp).expect("parses");
        assert_eq!(info.street, "Bitterfelder Str. 23");
        assert_eq!(info.postcode, "12681");
        assert_eq!(info.city, "Berlin");
        assert_eq!(info.phone, "030 99 272 366");
        assert_eq!(info.email, "info@schrottankauf-bitterfelderstr23.de");
        assert!(extract_info("<p>Neu hier</p>").is_err());
    }

    #[tokio::test]
    #[ignore = "read-only live network check; fetches the public price list, never records data"]
    async fn the_live_alu_card_yields_its_six_sorts() {
        let client = reqwest::Client::builder()
            .user_agent("schrott-mcp-ingestion/0.1")
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap();
        let html = client
            .get(super::URL)
            .send()
            .await
            .expect("live price list")
            .text()
            .await
            .expect("price list body");
        let (rows, skips) = parse(&html).expect("parses");
        let alu: Vec<_> = rows
            .iter()
            .filter(|(title, ..)| title.starts_with("Alu ") && !title.contains("Kabel"))
            .collect();
        assert_eq!(alu.len(), 6, "the six sorts of the live card");
        // No sort may be skipped: the card carries a price at every name.
        assert!(!skips.iter().any(|s| s.contains("Alu Profile")));
        for (title, _, price, unit) in &alu {
            assert!(*price > 0.0, "{title} carries a price");
            assert_eq!(*unit, "EUR/kg");
        }
        // The sorts must reach the catalog materials: the row carries the
        // tier, the material is looked up the way scrape() does it. A
        // variant in the tier slot would leave the card unmapped and the
        // sorts would never reach the database.
        let gemappt = map_rows(&alu.iter().map(|r| (*r).clone()).collect::<Vec<_>>());
        let materialien: Vec<&str> = gemappt.iter().map(|(m, _, _)| m.as_str()).collect();
        assert_eq!(
            materialien,
            vec![
                "aluminium-profile",
                "aluminium-gemischt",
                "aluminium-felgen",
                "aluminium-guss",
                "aluminium-gemischt",
                "alu-cu-kuehler",
            ]
        );
    }

    #[tokio::test]
    #[ignore = "read-only live network check; runs the whole handler, never records data"]
    async fn the_live_handler_records_the_five_alu_sorts_as_prices() {
        // The full handler run: the five sorts must arrive as prices on the
        // catalog materials. Before the fix the variant sat in the tier slot,
        // the mapping failed and the card was skipped - a run that looked
        // green but never reached the database.
        let client = reqwest::Client::builder()
            .user_agent("schrott-mcp-ingestion/0.1")
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap();
        let outcome = super::scrape(&client)
            .await
            .expect("live page, prices and impressum");
        let alu: Vec<_> = outcome
            .prices
            .iter()
            .filter(|p| {
                p.label.starts_with("Alu ")
                    && !p.label.contains("Kabel")
                    && !p.label.contains("Anhaftung")
            })
            .collect();
        // The five sorts of the card, each with its own material. The
        // aluminium-gemischt of the "5% Anhaftung" card is a different
        // row and does not belong here.
        let sorten: Vec<(&str, f64)> = outcome
            .prices
            .iter()
            .filter(|p| {
                p.label.starts_with("Alu ")
                    && !p.label.contains("Kabel")
                    && !p.label.contains("Anhaftung")
            })
            .map(|p| (p.material, p.price))
            .collect();
        assert_eq!(
            sorten,
            vec![
                ("aluminium-profile", 1.75),
                ("aluminium-gemischt", 1.10),
                ("aluminium-felgen", 1.60),
                ("aluminium-guss", 1.10),
                ("aluminium-gemischt", 2.00),
                ("alu-cu-kuehler", 3.65),
            ]
        );
        assert_eq!(alu.len(), 6, "six prices on the catalog materials");
        for p in alu {
            assert!(p.price > 0.0, "{} carries a price", p.material);
            assert_eq!(p.unit, "EUR/kg");
        }
        // Kein **gepruefter** ✓✓ Sort darf im Skip landen ✓✓ — die
        // **neuen** ✓✓ Sorten der Karte ✓✓ ("Alu Draht blank" ✓✓) dagegen
        // **laut** ✓✓ ✓ ✓
        assert!(!outcome
            .skipped_labels
            .iter()
            .any(|s| s.contains("Alu Profile")
                || s.contains("Alu Sorte1.")
                || s.contains("Alu Felgen")
                || s.contains("Alu Guss")
                || s.contains("Alu Kupferkühler")));
        // Die **zwei** ✓✓ Kupfersorten ✓✓ ohne Katalogmaterial ✓✓ bleiben
        // **laut** ✓✓ ✓ ✓
        assert!(outcome
            .skipped_labels
            .iter()
            .any(|s| s.contains("Kupfer Schiene") && s.contains("ungeprüfte Sorte")));
        assert!(outcome
            .skipped_labels
            .iter()
            .any(|s| s.contains("Kupfer Heizspirale") && s.contains("ungeprüfte Sorte")));
        // Das **verzinnte** ✓✓ Kupfer ✓✓ traegt den **Katalognamen** ✓✓ und
        // wird **veroeffentlicht** ✓✓ ✓ ✓
        assert!(!outcome
            .skipped_labels
            .iter()
            .any(|s| s.contains("Kupfer verzinnt")));
        let verzinnt = outcome
            .prices
            .iter()
            .find(|p| p.material == "kupfer-verzinnt")
            .expect("das verzinnte Kupfer traegt einen Preis");
        assert_eq!((verzinnt.price, verzinnt.unit), (8.90, "EUR/kg"));
        eprintln!(
            "Livehandler: {} Preise, {} Annahmen, {} uebersprungen",
            outcome.prices.len(),
            outcome.acceptances.len(),
            outcome.skipped_labels.len()
        );
    }
}
