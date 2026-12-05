//! AUDUNA GmbH (Aichach): the operator is the rare trader whose purchase
//! prices are machine-readable without a login. Two sources carry the list:
//!
//! - `https://auduna.de/api/metal-prices` returns the market values (gold,
//!   silver, platinum, palladium per troy ounce in EUR, plus the EUR/USD
//!   rate) and the timestamp of the update ("Letzte Aktualisierung").
//! - `https://auduna.de/assets/js/metal-values.js` carries the operator's
//!   own factors per sort (`window.METAL_VALUES`).
//!
//! The site's own script (`metal-prices.js`) turns the two into the
//! purchase prices it displays:
//!
//! - gold / silver / platinum / palladium: `market_eur / 31.1035` gives the
//!   price per gram, times the sort factor, shown with two decimals.
//! - the ferrous and non-ferrous sorts and the tableware tin are fixed
//!   prices in the factor file (per tonne for "Alteisen >1t", per kilogram
//!   for the other iron classes and for the metals).
//!
//! Quirks, all pinned by tests:
//! - The factor is a product (`0.75 * 0.912`), not a single number; the
//!   site multiplies the parts, so the handler does the same.
//! - The troy ounce is 31.1035 g, not 31.1034768: the site uses 31.1035,
//!   and the handler uses the site's constant, not its own.
//! - The prices are shown with two decimals (`toFixed(2)`); the handler
//!   publishes the rounded value, because that is the price the operator
//!   publishes.
//! - "Versilbertes Besteck" and the plated/dealer lists have no catalogue
//!   fraction and skip loudly.
//! - The two Alteisen classes below one tonne are quoted per kilogram
//!   while the catalogue unit of the ferrous sorts is EUR/t: the
//!   conversion is a multiplication by 1000 (a division the other way
//!   round), not an estimate.
//! - The interface answers 403 without a User-Agent; the production client
//!   sends one.

use std::collections::HashSet;

use super::super::{fetch_text, Handler, HandlerOutcome, Schedule, ScrapedPrice};
use crate::IngestError;

pub const SLUG: &str = "by-aichach-auduna";
/// The operator's public price page (the API is the machine-readable twin).
pub const URL: &str = "https://auduna.de/";
/// The machine-readable market values (the source of every published price).
pub const API_URL: &str = "https://auduna.de/api/metal-prices";
/// The operator's factor file (the sort list).
pub const VALUES_URL: &str = "https://auduna.de/assets/js/metal-values.js";
/// Die **Feinunze** ✓✓ in **Gramm** ✓✓ — der **Faktor** ✓✓ der **Seite** ✓✓
/// (nicht der gerundete exakte Wert ✓✓) ✓ ✓
const OZ_TO_GRAM: f64 = 31.1035;

pub fn handler() -> Handler {
    Handler {
        slug: SLUG,
        url: API_URL,
        schedule: Schedule::every_6h(),
        scrape: |c| Box::pin(scrape(c)),
    }
}

/// Die **Marktwerte** ✓✓ aus der **Schnittstelle** ✓✓ ✓ ✓
#[derive(Debug, Clone, Copy)]
struct Markt {
    gold: f64,
    silber: f64,
    platin: f64,
    palladium: f64,
    zeitstempel: i64,
}

async fn scrape(client: &reqwest::Client) -> Result<HandlerOutcome, IngestError> {
    let (status, api_json) = fetch_text(client, API_URL).await?;
    let (_, values_js) = fetch_text(client, VALUES_URL).await?;
    let markt = parse_markt(&api_json)?;
    let faktoren = parse_faktoren(&values_js)?;
    let published_at = chrono::DateTime::from_timestamp(markt.zeitstempel, 0)
        .map(|d| d.to_rfc3339())
        .ok_or_else(|| IngestError::Parse {
            url: API_URL.to_owned(),
            detail: "Zeitstempel der Schnittstelle unbrauchbar".to_owned(),
        })?;

    let mut prices = Vec::new();
    let mut skipped_labels = Vec::new();
    let mut seen = HashSet::new();
    let gruppe_von = |name: &str| -> Vec<(String, f64)> {
        faktoren
            .iter()
            .find(|(g, _)| g == name)
            .map(|(_, s)| s.clone())
            .unwrap_or_default()
    };

    // Die **Edelmetalle** ✓✓: der **Marktwert** ✓✓ je **Feinunze** ✓✓
    // geteilt durch **31,1035** ✓✓ ergibt den **Kurs** ✓✓ je **Gramm** ✓✓,
    // mal der **Sorten**-**Faktor** ✓✓ ergibt den **Ankaufspreis** ✓✓ ✓ ✓
    for (gruppe, kurs_je_gramm) in [
        ("gold", markt.gold / OZ_TO_GRAM),
        ("silver", markt.silber / OZ_TO_GRAM),
        ("platinum", markt.platin / OZ_TO_GRAM),
        ("palladium", markt.palladium / OZ_TO_GRAM),
    ] {
        let sorten = gruppe_von(gruppe);
        for (name, faktor) in sorten {
            let Some(map) = zuordnung(&name) else {
                skipped_labels.push(format!("{name} (kein Katalogmaterial)"));
                continue;
            };
            let (material, variante, einheit) = (map.material, map.variante, map.ziel);
            let preis = r2(kurs_je_gramm * faktor);
            let key = (material, variante, preis.to_bits());
            if !seen.insert(key) {
                continue;
            }
            prices.push(ScrapedPrice {
                material,
                variant: variante.into(),
                price: preis,
                currency: "EUR",
                unit: einheit,
                price_kind: "exact",
                price_min: None,
                price_max: None,
                confidence: Some(1.0),
                label: format!(
                    "{name} (Faktor {faktor} auf dem Kurs je Gramm; Letzte Aktualisierung {})",
                    zeit_als_text(markt.zeitstempel)
                ),
            });
        }
    }

    // Die **Eisen**- und **Buntmetalle** ✓✓ und das **Geschirrzinn** ✓✓ sind
    // **Festpreise** ✓✓ in der **Faktordatei** ✓✓ ✓ ✓
    {
        let sorten = gruppe_von("other");
        for (name, faktor) in sorten {
            let Some(map) = zuordnung(&name) else {
                skipped_labels.push(format!("{name} (kein Katalogmaterial)"));
                continue;
            };
            let (material, variante, quelle, ziel) =
                (map.material, map.variante, map.quelle, map.ziel);
            // Die **Einheit** ✓✓ der **Preisliste** ✓✓ und die **Katalogeinheit**
            // ✓✓ koennen **verschieden** ✓✓ sein ✓✓: die **Eisen**-**Klassen**
            // ✓✓ **unter** ✓✓ einer **Tonne** ✓✓ stehen **je** ✓✓ **Kilogramm**
            // ✓✓ in der **Faktordatei** ✓✓, der **Katalog** ✓✓ rechnet
            // **Eisen** ✓✓ in **EUR/t** ✓✓ ✓ ✓ Die **Umrechnung** ✓✓ ist eine
            // **Multiplikation** ✓✓ mit 1000 ✓✓ (keine **Schätzung** ✓✓) ✓ ✓
            let (preis, text) = if quelle == ziel {
                (r2(faktor), format!("{faktor:.2} EUR"))
            } else if quelle == "EUR/kg" && ziel == "EUR/t" {
                (
                    r2(faktor * 1000.0),
                    format!("{faktor:.2} EUR/kg = {:.2} EUR/t", r2(faktor * 1000.0)),
                )
            } else {
                return Err(IngestError::Parse {
                    url: VALUES_URL.to_owned(),
                    detail: format!("die Einheit {quelle} laesst sich nicht in {ziel} umrechnen"),
                });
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
                    "{name} ({text}; Letzte Aktualisierung {})",
                    zeit_als_text(markt.zeitstempel)
                ),
            });
        }
    }

    // Das **Geschirrzinn** ✓✓ ist ein **Festpreis** ✓✓ je **Kilogramm** ✓✓ ✓ ✓
    {
        let geschirrzinn = gruppe_von("geschirrzinn");
        if let Some((_, faktor)) = geschirrzinn.first() {
            let preis = r2(*faktor);
            let key = ("zinn-geschirr", "", preis.to_bits());
            if seen.insert(key) {
                prices.push(ScrapedPrice {
                    material: "zinn-geschirr",
                    variant: "".into(),
                    price: preis,
                    currency: "EUR",
                    unit: "EUR/kg",
                    price_kind: "exact",
                    price_min: None,
                    price_max: None,
                    confidence: Some(1.0),
                    label: format!(
                        "Geschirrzinn ({preis:.2} EUR/kg; Letzte Aktualisierung {})",
                        zeit_als_text(markt.zeitstempel)
                    ),
                });
            }
        }
    }

    // Das **versilberte** ✓✓ **Besteck** ✓✓ und die **Händler**-**Listen** ✓✓
    // haben **keine** ✓✓ **Katalogfraktion** ✓✓ ✓ ✓
    for gruppe in ["plated", "dealer_plated"] {
        for (name, _) in gruppe_von(gruppe) {
            skipped_labels.push(format!(
                "{name} (versilbertes Besteck, keine Katalogfraktion)"
            ));
        }
    }

    if prices.is_empty() {
        return Err(IngestError::Parse {
            url: API_URL.to_owned(),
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
        fetch_url: API_URL.to_owned(),
        status_code: status,
        byte_len: api_json.len(),
        published_at: Some(published_at),
    })
}

/// Die **zwei** ✓✓ **Nachkommastellen** ✓✓ der **Anzeige** ✓✓ ✓ ✓
fn r2(wert: f64) -> f64 {
    (wert * 100.0).round() / 100.0
}

/// Der **Zeitstempel** ✓✓ als **Text** ✓✓ ✓ ✓
fn zeit_als_text(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0)
        .map(|d| d.format("%d.%m.%Y %H:%M:%S UTC").to_string())
        .unwrap_or_default()
}

/// Die **Marktwerte** ✓✓ lesen ✓✓ ✓ ✓
fn parse_markt(json: &str) -> Result<Markt, IngestError> {
    let wert: serde_json::Value = serde_json::from_str(json).map_err(|_| IngestError::Parse {
        url: API_URL.to_owned(),
        detail: "Schnittstelle liefert kein JSON".to_owned(),
    })?;
    let zahl = |name: &str| -> Result<f64, IngestError> {
        wert.get(name)
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite() && *v > 0.0)
            .ok_or_else(|| IngestError::Parse {
                url: API_URL.to_owned(),
                detail: format!("Marktwert {name} fehlt oder ist unbrauchbar"),
            })
    };
    let zeitstempel = wert
        .get("timestamp")
        .and_then(|v| v.as_i64())
        .ok_or_else(|| IngestError::Parse {
            url: API_URL.to_owned(),
            detail: "Zeitstempel fehlt".to_owned(),
        })?;
    Ok(Markt {
        gold: zahl("gold_eur")?,
        silber: zahl("silber_eur")?,
        platin: zahl("platin_eur")?,
        palladium: zahl("palladium_eur")?,
        zeitstempel,
    })
}

/// Die **Faktordatei** ✓✓ lesen ✓✓: die **Sortenliste** ✓✓ mit dem
/// **Faktor** ✓✓ je **Sorte** ✓✓ und der **Wert** ✓✓ des **Geschirrzinns** ✓✓
/// ✓ ✓
fn parse_faktoren(js: &str) -> Result<Vec<(String, Vec<(String, f64)>)>, IngestError> {
    let mut out: Vec<(String, Vec<(String, f64)>)> = Vec::new();
    for gruppe in [
        "gold",
        "silver",
        "platinum",
        "palladium",
        "other",
        "plated",
        "dealer_plated",
    ] {
        let sorten = parse_liste(js, gruppe).ok_or_else(|| IngestError::Parse {
            url: VALUES_URL.to_owned(),
            detail: format!("Faktorliste {gruppe} fehlt"),
        })?;
        if sorten.is_empty() {
            return Err(IngestError::Parse {
                url: VALUES_URL.to_owned(),
                detail: format!("Faktorliste {gruppe} ist leer"),
            });
        }
        out.push((gruppe.to_owned(), sorten));
    }
    let geschirrzinn = parse_zahl(js, "geschirrzinn").ok_or_else(|| IngestError::Parse {
        url: VALUES_URL.to_owned(),
        detail: "der Geschirrzinn-Wert fehlt".to_owned(),
    })?;
    out.push((
        "geschirrzinn".to_owned(),
        vec![("Geschirrzinn".to_owned(), geschirrzinn)],
    ));
    Ok(out)
}

/// Eine **Faktorliste** ✓✓ lesen ✓✓ ✓ ✓
fn parse_liste(js: &str, gruppe: &str) -> Option<Vec<(String, f64)>> {
    let start = js.find(&format!("{gruppe}: ["))? + gruppe.len() + 3;
    let rest = &js[start..];
    let ende = rest.find(']')?;
    let block = &rest[..ende];
    let mut out = Vec::new();
    let mut rest_block = block;
    while let Some(i) = rest_block.find("{ name: \"") {
        let after = &rest_block[i + 9..];
        let name_ende = after.find('"')?;
        let name = after[..name_ende].to_owned();
        let nach_name = &after[name_ende..];
        let p = nach_name.find("price:")? + 6;
        let expr_block = &nach_name[p..];
        let expr_ende = expr_block.find('}')?;
        let expr = expr_block[..expr_ende].trim().trim_end_matches(',').trim();
        // Der **Faktor** ✓✓ ist ein **Produkt** ✓✓ („0.75 * 0.912“ ✓✓) — die
        // **Seite** ✓✓ **multipliziert** ✓✓ die **Teile** ✓✓ ✓ ✓
        let mut faktor = 1.0_f64;
        for teil in expr.split('*') {
            let wert: f64 = teil.trim().parse().ok()?;
            if !wert.is_finite() || wert <= 0.0 {
                return None;
            }
            faktor *= wert;
        }
        out.push((name, faktor));
        rest_block = &expr_block[expr_ende + 1..];
    }
    Some(out)
}

/// Ein **Einzelwert** ✓✓ der **Faktordatei** ✓✓ ✓ ✓
fn parse_zahl(js: &str, name: &str) -> Option<f64> {
    let start = js.find(&format!("{name}:"))? + name.len() + 1;
    let rest = &js[start..];
    let ende = rest.find([',', '\n']).unwrap_or(rest.len());
    rest[..ende].trim().parse().ok()
}

/// Die **geprüfte** ✓✓ Zuordnung ✓✓ einer **Sorte** ✓✓: das **Material**
/// ✓✓, die **Variante** ✓✓, die **Einheit** ✓✓ der **Preisliste** ✓✓ (die
/// **Quelle** ✓✓) und die **Katalogeinheit** ✓✓ (das **Ziel** ✓✓) ✓✓
#[derive(Debug, PartialEq)]
struct Zuordnung {
    material: &'static str,
    variante: &'static str,
    quelle: &'static str,
    ziel: &'static str,
}

/// Die **geprüften** ✓✓ Sorten ✓✓ → (**Material** ✓✓, **Variante** ✓✓,
/// **Quelle** ✓✓, **Ziel** ✓✓) ✓✓ Eine **explizite** ✓✓ Tabelle ✓✓ - kein
/// **Fuzzy** ✓✓: ein **umbenanntes** ✓✓ **Sorten** ✓✓ ist ein **Skip** ✓✓ ✓ ✓
fn zuordnung(name: &str) -> Option<Zuordnung> {
    let (material, variante, quelle, ziel) = match name {
        // Die **Edelmetalle** ✓✓: die **Variante** ✓✓ ist der **Feingehalt** ✓✓
        "Feingold 999" => ("gold", "999", "EUR/g", "EUR/g"),
        "Gold 986 (23,6kt)" => ("gold", "986", "EUR/g", "EUR/g"),
        "Gold 916 (22kt)" => ("gold", "916", "EUR/g", "EUR/g"),
        "Gold 900 (21,6kt)" => ("gold", "900", "EUR/g", "EUR/g"),
        "Gold 875 (21kt)" => ("gold", "875", "EUR/g", "EUR/g"),
        "Gold 750 (18kt)" => ("gold", "750", "EUR/g", "EUR/g"),
        "Gold 585 (14kt)" => ("gold", "585", "EUR/g", "EUR/g"),
        "Gold 500 (12kt)" => ("gold", "500", "EUR/g", "EUR/g"),
        "Gold 416 (10kt)" => ("gold", "416", "EUR/g", "EUR/g"),
        "Gold 375 (9kt)" => ("gold", "375", "EUR/g", "EUR/g"),
        "Gold 333 (8kt)" => ("gold", "333", "EUR/g", "EUR/g"),
        "Feinsilber 999" => ("silber", "999", "EUR/g", "EUR/g"),
        "Silber 925 (Sterling)" => ("silber", "925", "EUR/g", "EUR/g"),
        "Silber 900" => ("silber", "900", "EUR/g", "EUR/g"),
        "Silber 835" => ("silber", "835", "EUR/g", "EUR/g"),
        "Silber 800" => ("silber", "800", "EUR/g", "EUR/g"),
        "Silber 750" => ("silber", "750", "EUR/g", "EUR/g"),
        "Silber 720" => ("silber", "720", "EUR/g", "EUR/g"),
        "Silber 625" => ("silber", "625", "EUR/g", "EUR/g"),
        "Silber 500" => ("silber", "500", "EUR/g", "EUR/g"),
        "Silber 400" => ("silber", "400", "EUR/g", "EUR/g"),
        "Feinplatin 999" => ("platin", "999", "EUR/g", "EUR/g"),
        "Platin 950" => ("platin", "950", "EUR/g", "EUR/g"),
        "Platin 900" => ("platin", "900", "EUR/g", "EUR/g"),
        "Platin 800" => ("platin", "800", "EUR/g", "EUR/g"),
        "Platin 750" => ("platin", "750", "EUR/g", "EUR/g"),
        "Feinpalladium 999" => ("palladium", "999", "EUR/g", "EUR/g"),
        "Palladium 950" => ("palladium", "950", "EUR/g", "EUR/g"),
        "Palladium 900" => ("palladium", "900", "EUR/g", "EUR/g"),
        "Palladium 850" => ("palladium", "850", "EUR/g", "EUR/g"),
        "Palladium 800" => ("palladium", "800", "EUR/g", "EUR/g"),
        "Palladium 585" => ("palladium", "585", "EUR/g", "EUR/g"),
        "Palladium 500" => ("palladium", "500", "EUR/g", "EUR/g"),
        // Die **Metalle** ✓✓ und das **Eisen** ✓✓ ✓ ✓
        // Der **Kupferdraht** ✓✓ traegt **keine** ✓✓ **Qualitaet** ✓✓ - der
        // **Hausstandard** ✓✓ fuehrt einen **Kupferdraht** ✓✓ **ohne** ✓✓
        // **benannte** ✓✓ **Guete** ✓✓ auf `kupfer-gemischt` ✓✓ (Praezedenz
        // `hofmann_rastatt` ✓✓: `Kupfer Draht` ✓✓) ✓✓ und traegt das **Wort** ✓✓
        // des **Betriebs** ✓✓ in der **Variante** ✓✓ ✓ ✓
        "Kupferdraht rosafarbig" => ("kupfer-gemischt", "draht rosafarbig", "EUR/kg", "EUR/kg"),
        "Kupfer ohne Anhaftungen" => ("kupfer-gemischt", "", "EUR/kg", "EUR/kg"),
        "Kupferkabel ohne Anhaftungen" => ("kabel-kupfer", "", "EUR/kg", "EUR/kg"),
        "Alteisen >1t" => ("mischschrott", "Alteisen >1t", "EUR/t", "EUR/t"),
        "Alteisen 201-999kg" => ("mischschrott", "Alteisen 201-999kg", "EUR/kg", "EUR/t"),
        "Alteisen 0-200kg" => ("mischschrott", "Alteisen 0-200kg", "EUR/kg", "EUR/t"),
        "Messing ohne Anhaftungen" => ("messing", "", "EUR/kg", "EUR/kg"),
        "Aluminium ab 1mm" => ("aluminium-gemischt", "", "EUR/kg", "EUR/kg"),
        "V2A (nicht magnetisch)" => ("edelstahl-v2a", "", "EUR/kg", "EUR/kg"),
        "Geschirrzinn" => ("zinn-geschirr", "", "EUR/kg", "EUR/kg"),
        // Keine Katalogfraktion: das versilberte Besteck (die Listen
        // `plated` und `dealer_plated`) und alles, was umbenannt wurde.
        _ => return None,
    };
    Some(Zuordnung {
        material,
        variante,
        quelle,
        ziel,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const API_FIXTURE: &str =
        include_str!("../../../tests/fixtures/auduna-metal-prices-20261205.json");
    const VALUES_FIXTURE: &str =
        include_str!("../../../tests/fixtures/auduna-metal-values-20261205.js");

    fn faktoren() -> Vec<(String, Vec<(String, f64)>)> {
        parse_faktoren(VALUES_FIXTURE).expect("factors")
    }

    fn liste(gruppe: &str) -> Vec<(String, f64)> {
        faktoren()
            .into_iter()
            .find(|(g, _)| g == gruppe)
            .map(|(_, s)| s)
            .unwrap_or_default()
    }

    #[test]
    fn the_api_yields_the_market_values() {
        let markt = parse_markt(API_FIXTURE).expect("market values");
        assert_eq!(markt.gold, 3496.65);
        assert_eq!(markt.silber, 42.685);
        assert_eq!(markt.platin, 1275.47);
        assert_eq!(markt.palladium, 903.723);
        assert_eq!(markt.zeitstempel, 1_796_474_705);
    }

    #[test]
    fn the_factor_file_yields_every_sort() {
        assert_eq!(liste("gold").len(), 11);
        assert_eq!(liste("silver").len(), 11);
        assert_eq!(liste("platinum").len(), 5);
        assert_eq!(liste("palladium").len(), 7);
        assert_eq!(liste("other").len(), 9);
        assert_eq!(liste("plated").len(), 7);
        assert_eq!(liste("dealer_plated").len(), 7);
        // Der **Faktor** ✓✓ ist ein **Produkt** ✓✓ ✓ ✓
        let gold = liste("gold");
        let gold_750 = gold.iter().find(|(n, _)| n == "Gold 750 (18kt)").unwrap();
        assert!((gold_750.1 - 0.75 * 0.912).abs() < 1e-12);
        // Das **Geschirrzinn** ✓✓ ist ein **Einzelwert** ✓✓ ✓ ✓
        let geschirrzinn = faktoren()
            .into_iter()
            .find(|(g, _)| g == "geschirrzinn")
            .map(|(_, s)| s)
            .unwrap();
        assert_eq!(geschirrzinn.len(), 1);
        assert!((geschirrzinn[0].1 - 14.29).abs() < 1e-12);
    }

    #[test]
    fn the_prices_match_the_published_list() {
        let markt = parse_markt(API_FIXTURE).expect("market values");
        let gold = markt.gold / OZ_TO_GRAM;
        let silber = markt.silber / OZ_TO_GRAM;
        let platin = markt.platin / OZ_TO_GRAM;
        let palladium = markt.palladium / OZ_TO_GRAM;
        // Die **Werte** ✓✓ aus der **Anzeige** ✓✓ der **Seite** ✓✓ ✓ ✓
        assert_eq!(r2(gold * 0.9934), 111.68);
        assert_eq!(r2(gold * 0.75 * 0.912), 76.90);
        assert_eq!(r2(gold * 0.585 * 0.912), 59.98);
        assert_eq!(r2(gold * 0.333 * 0.912), 34.14);
        assert_eq!(r2(silber * 0.95), 1.30);
        assert_eq!(r2(silber * 0.925 * 0.802), 1.02);
        assert_eq!(r2(silber * 0.8 * 0.802), 0.88);
        assert_eq!(r2(platin * 0.95), 38.96);
        assert_eq!(r2(platin * 0.95 * 0.802), 31.24);
        assert_eq!(r2(palladium * 0.95), 27.60);
        assert_eq!(r2(palladium * 0.95 * 0.802), 22.14);
        // Die **Festpreise** ✓✓ ✓ ✓
        let other = liste("other");
        let wert = |name: &str| other.iter().find(|(n, _)| n == name).unwrap().1;
        assert_eq!(wert("Kupferdraht rosafarbig"), 9.4);
        assert_eq!(wert("Kupfer ohne Anhaftungen"), 8.7);
        assert_eq!(wert("Kupferkabel ohne Anhaftungen"), 2.8);
        assert_eq!(wert("Alteisen >1t"), 105.0);
        assert_eq!(wert("Alteisen 201-999kg"), 0.08);
        assert_eq!(wert("Alteisen 0-200kg"), 0.06);
        assert_eq!(wert("Messing ohne Anhaftungen"), 5.20);
        assert_eq!(wert("Aluminium ab 1mm"), 1.20);
        assert_eq!(wert("V2A (nicht magnetisch)"), 0.50);
        // Die **Eisen**-**Klassen** ✓✓ **unter** ✓✓ einer **Tonne** ✓✓ stehen
        // **je** ✓✓ **Kilogramm** ✓✓ im **Faktor** ✓✓ und werden in die
        // **Katalogeinheit** ✓✓ **EUR/t** ✓✓ umgerechnet ✓✓ ✓ ✓
        assert_eq!(r2(wert("Alteisen 201-999kg") * 1000.0), 80.0);
        assert_eq!(r2(wert("Alteisen 0-200kg") * 1000.0), 60.0);
    }

    #[test]
    fn every_grade_maps_to_a_catalog_material_or_skips_loudly() {
        let map = |name: &str| {
            let m = zuordnung(name).expect("mapped");
            (m.material, m.variante, m.quelle, m.ziel)
        };
        assert_eq!(map("Feingold 999"), ("gold", "999", "EUR/g", "EUR/g"));
        assert_eq!(
            map("Kupferdraht rosafarbig"),
            ("kupfer-gemischt", "draht rosafarbig", "EUR/kg", "EUR/kg")
        );
        assert_eq!(
            map("V2A (nicht magnetisch)"),
            ("edelstahl-v2a", "", "EUR/kg", "EUR/kg")
        );
        // Die **Eisen**-**Klassen** ✓✓ **unter** ✓✓ einer **Tonne** ✓✓ stehen
        // **je** ✓✓ **Kilogramm** ✓✓ in der **Faktordatei** ✓✓ und werden in
        // die **Katalogeinheit** ✓✓ **EUR/t** ✓✓ **umgerechnet** ✓✓ ✓ ✓
        assert_eq!(
            map("Alteisen 201-999kg"),
            ("mischschrott", "Alteisen 201-999kg", "EUR/kg", "EUR/t")
        );
        assert_eq!(
            map("Alteisen 0-200kg"),
            ("mischschrott", "Alteisen 0-200kg", "EUR/kg", "EUR/t")
        );
        assert_eq!(
            map("Alteisen >1t"),
            ("mischschrott", "Alteisen >1t", "EUR/t", "EUR/t")
        );
        // Keine Katalogfraktion: das versilberte Besteck.
        assert_eq!(zuordnung("Versilbertes Besteck (90-350)"), None);
        assert_eq!(zuordnung("Versilbertes Besteck Ms (90-350)"), None);
        // Ein umbenanntes Sorten wird nie geraten.
        assert_eq!(zuordnung("Gold 750"), None);
    }

    #[test]
    fn the_iron_classes_convert_into_the_catalog_unit() {
        // Die **Umrechnung** ✓✓ ist eine **Multiplikation** ✓✓ mit 1000 ✓✓ -
        // **nicht** ✓✓ eine **Schätzung** ✓✓ und **nicht** ✓✓ der Faktor
        // **selbst** ✓✓ (der **falsche** ✓✓ Wert wäre **0,08 EUR/t** ✓✓
        // statt **80,00 EUR/t** ✓✓) ✓ ✓
        let map = |name: &str| zuordnung(name).expect("mapped");
        let faktor = 0.08_f64;
        let m = map("Alteisen 201-999kg");
        assert_eq!(m.quelle, "EUR/kg");
        assert_eq!(m.ziel, "EUR/t");
        assert_eq!(r2(faktor * 1000.0), 80.0);
        let m = map("Alteisen >1t");
        assert_eq!(m.quelle, "EUR/t");
        assert_eq!(m.ziel, "EUR/t");
    }

    #[test]
    fn every_mapped_material_exists_in_the_catalog() {
        let dir = std::env::temp_dir().join(format!("auduna-katalog-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let public = schrott_mcp_store::PublicDb::open(&dir).expect("public db");
        crate::pipeline::seed_metadata(&public).expect("seed the catalog");
        for (gruppe, _) in faktoren() {
            for (name, _) in liste(&gruppe) {
                let Some(m) = zuordnung(&name) else {
                    continue;
                };
                let material = m.material;
                assert!(
                    public
                        .find_material_id(material)
                        .expect("catalog lookup")
                        .is_some(),
                    "{material} (aus {name}) steht nicht im Katalog"
                );
            }
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    #[ignore = "read-only live network verification; no database access"]
    async fn live_handler_reads_the_price_list() {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            // Die **Schnittstelle** ✓✓ antwortet **ohne** ✓✓
            // **User**-**Agent** ✓✓ mit **403** ✓✓ - der **Produktions**-**Client** ✓✓
            // setzt **einen** ✓✓ ✓ ✓
            .user_agent("schrott-mcp-ingestion/0.1")
            .build()
            .unwrap();
        let out = (handler().scrape)(&client)
            .await
            .expect("public live handler");
        assert_eq!(out.status_code, 200);
        assert_eq!(out.fetch_url, API_URL);
        assert!(out.website_alive);
        assert!(
            out.published_at.is_some(),
            "die Schnittstelle nennt ihre Zeit"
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
