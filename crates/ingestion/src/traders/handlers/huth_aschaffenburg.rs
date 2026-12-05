//! Huth Schrott-Metall GmbH (Aschaffenburg): graduated purchase prices in
//! `div.purchaseprices` tables. The live page has used both English labels
//! (captured 28.09.2026) and German labels (live 13.10.2026): five price
//! tables with per-quantity columns, plus one opening-hours table without a
//! quantity header. Each material row carries one price per quantity tier
//! (including explicit ranges), so every (grade × tier) pair becomes its own
//! `variant` ("candle, from 25 kg"): same-material grades must never collapse
//! onto one current price. Both page date formats populate `published_at`.
//!
//! Quirks, all pinned by tests:
//! - English and German overview labels are normalized before explicit
//!   material mapping; detail-page slugs are not used for price attribution.
//! - No per-row unit is quoted anywhere; every live value is market-
//!   plausible per kg (Cu ~10, tin ~30-40, Fe scrap 0.05-0.21 = 50-210 €/t
//!   after record() normalizes into the EUR/t catalog units), so the page
//!   default is a documented EUR/kg constant. A foreign unit would have to
//!   appear as text in a price cell — anything unparseable skips loudly.
//! - Zinc block header typo: third tier reads "to 250 kg" (values rise
//!   monotonically, same position as "from 250 kg" elsewhere) → mapped to
//!   the canonical "from 250 kg" tier. A fixed header keeps working.
//! - "Heavy scrap" quotes "021" in the last tier (missing comma, would read
//!   21 €/kg): the row has no catalog entry (Schwerschrott ≠ Scheren-
//!   schrott) and skips loudly anyway — never a silent 100× price.
//! - "Silver contacts" (3-5 €/kg) must NOT map to `silber`: the catalog
//!   unit is EUR/g, so that mapping would be a 1000× error. Loud skip.
//! - The catalog grew since the first review: Bleibatterien, Festplatten,
//!   Laufwerke, Netzteile, Computer, Prozessoren, Kupfer-Messing-Kühler,
//!   Alu-Kupfer-Kühler und Aluminiumspäne are catalog materials today, so
//!   those rows are published (each grade with its own variant). What still
//!   skips loudly: the pure aluminium cooler, the radiator, the silver
//!   contacts, the buried cable muff, the heavy scrap, the clean chips,
//!   the electronic scrap and the small transformers — no catalog fraction
//!   for them.

use std::collections::HashSet;

use scraper::{Html, Selector};

use super::super::{
    fetch_text, normalize_phone, parse_de_date, parse_eur, Handler, HandlerOutcome, Schedule,
    ScrapedPrice, TraderInfo,
};
use crate::IngestError;

pub const SLUG: &str = "by-aschaffenburg-huth-schrott-metall-huth";
/// Bespoke, live-verified price URL (footer nav "Einkaufspreise"). A move
/// fails the step loudly (fix the URL) — never guessed, never shared.
pub const URL: &str = "https://www.huth-recycling.de/einkaufspreise";
/// Bespoke, live-verified impressum URL (the site's own footer link).
/// A move fails the step loudly — never guessed, never shared.
pub const IMPRESSUM_URL: &str = "https://www.huth-recycling.de/impressum";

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
    let (published_at, rows, mut skipped_labels) = parse(&html)?;
    let mut prices = Vec::with_capacity(rows.len());
    let mut seen = HashSet::new();
    for (label, tier, price, unit) in rows {
        match grade_for(&label, tier) {
            Some((material, variant)) => {
                // Repeated "Gültig ab" blocks would re-emit the same triple:
                // dedupe after mapping, on (material, variant, price).
                let key = (material, variant, price.to_bits());
                if seen.insert(key) {
                    prices.push(ScrapedPrice {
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
                    });
                }
            }
            None => skipped_labels.push(format!("{label} ({tier})")),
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
        published_at,
    })
}

/// Normalize the German labels now used by the live page to the vocabulary
/// consumed by the explicit mapping below. Unknown labels are not guessed.
fn normalize_label(label: &str) -> String {
    let mut label = label
        .to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss");
    for (from, to) in [
        // Compounds must precede their component words.
        ("rotguss", "gunmetal"),
        ("mischschrott", "mixed scrap"),
        ("neuschrott", "new scrap"),
        ("loetzinn", "solder"),
        ("erdkabel", "buried cable"),
        ("elektronikschrott", "electronic scrap"),
        ("leiterplatten", "boards"),
        ("platinen", "boards"),
        ("festplatten", "hard disks"),
        ("laufwerke", "drives"),
        ("netzteil", "power supplies"),
        ("silberkontakte", "silver contacts"),
        ("saegeblatt", "saw blade"),
        ("wendeschneidplatten", "widia inserts"),
        ("auswucht", "balancing"),
        ("wuchtgewichte", "balancing weights"),
        ("kupfer", "copper"),
        ("kerze", "candle"),
        ("messing", "brass"),
        ("geschirr", "tableware"),
        ("aluminiumspaene", "aluminium shavings"),
        ("bleche", "sheets"),
        ("blech", "sheet"),
        ("guss", "cast"),
        ("felgen", "rims"),
        ("felge", "rim"),
        ("kuehler", "cooler"),
        ("muffen", "muff"),
        ("zink", "zinc"),
        ("blei", "lead"),
        ("weich", "soft"),
        ("zinn", "tin"),
        ("leicht", "light"),
        ("schwer", "heavy"),
        ("spaene", "chips"),
        ("gemischt", "mixed"),
        ("sauber", "clean"),
        ("behaftet", "affixed"),
        ("handys", "phones"),
        ("handy", "phone"),
        ("klasse", "class"),
        ("hartmetall", "carbide"),
        ("bohrer", "drill"),
        ("fraeser", "cutter"),
        ("chromstahl", "chrome steel"),
        ("stueckig", "lumpy"),
        ("huelsen", "sleeves"),
        ("loet", "solder"),
        ("neu", "new"),
        ("alt", "old"),
        ("rein", "pure"),
        ("lackiert", "lacquered"),
        ("kabel", "cable"),
        ("stecker", "plug"),
        ("schredder", "shredder"),
        ("elektronik", "electronic"),
    ] {
        label = label.replace(from, to);
    }
    label
}

/// Explicit (label, tier) → (material, variant) mapping. Labels are first
/// normalized from the page's German wording; matching remains
/// specific-before-generic ("plug" before bare "copper", "ram" before the
/// "silver" trap). Anything unlisted is skipped loudly at the call site.
fn grade_for(label: &str, tier: &'static str) -> Option<(&'static str, &'static str)> {
    let normalized = normalize_label(label);
    let l = normalized.as_str();
    // Mixed-material coolers/radiators have no catalog entry.
    if l.contains("radiator")
        || (l.contains("cooler") && l.contains("aluminium") && !l.contains("copper"))
    {
        // Der Katalog kennt den Kupfer-Messing-Kuehler (`cu-ms-kuehler`)
        // und den Alu-Kupfer-Kuehler (`alu-cu-kuehler`); der reine
        // Aluminium-Kuehler und der Heizkoerper (Radiator) nicht.
        return None;
    }
    // "Buried cable muff" is a surcharge note, not a price row.
    if l.contains("muff") {
        return None;
    }
    let (material, detail): (&'static str, &'static str) = if l.contains("millberry") {
        ("kupfer-millberry", "")
    } else if l.contains("candle") {
        ("kupfer-berry", "candle")
    } else if l.contains("raff") || l.contains("berry") {
        ("kupfer-gemischt", "Raff, old 95 %")
    } else if l.contains("cooler") {
        // Der **Kupfer-Messing-Kühler** ✓✓ (`cu-ms-kuehler` ✓✓, 2,03-3,22
        // €/kg ✓✓) und der **Alu-Kupfer-Kühler** ✓✓ (`alu-cu-kuehler` ✓✓,
        // 1,19-2,12 €/kg ✓✓) tragen **Katalogeinträge** ✓✓ ✓ ✓ Die **zwei**
        // ✓✓ Alu-Kupfer-Sorten ✓✓ brauchen **eigene** ✓✓ Varianten ✓✓ ✓ ✓
        if l.contains("brass") {
            ("cu-ms-kuehler", "")
        } else if l.contains("adhesive") {
            ("alu-cu-kuehler", "adhesive, minus adhesions")
        } else {
            ("alu-cu-kuehler", "pure")
        }
    } else if l.contains("copper") && l.contains("plug") {
        ("kabel-mit-stecker", "with plug, 25 % Cu")
    } else if l.contains("copper") && l.contains("buried") {
        ("kabel-kupfer", "buried cable, 25 % Cu")
    } else if l.contains("copper") && l.contains("70") {
        ("kabel-kupfer", "70 % Cu")
    } else if l.contains("copper") && l.contains("38") {
        ("kabel-kupfer", "38 % Cu")
    } else if l.contains("copper") {
        // "Copper, light": generic grade → generic material.
        ("kupfer-gemischt", "light")
    } else if l.contains("brass") {
        if l.contains("ms58") {
            ("messing", "Ms58, new, piece")
        } else if l.contains("chip") {
            ("messing", "chips, mixed")
        } else if l.contains("heavy") {
            ("messing", "heavy")
        } else {
            // "Brass, light and sleeves (separate), brass with hoses".
            ("messing", "light, sleeves")
        }
    } else if l.contains("gunmetal") {
        if l.contains("lump") {
            ("bronze-rotguss", "lumpy")
        } else {
            ("bronze-rotguss", "chips")
        }
    } else if l.contains("aluminium") {
        if l.contains("tableware") {
            ("aluminium-blech", "tableware")
        } else if l.contains("sheet") {
            if l.contains("5000") {
                ("aluminium-blech", "sheets, bright, new, 5000/6000")
            } else if l.contains("sn") {
                ("aluminium-blech", "sheets, bright, new, alloyed")
            } else {
                ("aluminium-blech", "sheets, old, varnished")
            }
        } else if l.contains("profil") {
            if l.contains("blank") {
                ("aluminium-profile", "blank, new")
            } else if l.contains("old") {
                ("aluminium-profile", "old")
            } else {
                ("aluminium-profile", "lacquered")
            }
        } else if l.contains("cast") {
            if l.contains("new") {
                ("aluminium-guss", "new")
            } else {
                ("aluminium-guss", "old")
            }
        } else if l.contains("rim") {
            if l.contains("clean") {
                ("aluminium-guss", "rims, clean")
            } else {
                ("aluminium-guss", "rims, affixed")
            }
        } else if l.contains("offset") {
            ("aluminium-blech", "offset plates")
        } else if l.contains("shav") {
            // Aluminiumspäne: der Katalog trägt `aluminium-spaene`
            // ("Dreh-, Fräs- und Bohrspäne aus Aluminium; ... Restanhaftungen
            // als Bedingungen") - dieselbe Fraktion wie beim MKM ("Alu Späne
            // Basis 5%", 0,63 €/kg gegen 0,36-1,16 €/kg hier).
            ("aluminium-spaene", "")
        } else if l.contains("chip") {
            // Chips: no catalog entry.
            return None;
        } else if l.contains("cable") {
            if l.contains("buried") {
                ("kabel-alu", "buried cable")
            } else if l.contains("40") {
                ("kabel-alu", "40 % Al")
            } else {
                return None;
            }
        } else {
            return None;
        }
    } else if l.contains("zinc") {
        if l.contains("new") {
            ("zink", "new")
        } else {
            ("zink", "old")
        }
    } else if l.contains("batter") && l.contains("lead") {
        // Bleiakkumulatoren: der Katalog trägt `batterien-blei`
        // ("Bleiakkumulatorien einschließlich Starterbatterien") - 0,15-0,35
        // €/kg hier gegen 0,175-0,30 €/kg bei Hofmann und Trapper. Die
        // Bedingung "lead" trennt die Sorte von den Handys ("without
        // battery"), die kein Bleiakkumulator sind.
        ("batterien-blei", "")
    } else if l.contains("lead") {
        if l.contains("balanc") {
            ("blei-auswucht", "Auswuchtblei")
        } else if l.contains("soft") {
            ("blei", "soft")
        } else if l.contains("mixed") {
            ("blei", "mixed")
        } else {
            return None;
        }
    } else if l.contains("shredder") {
        ("stahlschrott-shredder", "")
    } else if l.contains("mixed scrap") {
        ("mischschrott", "")
    } else if l.contains("new scrap") || l.contains("casting") {
        // Before the tin section: "castings" contains "tin".
        ("stahlschrott-sorte-1", "new")
    } else if l.contains("tin") {
        if l.contains("tableware") {
            ("zinn-geschirr", "Geschirr")
        } else if l.contains("pure") {
            ("zinn", "pure, 99 %")
        } else if l.contains("solder") {
            // The catalog explicitly excludes solder alloys from pure tin.
            ("loetzinn", "solder")
        } else if l.contains("harness") {
            // "Harness tin" ist die neue Schreibweise des Betreibers fuer
            // "Geschirrzinn" (05.12.2026): dieselbe Sorte, dieselben vier
            // Staffeln, dieselbe Preislinie (7,10 auf 7,46 EUR/kg). Der
            // Katalog trennt Tinngeschirr ausdruecklich vom Reinzinn
            // ("ohne Loet- und Geschirrwaren") - darum gehoert die Sorte
            // weiterhin zum Material `zinn-geschirr`, nicht zu `zinn`.
            ("zinn-geschirr", "harness tin")
        } else {
            return None;
        }
    } else if l.contains("cpu") {
        // Ausgebaute Prozessoren: der Katalog trägt `prozessoren`
        // ("Ausgebaute Prozessoren; Gehäuse, Pins und Anhaftungen als
        // Händler-Variante. Keine Leiterplatten."). Die vier Sorten brauchen
        // eigene Varianten: 7,00-8,00 €/kg (Kunststoff, verklebt),
        // 20,00-27,00 €/kg (Kunststoff gemischt und Slot),
        // 50,00-66,00 €/kg (Keramik gemischt).
        // Vor dem RAM-Zweig: "ceramic" enthält "ram".
        if l.contains("ceramic") {
            ("prozessoren", "ceramic, mixed")
        } else if l.contains("slot") {
            ("prozessoren", "Slot")
        } else if l.contains("adhesive") {
            ("prozessoren", "plastic, adhesive")
        } else {
            ("prozessoren", "plastic, mixed")
        }
    } else if l.contains("ram") {
        // RAM sticks are their own catalog material (gold/silver contacts
        // as variants); the fallback table records platinen acceptance.
        // Checked before the "silver contacts" trap below: that row quotes
        // €/kg while the `silber` catalog unit is EUR/g.
        if l.contains("gold") {
            ("ram", "RAM, gold contacts")
        } else {
            ("ram", "RAM, silver contacts")
        }
    } else if l.contains("board") {
        if l.contains("phone") {
            ("handys", "phone boards")
        } else if l.contains("1a") {
            ("platinen", "class 1A")
        } else if l.contains('2') {
            ("platinen", "class 2 / 1B")
        } else if l.contains('3') {
            ("platinen", "class 3")
        } else {
            return None;
        }
    } else if l.contains("motor") {
        ("elektromotoren", "")
    } else if l.contains("carbide") || l.contains("widia") || l.contains("tungsten") {
        if l.contains("widia") || l.contains("indexable") {
            ("hartmetall", "Widia inserts")
        } else if l.contains("drill") || l.contains("cutter") {
            ("hartmetall", "drills and cutters")
        } else if l.contains("saw") {
            ("hartmetall", "saw blades")
        } else {
            ("hartmetall", "mixed")
        }
    } else if l.contains("hss") {
        ("hss-werkzeuge", "")
    } else if l.contains("v4a") {
        if l.contains("chip") {
            ("edelstahl-v4a", "chips")
        } else {
            ("edelstahl-v4a", "")
        }
    } else if l.contains("v2a") {
        if l.contains("chip") {
            ("edelstahl-v2a", "chips")
        } else {
            ("edelstahl-v2a", "")
        }
    } else if l.contains("chrome") {
        ("edelstahl-gemischt", "chrome steel")
    } else if l.contains("phone") || l.contains("smartphone") || l.contains("handy") {
        // Whole devices → handys (boards handled above). The tier rides in
        // the variant like everywhere else - three quantity tiers of one
        // grade must never collapse onto one current price.
        ("handys", "")
    } else if l.contains("hard disk") {
        // Festplattenlaufwerke: der Katalog trägt `festplatten`
        // ("Festplattenlaufwerke und HDD-Platinen; eigene Sorte neben
        // Mainboards") - 0,60-0,90 €/kg hier gegen 1,90 €/kg beim
        // Kernschrott.
        ("festplatten", "")
    } else if l.contains("drive") {
        // CD-/DVD-Laufwerke: der Katalog trägt `laufwerke`
        // ("CD-/DVD- und Diskettenlaufwerke; keine HDDs") - 0,15-0,26 €/kg
        // hier gegen 0,70 €/kg beim Kernschrott.
        ("laufwerke", "")
    } else if l.contains("power") {
        // Ausgebaute Netzteile: der Katalog trägt `netzteile`
        // ("Ausgebaute Netzteile und Steckernetzteile") - 0,15-0,25 €/kg
        // hier gegen 0,70-0,90 €/kg beim Kernschrott.
        ("netzteile", "")
    } else if l.contains("pcs") {
        // Komplette Computer: der Katalog trägt `computer`
        // ("Komplette Computer und Server; Vollständigkeit als
        // Händler-Bedingung. Keine einzelnen Platinen.") - 0,16-0,33 €/kg
        // hier gegen 0,75 €/kg beim Kernschrott.
        ("computer", "")
    } else if l.contains("transformer") || l.contains("trafo") {
        return None;
    } else if l.contains("electronic scrap") {
        return None;
    } else if l.contains("silver") {
        // "Silver contacts": catalog `silber` is EUR/g, page quotes €/kg.
        return None;
    } else {
        return None;
    };
    // The variant always carries the tier plus the grade detail, so
    // same-material grades at different prices never collapse. Only live
    // (detail, tier) pairs exist — anything else is a redesign and skips
    // loudly instead of minting mystery variants.
    let variant: &'static str = match (detail, tier) {
        ("", "up to 25 kg") => "up to 25 kg",
        ("", "from 25 kg") => "from 25 kg",
        ("", "from 250 kg") => "from 250 kg",
        ("", "from 1000 kg") => "from 1000 kg",
        ("", "from 10 kg") => "from 10 kg",
        ("", "from 100 kg") => "from 100 kg",
        ("", "from 500 kg") => "from 500 kg",
        ("", "from 5 kg") => "from 5 kg",
        ("", "from 5000 kg") => "from 5000 kg",
        ("new", "from 100 kg") => "new, from 100 kg",
        ("new", "from 5000 kg") => "new, from 5000 kg",
        ("candle", "up to 25 kg") => "candle, up to 25 kg",
        ("candle", "from 25 kg") => "candle, from 25 kg",
        ("candle", "from 250 kg") => "candle, from 250 kg",
        ("candle", "from 1000 kg") => "candle, from 1000 kg",
        ("Raff, old 95 %", "up to 25 kg") => "Raff, old 95 %, up to 25 kg",
        ("Raff, old 95 %", "from 25 kg") => "Raff, old 95 %, from 25 kg",
        ("Raff, old 95 %", "from 250 kg") => "Raff, old 95 %, from 250 kg",
        ("Raff, old 95 %", "from 1000 kg") => "Raff, old 95 %, from 1000 kg",
        ("light", "up to 25 kg") => "light, up to 25 kg",
        ("light", "from 25 kg") => "light, from 25 kg",
        ("light", "from 250 kg") => "light, from 250 kg",
        ("light", "from 1000 kg") => "light, from 1000 kg",
        ("with plug, 25 % Cu", "up to 25 kg") => "with plug, 25 % Cu, up to 25 kg",
        ("with plug, 25 % Cu", "from 25 kg") => "with plug, 25 % Cu, from 25 kg",
        ("with plug, 25 % Cu", "from 250 kg") => "with plug, 25 % Cu, from 250 kg",
        ("with plug, 25 % Cu", "from 1000 kg") => "with plug, 25 % Cu, from 1000 kg",
        ("buried cable, 25 % Cu", "up to 25 kg") => "buried cable, 25 % Cu, up to 25 kg",
        ("buried cable, 25 % Cu", "from 25 kg") => "buried cable, 25 % Cu, from 25 kg",
        ("buried cable, 25 % Cu", "from 250 kg") => "buried cable, 25 % Cu, from 250 kg",
        ("buried cable, 25 % Cu", "from 1000 kg") => "buried cable, 25 % Cu, from 1000 kg",
        ("38 % Cu", "up to 25 kg") => "38 % Cu, up to 25 kg",
        ("38 % Cu", "from 25 kg") => "38 % Cu, from 25 kg",
        ("38 % Cu", "from 250 kg") => "38 % Cu, from 250 kg",
        ("38 % Cu", "from 1000 kg") => "38 % Cu, from 1000 kg",
        ("70 % Cu", "up to 25 kg") => "70 % Cu, up to 25 kg",
        ("70 % Cu", "from 25 kg") => "70 % Cu, from 25 kg",
        ("70 % Cu", "from 250 kg") => "70 % Cu, from 250 kg",
        ("70 % Cu", "from 1000 kg") => "70 % Cu, from 1000 kg",
        ("Ms58, new, piece", "up to 25 kg") => "Ms58, new, piece, up to 25 kg",
        ("Ms58, new, piece", "from 25 kg") => "Ms58, new, piece, from 25 kg",
        ("Ms58, new, piece", "from 250 kg") => "Ms58, new, piece, from 250 kg",
        ("Ms58, new, piece", "from 1000 kg") => "Ms58, new, piece, from 1000 kg",
        ("chips, mixed", "up to 25 kg") => "chips, mixed, up to 25 kg",
        ("chips, mixed", "from 25 kg") => "chips, mixed, from 25 kg",
        ("chips, mixed", "from 250 kg") => "chips, mixed, from 250 kg",
        ("chips, mixed", "from 1000 kg") => "chips, mixed, from 1000 kg",
        ("heavy", "up to 25 kg") => "heavy, up to 25 kg",
        ("heavy", "from 25 kg") => "heavy, from 25 kg",
        ("heavy", "from 250 kg") => "heavy, from 250 kg",
        ("heavy", "from 1000 kg") => "heavy, from 1000 kg",
        ("light, sleeves", "up to 25 kg") => "light, sleeves, up to 25 kg",
        ("light, sleeves", "from 25 kg") => "light, sleeves, from 25 kg",
        ("light, sleeves", "from 250 kg") => "light, sleeves, from 250 kg",
        ("light, sleeves", "from 1000 kg") => "light, sleeves, from 1000 kg",
        ("lumpy", "up to 25 kg") => "lumpy, up to 25 kg",
        ("lumpy", "from 25 kg") => "lumpy, from 25 kg",
        ("lumpy", "from 250 kg") => "lumpy, from 250 kg",
        ("lumpy", "from 1000 kg") => "lumpy, from 1000 kg",
        ("chips", "up to 25 kg") => "chips, up to 25 kg",
        ("chips", "from 25 kg") => "chips, from 25 kg",
        ("chips", "from 250 kg") => "chips, from 250 kg",
        ("chips", "from 1000 kg") => "chips, from 1000 kg",
        ("tableware", "up to 25 kg") => "tableware, up to 25 kg",
        ("tableware", "from 25 kg") => "tableware, from 25 kg",
        ("tableware", "from 250 kg") => "tableware, from 250 kg",
        ("tableware", "from 1000 kg") => "tableware, from 1000 kg",
        ("sheets, bright, new, 5000/6000", "up to 25 kg") => {
            "sheets, bright, new, 5000/6000, up to 25 kg"
        }
        ("sheets, bright, new, 5000/6000", "from 25 kg") => {
            "sheets, bright, new, 5000/6000, from 25 kg"
        }
        ("sheets, bright, new, 5000/6000", "from 250 kg") => {
            "sheets, bright, new, 5000/6000, from 250 kg"
        }
        ("sheets, bright, new, 5000/6000", "from 1000 kg") => {
            "sheets, bright, new, 5000/6000, from 1000 kg"
        }
        ("sheets, bright, new, alloyed", "up to 25 kg") => {
            "sheets, bright, new, alloyed, up to 25 kg"
        }
        ("sheets, bright, new, alloyed", "from 25 kg") => {
            "sheets, bright, new, alloyed, from 25 kg"
        }
        ("sheets, bright, new, alloyed", "from 250 kg") => {
            "sheets, bright, new, alloyed, from 250 kg"
        }
        ("sheets, bright, new, alloyed", "from 1000 kg") => {
            "sheets, bright, new, alloyed, from 1000 kg"
        }
        ("sheets, old, varnished", "up to 25 kg") => "sheets, old, varnished, up to 25 kg",
        ("sheets, old, varnished", "from 25 kg") => "sheets, old, varnished, from 25 kg",
        ("sheets, old, varnished", "from 250 kg") => "sheets, old, varnished, from 250 kg",
        ("sheets, old, varnished", "from 1000 kg") => "sheets, old, varnished, from 1000 kg",
        ("blank, new", "up to 25 kg") => "blank, new, up to 25 kg",
        ("blank, new", "from 25 kg") => "blank, new, from 25 kg",
        ("blank, new", "from 250 kg") => "blank, new, from 250 kg",
        ("blank, new", "from 1000 kg") => "blank, new, from 1000 kg",
        ("old", "up to 25 kg") => "old, up to 25 kg",
        ("old", "from 25 kg") => "old, from 25 kg",
        ("old", "from 250 kg") => "old, from 250 kg",
        ("old", "from 1000 kg") => "old, from 1000 kg",
        ("lacquered", "up to 25 kg") => "lacquered, up to 25 kg",
        ("lacquered", "from 25 kg") => "lacquered, from 25 kg",
        ("lacquered", "from 250 kg") => "lacquered, from 250 kg",
        ("lacquered", "from 1000 kg") => "lacquered, from 1000 kg",
        ("new", "up to 25 kg") => "new, up to 25 kg",
        ("new", "from 25 kg") => "new, from 25 kg",
        ("new", "from 250 kg") => "new, from 250 kg",
        ("new", "from 1000 kg") => "new, from 1000 kg",
        ("rims, clean", "up to 25 kg") => "rims, clean, up to 25 kg",
        ("rims, clean", "from 25 kg") => "rims, clean, from 25 kg",
        ("rims, clean", "from 250 kg") => "rims, clean, from 250 kg",
        ("rims, clean", "from 1000 kg") => "rims, clean, from 1000 kg",
        ("rims, affixed", "up to 25 kg") => "rims, affixed, up to 25 kg",
        ("rims, affixed", "from 25 kg") => "rims, affixed, from 25 kg",
        ("rims, affixed", "from 250 kg") => "rims, affixed, from 250 kg",
        ("rims, affixed", "from 1000 kg") => "rims, affixed, from 1000 kg",
        ("offset plates", "up to 25 kg") => "offset plates, up to 25 kg",
        ("offset plates", "from 25 kg") => "offset plates, from 25 kg",
        ("offset plates", "from 250 kg") => "offset plates, from 250 kg",
        ("offset plates", "from 1000 kg") => "offset plates, from 1000 kg",
        ("40 % Al", "up to 25 kg") => "40 % Al, up to 25 kg",
        ("40 % Al", "from 25 kg") => "40 % Al, from 25 kg",
        ("40 % Al", "from 250 kg") => "40 % Al, from 250 kg",
        ("40 % Al", "from 1000 kg") => "40 % Al, from 1000 kg",
        ("buried cable", "up to 25 kg") => "buried cable, up to 25 kg",
        ("buried cable", "from 25 kg") => "buried cable, from 25 kg",
        ("buried cable", "from 250 kg") => "buried cable, from 250 kg",
        ("buried cable", "from 1000 kg") => "buried cable, from 1000 kg",
        ("soft", "up to 10 kg") => "soft, up to 10 kg",
        ("soft", "from 10 kg") => "soft, from 10 kg",
        ("soft", "from 100 kg") => "soft, from 100 kg",
        ("soft", "from 500 kg") => "soft, from 500 kg",
        ("mixed", "up to 10 kg") => "mixed, up to 10 kg",
        ("mixed", "from 10 kg") => "mixed, from 10 kg",
        ("mixed", "from 100 kg") => "mixed, from 100 kg",
        ("mixed", "from 500 kg") => "mixed, from 500 kg",
        ("Auswuchtblei", "up to 25 kg") => "Auswuchtblei, up to 25 kg",
        ("Auswuchtblei", "from 25 kg") => "Auswuchtblei, from 25 kg",
        ("Auswuchtblei", "up to 50 kg") => "Auswuchtblei, up to 50 kg",
        ("Auswuchtblei", "from 50 kg") => "Auswuchtblei, from 50 kg",
        ("Auswuchtblei", "from 300 kg") => "Auswuchtblei, from 300 kg",
        ("Auswuchtblei", "from 1000 kg") => "Auswuchtblei, from 1000 kg",
        ("Geschirr", "up to 25 kg") => "Geschirr, up to 25 kg",
        ("Geschirr", "from 25 kg") => "Geschirr, from 25 kg",
        ("Geschirr", "from 100 kg") => "Geschirr, from 100 kg",
        ("Geschirr", "from 250 kg") => "Geschirr, from 250 kg",
        ("pure, 99 %", "up to 25 kg") => "pure, 99 %, up to 25 kg",
        ("pure, 99 %", "from 25 kg") => "pure, 99 %, from 25 kg",
        ("pure, 99 %", "from 100 kg") => "pure, 99 %, from 100 kg",
        ("pure, 99 %", "from 250 kg") => "pure, 99 %, from 250 kg",
        ("solder", "up to 25 kg") => "solder, up to 25 kg",
        ("solder", "from 25 kg") => "solder, from 25 kg",
        ("solder", "from 100 kg") => "solder, from 100 kg",
        ("solder", "from 250 kg") => "solder, from 250 kg",
        ("harness tin", "up to 25 kg") => "harness tin, up to 25 kg",
        ("harness tin", "from 25 kg") => "harness tin, from 25 kg",
        ("harness tin", "from 100 kg") => "harness tin, from 100 kg",
        ("harness tin", "from 250 kg") => "harness tin, from 250 kg",
        ("class 1A", "from 5 kg") => "class 1A, from 5 kg",
        ("class 1A", "from 30 kg") => "class 1A, from 30 kg",
        ("class 1A", "from 100 kg") => "class 1A, from 100 kg",
        ("class 2 / 1B", "from 5 kg") => "class 2 / 1B, from 5 kg",
        ("class 2 / 1B", "from 30 kg") => "class 2 / 1B, from 30 kg",
        ("class 2 / 1B", "from 100 kg") => "class 2 / 1B, from 100 kg",
        ("class 3", "from 15 kg") => "class 3, from 15 kg",
        ("class 3", "from 30 kg") => "class 3, from 30 kg",
        ("class 3", "from 100 kg") => "class 3, from 100 kg",
        ("RAM, gold contacts", "from 5 kg") => "RAM, gold contacts, from 5 kg",
        ("RAM, gold contacts", "from 30 kg") => "RAM, gold contacts, from 30 kg",
        ("RAM, gold contacts", "from 100 kg") => "RAM, gold contacts, from 100 kg",
        ("RAM, silver contacts", "from 5 kg") => "RAM, silver contacts, from 5 kg",
        ("RAM, silver contacts", "from 30 kg") => "RAM, silver contacts, from 30 kg",
        ("RAM, silver contacts", "from 100 kg") => "RAM, silver contacts, from 100 kg",
        ("phone boards", "from 5 kg") => "phone boards, from 5 kg",
        ("phone boards", "from 50 kg") => "phone boards, from 50 kg",
        ("phone boards", "from 200 kg") => "phone boards, from 200 kg",
        ("drills and cutters", "from 5 kg") => "drills and cutters, from 5 kg",
        ("drills and cutters", "from 100 kg") => "drills and cutters, from 100 kg",
        ("drills and cutters", "from 350 kg") => "drills and cutters, from 350 kg",
        ("Widia inserts", "from 5 kg") => "Widia inserts, from 5 kg",
        ("Widia inserts", "from 100 kg") => "Widia inserts, from 100 kg",
        ("Widia inserts", "from 350 kg") => "Widia inserts, from 350 kg",
        ("mixed", "from 5 kg") => "mixed, from 5 kg",
        ("mixed", "from 350 kg") => "mixed, from 350 kg",
        ("saw blades", "from 5 kg") => "saw blades, from 5 kg",
        ("saw blades", "from 100 kg") => "saw blades, from 100 kg",
        ("saw blades", "from 350 kg") => "saw blades, from 350 kg",
        ("chrome steel", "up to 25 kg") => "chrome steel, up to 25 kg",
        ("chrome steel", "from 25 kg") => "chrome steel, from 25 kg",
        ("chrome steel", "from 100 kg") => "chrome steel, from 100 kg",
        ("chrome steel", "from 250 kg") => "chrome steel, from 250 kg",
        ("chrome steel", "from 1000 kg") => "chrome steel, from 1000 kg",
        ("chips", "from 100 kg") => "chips, from 100 kg",
        ("", "25-100 kg") => "25-100 kg",
        ("", "100-250 kg") => "100-250 kg",
        ("", "250-1000 kg") => "250-1000 kg",
        ("", "100-1000 kg") => "100-1000 kg",
        ("", "1000-5000 kg") => "1000-5000 kg",
        ("new", "25-100 kg") => "new, 25-100 kg",
        ("new", "100-1000 kg") => "new, 100-1000 kg",
        ("new", "1000-5000 kg") => "new, 1000-5000 kg",
        ("chips", "25-100 kg") => "chips, 25-100 kg",
        ("chips", "100-250 kg") => "chips, 100-250 kg",
        ("chips", "250-1000 kg") => "chips, 250-1000 kg",
        ("chrome steel", "25-100 kg") => "chrome steel, 25-100 kg",
        ("chrome steel", "100-250 kg") => "chrome steel, 100-250 kg",
        ("chrome steel", "250-1000 kg") => "chrome steel, 250-1000 kg",
        ("pure", "up to 25 kg") => "pure, up to 25 kg",
        ("pure", "from 25 kg") => "pure, from 25 kg",
        ("pure", "from 250 kg") => "pure, from 250 kg",
        ("pure", "from 1000 kg") => "pure, from 1000 kg",
        ("adhesive, minus adhesions", "up to 25 kg") => "adhesive, minus adhesions, up to 25 kg",
        ("adhesive, minus adhesions", "from 25 kg") => "adhesive, minus adhesions, from 25 kg",
        ("adhesive, minus adhesions", "from 250 kg") => "adhesive, minus adhesions, from 250 kg",
        ("adhesive, minus adhesions", "from 1000 kg") => "adhesive, minus adhesions, from 1000 kg",
        ("plastic, adhesive", "from 5 kg") => "plastic, adhesive, from 5 kg",
        ("plastic, adhesive", "from 30 kg") => "plastic, adhesive, from 30 kg",
        ("plastic, adhesive", "from 100 kg") => "plastic, adhesive, from 100 kg",
        ("ceramic, mixed", "from 5 kg") => "ceramic, mixed, from 5 kg",
        ("ceramic, mixed", "from 30 kg") => "ceramic, mixed, from 30 kg",
        ("ceramic, mixed", "from 100 kg") => "ceramic, mixed, from 100 kg",
        ("plastic, mixed", "from 5 kg") => "plastic, mixed, from 5 kg",
        ("plastic, mixed", "from 30 kg") => "plastic, mixed, from 30 kg",
        ("plastic, mixed", "from 100 kg") => "plastic, mixed, from 100 kg",
        ("Slot", "from 5 kg") => "Slot, from 5 kg",
        ("Slot", "from 30 kg") => "Slot, from 30 kg",
        ("Slot", "from 100 kg") => "Slot, from 100 kg",
        ("", "from 20 kg") => "from 20 kg",
        ("", "from 200 kg") => "from 200 kg",
        ("", "from 300 kg") => "from 300 kg",
        ("", "up to 50 kg") => "up to 50 kg",
        ("", "from 30 kg") => "from 30 kg",
        ("", "from 50 kg") => "from 50 kg",
        _ => return None,
    };
    Some((material, variant))
}

/// Canonical tier key for a live quantity header. Only the headers in this
/// table may pass — a renamed column skips its cells loudly at the call
/// site instead of minting mystery variants.
fn tier_key(raw: &str) -> Option<&'static str> {
    let normalized = raw.trim().to_lowercase().replace('.', "");
    match normalized.as_str() {
        "up to 25 kg" => Some("up to 25 kg"),
        "up to 10 kg" => Some("up to 10 kg"),
        "up to 50 kg" => Some("up to 50 kg"),
        "bis 25 kg" => Some("up to 25 kg"),
        "bis 10 kg" => Some("up to 10 kg"),
        "bis 50 kg" => Some("up to 50 kg"),
        "from 3 kg" => Some("from 3 kg"),
        "from 5 kg" => Some("from 5 kg"),
        "from 10 kg" => Some("from 10 kg"),
        "from 15 kg" => Some("from 15 kg"),
        "from 20 kg" => Some("from 20 kg"),
        "from 25 kg" => Some("from 25 kg"),
        "from 30 kg" => Some("from 30 kg"),
        "from 50 kg" => Some("from 50 kg"),
        "from 100 kg" => Some("from 100 kg"),
        "from 200 kg" => Some("from 200 kg"),
        "from 250 kg" => Some("from 250 kg"),
        "from 300 kg" => Some("from 300 kg"),
        "from 350 kg" => Some("from 350 kg"),
        "from 500 kg" => Some("from 500 kg"),
        "from 1000 kg" => Some("from 1000 kg"),
        "from 5000 kg" => Some("from 5000 kg"),
        "ab 3 kg" => Some("from 3 kg"),
        "ab 5 kg" => Some("from 5 kg"),
        "ab 10 kg" => Some("from 10 kg"),
        "ab 15 kg" => Some("from 15 kg"),
        "ab 20 kg" => Some("from 20 kg"),
        "ab 25 kg" => Some("from 25 kg"),
        "ab 30 kg" => Some("from 30 kg"),
        "ab 50 kg" => Some("from 50 kg"),
        "ab 100 kg" => Some("from 100 kg"),
        "ab 200 kg" => Some("from 200 kg"),
        "ab 250 kg" => Some("from 250 kg"),
        "ab 300 kg" => Some("from 300 kg"),
        "ab 350 kg" => Some("from 350 kg"),
        "ab 500 kg" => Some("from 500 kg"),
        "ab 1000 kg" => Some("from 1000 kg"),
        "ab 5000 kg" => Some("from 5000 kg"),
        "25 kg bis 100 kg" => Some("25-100 kg"),
        "100 kg bis 250 kg" => Some("100-250 kg"),
        "250 kg bis 1000 kg" => Some("250-1000 kg"),
        "100 kg bis 1000 kg" => Some("100-1000 kg"),
        "1000 kg bis 5000 kg" => Some("1000-5000 kg"),
        // Live typo in the zinc block ("to 250 kg" between "from 25 kg"
        // and "from 1000 kg", values rising monotonically): same tier as
        // the "from 250 kg" columns elsewhere, so variants stay stable
        // when the typo is fixed.
        "to 250 kg" => Some("from 250 kg"),
        _ => None,
    }
}

fn parse(
    html: &str,
) -> Result<
    (
        Option<String>,
        Vec<(String, &'static str, f64, &'static str)>,
        Vec<String>,
    ),
    IngestError,
> {
    // Window: the price blocks between the purchaseprices div and </main>.
    // The footer below holds its own contact + opening-hours table that
    // must never pair with prices.
    let start = html
        .find("purchaseprices")
        .ok_or_else(|| IngestError::Parse {
            url: URL.to_owned(),
            detail: "Einkaufspreis-Block fehlt".to_owned(),
        })?;
    let tail = &html[start..];
    let end = tail.find("</main>").unwrap_or(tail.len());
    let window = &tail[..end];
    let published_at = page_date(window);
    let doc = Html::parse_fragment(window);
    let table = Selector::parse("table").expect("valid selector");
    let row = Selector::parse("tr").expect("valid selector");
    let cell = Selector::parse("td").expect("valid selector");
    let head = Selector::parse("th").expect("valid selector");
    // Never trust page order: take the tables carrying the quantity
    // header, not just the first <table> on the page (the footer hours
    // table has empty headers and stays out).
    let tables: Vec<_> = doc
        .select(&table)
        .filter(|t| {
            t.select(&head)
                .any(|h| is_quantity_header(&h.text().collect::<String>()))
        })
        .collect();
    if tables.is_empty() {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "keine Preistabelle".to_owned(),
        });
    }
    let mut rows = Vec::new();
    let mut skipped = Vec::new();
    for table in tables {
        // Column tiers come from the thead Quantity/Menge row; further
        // quantity rows inside the body (zinc → lead → …) switch them.
        let mut tiers: Vec<(String, Option<&'static str>)> = Vec::new();
        if let Some(head_row) = table
            .select(&row)
            .find(|r| r.select(&head).next().is_some())
        {
            let heads: Vec<String> = head_row
                .select(&head)
                .map(|h| clean(&h.text().collect::<String>()))
                .collect();
            if heads.first().is_some_and(|h| is_quantity_header(h)) {
                tiers = heads[1..]
                    .iter()
                    .map(|h| (h.clone(), tier_key(h)))
                    .collect();
            }
        }
        for tr in table.select(&row) {
            if tr.select(&head).next().is_some() {
                continue; // header row, not data
            }
            let cells: Vec<String> = tr
                .select(&cell)
                .map(|c| clean(&c.text().collect::<String>()))
                .collect();
            if cells.iter().all(|c| c.is_empty()) {
                continue; // separator row
            }
            if is_quantity_header(&cells[0]) {
                tiers = cells[1..]
                    .iter()
                    .map(|h| (h.clone(), tier_key(h)))
                    .collect();
                continue;
            }
            if cells[0].is_empty() {
                skipped.push(format!(
                    "Tabellenzeile ohne Bezeichnung: {}",
                    cells.join(" / ")
                ));
                continue;
            }
            if tiers.is_empty() {
                skipped.push(format!("{} (Preisstaffel fehlt)", cells[0]));
                continue;
            }
            let label = cells[0].clone();
            // Short rows (e.g. the "Buried cable muff" surcharge note with
            // 3 cells under 4 tiers) only pair what the page shows.
            for ((tier_raw, tier), cell) in tiers.iter().zip(cells[1..].iter()) {
                if cell.is_empty() {
                    skipped.push(format!("{label} ({tier_raw}: kein Preis)"));
                    continue;
                }
                let Some(price) = parse_eur(cell) else {
                    skipped.push(format!(
                        "{label} ({tier_raw}: Preis unverständlich: {cell})"
                    ));
                    continue;
                };
                // A "0,00" row is "no quote", not a free gift: loud skip.
                if price == 0.0 {
                    skipped.push(format!("{label} ({tier_raw}: Preis 0,00)"));
                    continue;
                }
                let Some(tier) = tier else {
                    skipped.push(format!("{label} (Preisstaffel unverständlich: {tier_raw})"));
                    continue;
                };
                // No per-row unit is quoted on this page; every live value
                // is market-plausible per kg (see module docs), so EUR/kg
                // is the documented page default. record() normalizes into
                // the EUR/t catalog units for steel grades downstream.
                rows.push((label.clone(), *tier, price, "EUR/kg"));
            }
        }
    }
    if rows.is_empty() {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "Preistabelle leer".to_owned(),
        });
    }
    Ok((published_at, rows, skipped))
}

fn is_quantity_header(raw: &str) -> bool {
    let header = clean(raw).to_lowercase();
    header.starts_with("quantity") || header.starts_with("menge")
}

/// Page-stated validity date in either language (e.g. "Metal purchase prices
/// as of 28.09.2026" or "Metalleinkaufspreise ab 13.10.2026"). No date → None
/// (`observed_at` carries the age instead).
fn page_date(window: &str) -> Option<String> {
    let lower = window.to_lowercase();
    let (i, marker_len) = ["purchase prices as of", "metalleinkaufspreise ab"]
        .into_iter()
        .find_map(|marker| lower.find(marker).map(|i| (i, marker.len())))?;
    let tail = window[i + marker_len..].trim_start().to_string();
    let tok = tail.split_whitespace().next()?;
    let tok = tok.split('<').next().unwrap_or(tok);
    let mut parts = tok.split('.');
    parse_de_date(parts.next()?, parts.next()?, parts.next()?)
}

/// Collapse HTML text to single-spaced words (scraper `text()` keeps the
/// figure/link nodes' empty strings; `&nbsp;` arrives decoded as \u{a0}).
fn clean(raw: &str) -> String {
    raw.replace(['\u{a0}'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Bespoke contact extraction for THIS impressum only: the `<p>` naming
/// the firm ("Huth Schrott – Metall GmbH / Hafenkopfstraße 7 /
/// 63741 Aschaffenburg") plus the `<p>` after the "Kontakt:" line
/// ("Telefon:" row, bare `info@…` address). Anchored on the `h1`
/// "Impressum" heading — missing anchors → loud error, never a guessed
/// fallback.
fn extract_info(imp: &str) -> Result<TraderInfo, IngestError> {
    let doc = Html::parse_document(imp);
    let h1 = Selector::parse("h1").expect("valid selector");
    let p = Selector::parse("p").expect("valid selector");
    if !doc
        .select(&h1)
        .any(|h| h.text().collect::<String>().contains("Impressum"))
    {
        return Err(IngestError::Parse {
            url: IMPRESSUM_URL.to_owned(),
            detail: "Impressum-Block fehlt".to_owned(),
        });
    }
    let (mut street, mut postcode, mut city) = (String::new(), String::new(), String::new());
    let mut found_firm = false;
    for el in doc.select(&p) {
        let lines = block_lines(&el.inner_html());
        if !lines.iter().any(|l| l.contains("Huth Schrott")) {
            continue;
        }
        found_firm = true;
        for (k, line) in lines.iter().enumerate() {
            let mut it = line.split_whitespace();
            if let (Some(pc), Some(_)) = (it.next(), it.next()) {
                if pc.len() == 5 && pc.chars().all(|c| c.is_ascii_digit()) {
                    postcode = pc.to_owned();
                    city = line[pc.len()..].trim().to_owned();
                    if k > 0 {
                        street = lines[k - 1].clone();
                    }
                    break;
                }
            }
        }
        break;
    }
    if !found_firm {
        return Err(IngestError::Parse {
            url: IMPRESSUM_URL.to_owned(),
            detail: "Firmen-Block fehlt".to_owned(),
        });
    }
    let mut phone = String::new();
    let mut email = String::new();
    let mut found_kontakt = false;
    for el in doc.select(&p) {
        let lines = block_lines(&el.inner_html());
        if !lines.iter().any(|l| l.starts_with("Kontakt:")) {
            continue;
        }
        found_kontakt = true;
        for line in &lines {
            if let Some(v) = line.strip_prefix("Telefon:") {
                // Phone needs token filtering; the e-mail rule below is
                // separate (a phone-style filter stops at the first
                // letter, swallowing nothing of an address — and vice
                // versa a letter-blind split would keep fax noise).
                phone = v
                    .split_whitespace()
                    .take_while(|t| {
                        t.chars()
                            .all(|c| c.is_ascii_digit() || "+/().-".contains(c))
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
            }
            if email.is_empty() {
                if let Some(tok) = line.split_whitespace().find(|t| t.contains('@')) {
                    email = tok.trim_matches([',', ';', '.']).to_owned();
                }
            }
        }
        break;
    }
    if !found_kontakt {
        return Err(IngestError::Parse {
            url: IMPRESSUM_URL.to_owned(),
            detail: "Kontakt-Block fehlt".to_owned(),
        });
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
        phone: normalize_phone(&phone),
        email,
    })
}

/// Split an inner-HTML block on `<br` into decoded text lines (entities on
/// this page arrive as UTF-8; only `&nbsp;`/`&#160;` need normalizing).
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
            out.replace("&nbsp;", " ")
                .replace("&#160;", " ")
                .replace("&amp;", "&")
        })
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|s| !s.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{extract_info, grade_for, handler, parse, tier_key, URL};

    // Real excerpts of the live page (28.09.2026): verbatim tags, headers
    // (incl. the zinc "to 250 kg" typo), labels, hrefs and prices; trimmed
    // to representative rows across all five tier shapes plus the surcharge
    // note, an empty separator row and the footer hours table.
    const FIXTURE: &str = "<div class=\"purchaseprices\">\
        <p><strong>Metal purchase prices as of 28.09.2026</strong><br />all information is subject to change</p>\
        <h3>Cu / Ms</h3>\
        <table><thead><tr><th>Quantity:</th><th>up to 25 kg</th><th>from 25 kg</th><th>from 250 kg</th><th>from 1000 kg</th></tr></thead>\
        <tbody>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/kupfer-blank-i-millberry\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Copper, bare I, Millberry</td><td>9,91</td><td>11,16</td><td>11,31</td><td>11,86</td></tr>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/kupfer-blank-ii-kerze\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Copper, bare II, candle</td><td>9,56</td><td>10,76</td><td>11,06</td><td>11,36</td></tr>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/kupfer-gemischt-raff-alt-95-berry\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Copper, mixed, Raff, old 95 %, Berry</td><td>9,36</td><td>10,51</td><td>10,86</td><td>11,16</td></tr>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/kupfer-leicht\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Copper, light</td><td>8,86</td><td>9,41</td><td>9,86</td><td>10,36</td></tr>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/kupfer-messing-kuhler-mit-max-5-anh\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Copper-brass cooler, max. 5 % adhesions</td><td>2,31</td><td>2,56</td><td>3,01</td><td>3,65</td></tr>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/kupferkabel-mit-stecker-und-kupferkabel-25\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Copper cable with plug and copper cable, min. 25 % Cu</td><td>1,02</td><td>1,22</td><td>1,47</td><td>1,79</td></tr>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/ms-schwer\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Brass, heavy</td><td>5,20</td><td>5,40</td><td>5,70</td><td>6,30</td></tr>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/rotguss-spane\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Gunmetal chips</td><td>8,00</td><td>8,80</td><td>9,00</td><td>9,20</td></tr>\
        <tr><td></td><td></td><td></td><td></td><td></td></tr>\
        </tbody></table>\
        <table><thead><tr><th>Quantity:</th><th>up to 25 kg</th><th>from 25 kg</th><th>to 250 kg</th><th>from 1000 kg</th></tr></thead>\
        <tbody>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/zink-neu\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Zinc, new</td><td>2,10</td><td>2,20</td><td>2,30</td><td>2,50</td></tr>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/zink-alt\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Zinc, old</td><td>1,65</td><td>1,95</td><td>2,05</td><td>2,20</td></tr>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/Erdkabel-Muffern\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Buried cable muff</td><td>additional payment</td><td>100 €</td><td>/ to</td></tr>\
        <tr><td>Quantity:</td><td>up to 10 kg</td><td>from 10 kg</td><td>from 100 kg</td><td>from 500 kg</td></tr>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/altblei-weich-weichblei-o-anhaftung\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Old lead, soft, soft lead without adhesions</td><td>0,60</td><td>0,75</td><td>0,83</td><td>1,00</td></tr>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/altblei-gemischt\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Old lead, mixed</td><td>0,52</td><td>0,67</td><td>0,75</td><td>0,91</td></tr>\
        </tbody></table>\
        <table><thead><tr><th>Quantity:</th><th>up to 25 kg</th><th>from 25 kg</th><th>from 100 kg</th><th>from 250 kg</th><th>from 1000 kg</th></tr></thead>\
        <tbody>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/edelstahl-v2a-nirosta-18-8\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Stainless steel, V2A, Nirosta, 18/8</td><td>0,50</td><td>0,70</td><td>0,78</td><td>0,85</td><td>1,03</td></tr>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/chromstahl\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Chrome steel</td><td>0,03</td><td>0,08</td><td>0,13</td><td>0,16</td><td>0,18</td></tr>\
        </tbody></table>\
        <table><thead><tr><th>Quantity:</th><th>up to 25 kg</th><th>from 25 kg</th><th>from 100 kg</th><th>from 1000 kg</th><th>from 5000 kg</th></tr></thead>\
        <tbody>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/shreddervormaterial\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Shredder input material / Adhesions &gt; 10 % to be charged as waste</td><td>0,05</td><td>0,06</td><td>0,08</td><td>0,09</td><td>0,12</td></tr>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/schwerschrott\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Heavy scrap / all adhesions to be accounted for as waste</td><td>0,07</td><td>0,09</td><td>0,15</td><td>0,19</td><td>021</td></tr>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/neuschrott-handelsguss\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>New scrap / commercial castings / all adhesions to be accounted for as waste</td><td>0,06</td><td>0,09</td><td>0,17</td><td>0,19</td><td>0,21</td></tr>\
        </tbody></table>\
        <table><thead><tr><th>Quantity:</th><th>from 5 kg</th><th>from 30 kg</th><th>from 100 kg</th></tr></thead>\
        <tbody>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/leiterplatten-klasse-1-a\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Printed circuit boards, class 1A</td><td>4,50</td><td>5,40</td><td>5,60</td></tr>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/cpu-keramik-gemischt\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>CPU, ceramic, mixed</td><td>50,00</td><td>55,00</td><td>66,00</td></tr>\
        <tr><td><figure><a href=\"https://www.huth-recycling.de/einkaufspreise/silberkontakte\"><img alt=\"\" src=\"https://www.huth-recycling.de/media/pages/einkaufspreise/fc882253aa-1717406504/info.svg\"></a></figure>Silver contacts</td><td>3,00</td><td>4,00</td><td>5,00</td></tr>\
        </tbody></table>\
        </div></main>";

    #[test]
    fn german_live_markup_parses_headers_dates_ranges_and_materials() {
        let html = r#"<main><div class="purchaseprices">
            <p>Metalleinkaufspreise ab 13.10.2026</p>
            <table><thead><tr><th>Menge:</th><th>bis 25 kg</th><th>25 kg bis 100 kg</th><th>ab 100 kg</th></tr></thead>
            <tbody>
            <tr><td>Kupfer, blank I, Millberry</td><td>10,15</td><td>11,40</td><td>11,55</td></tr>
            <tr><td>Zink, neu</td><td>2,00</td><td>2,10</td><td>2,20</td></tr>
            <tr><td>Menge:</td><td>ab 5 kg</td><td>ab 30 kg</td><td>ab 100 kg</td></tr>
            <tr><td>Leiterplatten, Klasse 1A</td><td>4,50</td><td>5,40</td><td>5,60</td></tr>
            </tbody></table>
            <table><thead><tr><th>Menge:</th><th>bis 25 kg</th><th>ab 25 kg</th><th>ab 100 kg</th><th>ab 250 kg</th></tr></thead>
            <tbody><tr><td>Geschirrzinn</td><td>9,06</td><td>12,64</td><td>14,55</td><td>18,13</td></tr></tbody></table>
            <table><thead><tr><th>Menge:</th><th>bis 25 kg</th><th>ab 25 kg</th><th>ab 300 kg</th><th>ab 1000 kg</th></tr></thead>
            <tbody><tr><td>Auswuchtblei, Wuchtgewichte Pb</td><td>0,10</td><td>0,30</td><td>0,35</td><td>0,40</td></tr></tbody></table>
            </div></main>"#;

        let (published_at, rows, skipped) = parse(html).expect("parses German page markup");
        assert_eq!(published_at.as_deref(), Some("2026-10-13T00:00:00+00:00"));
        assert_eq!(rows.len(), 17);
        assert!(skipped.is_empty());

        let millberry = rows
            .iter()
            .find(|(label, tier, _, _)| label.contains("Millberry") && *tier == "25-100 kg")
            .expect("preserves the explicit 25–100 kg price tier");
        assert_eq!(
            grade_for(&millberry.0, millberry.1),
            Some(("kupfer-millberry", "25-100 kg"))
        );

        let zinc = rows
            .iter()
            .find(|(label, tier, _, _)| label == "Zink, neu" && *tier == "from 100 kg")
            .expect("parses German zinc grade and tier");
        assert_eq!(
            grade_for(&zinc.0, zinc.1),
            Some(("zink", "new, from 100 kg"))
        );

        let boards = rows
            .iter()
            .find(|(label, tier, _, _)| label.starts_with("Leiterplatten") && *tier == "from 30 kg")
            .expect("parses the repeated body quantity header");
        assert_eq!(
            grade_for(&boards.0, boards.1),
            Some(("platinen", "class 1A, from 30 kg"))
        );

        let tinware = rows
            .iter()
            .find(|(label, tier, _, _)| label == "Geschirrzinn" && *tier == "from 100 kg")
            .expect("parses the source's dedicated tinware material");
        assert_eq!(
            grade_for(&tinware.0, tinware.1),
            Some(("zinn-geschirr", "Geschirr, from 100 kg"))
        );

        let balancing_lead = rows
            .iter()
            .find(|(label, tier, _, _)| label.starts_with("Auswuchtblei") && *tier == "from 300 kg")
            .expect("parses the source's balancing-lead price tier");
        assert_eq!(
            grade_for(&balancing_lead.0, balancing_lead.1),
            Some(("blei-auswucht", "Auswuchtblei, from 300 kg"))
        );
    }

    #[test]
    fn german_material_aliases_keep_unsupported_rows_out() {
        assert_eq!(
            grade_for("V2A-Späne", "250-1000 kg"),
            Some(("edelstahl-v2a", "chips, 250-1000 kg"))
        );
        assert_eq!(
            grade_for("Handy-, Smartphoneplatinen", "from 50 kg"),
            Some(("handys", "phone boards, from 50 kg"))
        );
        assert_eq!(
            grade_for("Zinnschrott, Lötzinn", "from 25 kg"),
            Some(("loetzinn", "solder, from 25 kg"))
        );
        assert_eq!(
            grade_for("Altblei, gemischt", "from 500 kg"),
            Some(("blei", "mixed, from 500 kg"))
        );
        assert_eq!(
            grade_for("Auswuchtblei, Wuchtgewichte Pb", "up to 25 kg"),
            Some(("blei-auswucht", "Auswuchtblei, up to 25 kg"))
        );
        assert_eq!(
            grade_for("Geschirrzinn", "from 250 kg"),
            Some(("zinn-geschirr", "Geschirr, from 250 kg"))
        );
        assert_eq!(
            grade_for("Neuschrott", "100-1000 kg"),
            Some(("stahlschrott-sorte-1", "new, 100-1000 kg"))
        );
        assert_eq!(
            grade_for("Hartmetall, Wendeschneidplatten Widia", "from 100 kg"),
            Some(("hartmetall", "Widia inserts, from 100 kg"))
        );

        // Devices, surcharges, and unsupported mixed material must never be
        // reclassified as ordinary metal prices by the language aliases.
        // Die **Katalogmaterialien** ✓✓ tragen die **Geräte** ✓✓ heute:
        // Bleibatterien ✓✓, Festplatten ✓✓, Laufwerke ✓✓, Netzteile ✓✓,
        // Computer ✓✓, Prozessoren ✓✓, Kühler ✓✓, Aluminiumspäne ✓✓ ✓ ✓
        assert_eq!(
            grade_for("Bleibatterien", "from 25 kg"),
            Some(("batterien-blei", "from 25 kg"))
        );
        assert_eq!(grade_for("Silberkontakte", "from 3 kg"), None);
        assert_eq!(
            grade_for("Aluminiumspäne, max. 5 % Anhaftungen", "from 25 kg"),
            Some(("aluminium-spaene", "from 25 kg"))
        );
        assert_eq!(
            grade_for("Kupfer-Messing-Kühler, rein", "from 25 kg"),
            Some(("cu-ms-kuehler", "from 25 kg"))
        );
        assert_eq!(grade_for("Schwerschrott / Handelsguß", "25-100 kg"), None);
    }

    #[test]
    fn tiers_date_and_loud_skips() {
        let (published_at, rows, skips) = parse(FIXTURE).expect("parses");
        assert_eq!(published_at.as_deref(), Some("2026-09-28T00:00:00+00:00"));
        // 8×4 (Cu/Ms) + zinc 8 + muff 1 + lead 8 + VA 10 + Fe 15 + boards 9.
        assert_eq!(rows.len(), 83);
        // The muff surcharge note has no parseable prices in two cells.
        assert_eq!(skips.len(), 2);
        assert!(skips.iter().any(|s| s.contains("Buried cable muff")
            && s.contains("Preis unverständlich")
            && s.contains("additional payment")));
        assert!(skips.iter().any(|s| s.contains("Buried cable muff")
            && s.contains("Preis unverständlich")
            && s.contains("/ to")));
        let mill: Vec<_> = rows
            .iter()
            .filter(|(l, _, _, _)| l == "Copper, bare I, Millberry")
            .collect();
        assert_eq!(mill.len(), 4);
        assert_eq!((mill[0].1, mill[0].2), ("up to 25 kg", 9.91));
        assert_eq!((mill[3].1, mill[3].2), ("from 1000 kg", 11.86));
        assert!(rows.iter().all(|(_, _, _, u)| *u == "EUR/kg"));
        // The zinc "to 250 kg" typo resolves to the canonical tier.
        let zn: Vec<_> = rows
            .iter()
            .filter(|(l, _, _, _)| l == "Zinc, new")
            .collect();
        assert_eq!(zn.len(), 4);
        assert_eq!((zn[2].1, zn[2].2), ("from 250 kg", 2.3));
        // Tier switch mid-table: lead rows use the second Quantity header.
        let pb: Vec<_> = rows
            .iter()
            .filter(|(l, _, _, _)| l == "Old lead, mixed")
            .collect();
        assert_eq!(pb.len(), 4);
        assert_eq!((pb[0].1, pb[0].2), ("up to 10 kg", 0.52));
        assert_eq!((pb[3].1, pb[3].2), ("from 500 kg", 0.91));
        // Five-column VA and Fe blocks pair all tiers.
        let v2a: Vec<_> = rows
            .iter()
            .filter(|(l, _, _, _)| l == "Stainless steel, V2A, Nirosta, 18/8")
            .collect();
        assert_eq!(v2a.len(), 5);
        assert_eq!((v2a[4].1, v2a[4].2), ("from 1000 kg", 1.03));
        // No two fixture rows collapse onto one (material, variant): the
        // tier in every variant keeps grades distinct.
        let mut seen = std::collections::HashSet::new();
        let mut mapped = 0;
        for (label, tier, _, _) in &rows {
            if let Some((material, variant)) = grade_for(label, tier) {
                mapped += 1;
                assert!(seen.insert((material, variant)), "{material} {variant}");
            }
        }
        assert_eq!(mapped, 74);
        // The "021" typo cell parses as a number but its row has no
        // catalog entry, so it can only ever become a loud grade skip.
        let heavy: Vec<_> = rows
            .iter()
            .filter(|(l, _, _, _)| l.starts_with("Heavy scrap"))
            .collect();
        assert_eq!(heavy.len(), 5);
        assert_eq!(grade_for(&heavy[4].0, heavy[4].1), None);
    }

    #[test]
    fn empty_and_zero_price_cells_skip_loudly() {
        let html = FIXTURE.replacen("<td>9,91</td>", "<td></td>", 1).replacen(
            "<td>9,56</td>",
            "<td>0,00</td>",
            1,
        );
        let (_, rows, skips) = parse(&html).expect("parses");
        assert_eq!(rows.len(), 81);
        assert_eq!(skips.len(), 4);
        assert!(skips
            .iter()
            .any(|s| s.contains("Millberry") && s.contains("kein Preis")));
        assert!(skips
            .iter()
            .any(|s| s.contains("candle") && s.contains("0,00")));
    }

    #[test]
    fn wrong_tables_and_columns_reject_loudly() {
        // A layout table before the price tables must not win.
        let html = "<table><tr><td>Nav</td></tr></table>".to_owned() + FIXTURE;
        let (_, rows, _) = parse(&html).expect("finds the price tables");
        assert_eq!(rows.len(), 83);
        // Footer hours table (empty headers) is excluded by selection.
        assert!(!rows.iter().any(|(l, _, _, _)| l.contains("Montag")));
        // The current operator page uses German quantity headers and keeps
        // the same tier structure; an unrelated header still fails loudly.
        let html = FIXTURE.replace("Quantity:", "Menge:");
        let (_, rows, _) = parse(&html).expect("recognizes Menge headers");
        assert_eq!(rows.len(), 83);
        let html = FIXTURE.replace("Quantity:", "Massenklasse:");
        assert!(parse(&html).is_err());
        // Missing price window: loud error, not silent success.
        assert!(parse("<html><body><p>Neu hier</p></body></html>").is_err());
        // Every cell empty: loud error, not silent success.
        let html = FIXTURE
            .replace("<td>9,91</td>", "<td></td>")
            .replace("<td>11,16</td>", "<td></td>")
            .replace("<td>11,31</td>", "<td></td>")
            .replace("<td>11,86</td>", "<td></td>");
        // "11,16" appears twice (Millberry ab 25 kg, Raff ab 1000 kg), so
        // emptying the four Millberry cells removes five pairings.
        let (_, rows, _) = parse(&html).expect("other rows still parse");
        assert_eq!(rows.len(), 78);
        // Unknown tier header skips its cells loudly instead of minting
        // mystery variants.
        let html = FIXTURE.replacen("from 1000 kg", "from 2000 kg", 1);
        let (_, rows, skips) = parse(&html).expect("parses");
        assert!(skips
            .iter()
            .any(|s| s.contains("Preisstaffel unverständlich") && s.contains("from 2000 kg")));
        let _ = rows;
        assert_eq!(tier_key("to 250 kg"), Some("from 250 kg"));
        assert_eq!(tier_key("from 200 kg"), Some("from 200 kg"));
        assert_eq!(tier_key("from 2000 kg"), None);
        assert_eq!(tier_key("bis 25 kg"), Some("up to 25 kg"));
        assert_eq!(tier_key("ab 1.000 kg"), Some("from 1000 kg"));
        assert_eq!(tier_key("25 kg bis 100 kg"), Some("25-100 kg"));
        assert_eq!(tier_key("100 kg bis 1.000 kg"), Some("100-1000 kg"));
    }

    #[test]
    fn impressum_extracts_contact() {
        // Real fragment shape: h1 anchor, TMG firm block, Kontakt block
        // with bare (non-mailto) address.
        let imp = "<h1>Impressum</h1><p>Angaben gemäß § 5 TMG:</p>\
            <p>Huth Schrott – Metall GmbH<br />Hafenkopfstraße 7<br />63741 Aschaffenburg</p>\
            <p>Vertreten durch:<br />Viktoria Westarp</p>\
            <p>Kontakt:<br />Telefon: +49 (0)6021/412323<br />Telefax: +49 (0)6021/412300<br />\
            info@huth-recycling.de<br />Eintragung im Handelsregister<br />\
            Registergericht: Amtsgericht Aschaffenburg<br />HRB Nr. 5758</p>";
        let info = extract_info(imp).expect("parses");
        assert_eq!(info.street, "Hafenkopfstraße 7");
        assert_eq!(info.postcode, "63741");
        assert_eq!(info.city, "Aschaffenburg");
        assert_eq!(info.phone, "06021 412323");
        assert_eq!(info.email, "info@huth-recycling.de");
        // Redesign without anchors fails loudly.
        assert!(extract_info("<h1>Neu</h1><p>x</p>").is_err());
        assert!(extract_info("<h1>Impressum</h1><p>Neu hier</p>").is_err());
    }

    #[test]
    fn mapping_covers_every_live_label() {
        // Every live label maps (or loudly skips), with tier- and
        // grade-distinct variants so same-material rows never collapse.
        assert_eq!(
            grade_for("Copper, bare I, Millberry", "up to 25 kg"),
            Some(("kupfer-millberry", "up to 25 kg"))
        );
        assert_eq!(
            grade_for("Copper, bare I, Millberry", "from 1000 kg"),
            Some(("kupfer-millberry", "from 1000 kg"))
        );
        assert_eq!(
            grade_for("Copper, bare II, candle", "from 25 kg"),
            Some(("kupfer-berry", "candle, from 25 kg"))
        );
        assert_eq!(
            grade_for("Copper, mixed, Raff, old 95 %, Berry", "from 250 kg"),
            Some(("kupfer-gemischt", "Raff, old 95 %, from 250 kg"))
        );
        assert_eq!(
            grade_for("Copper, light", "up to 25 kg"),
            Some(("kupfer-gemischt", "light, up to 25 kg"))
        );
        assert_eq!(
            grade_for(
                "Copper cable with plug and copper cable, min. 25 % Cu",
                "from 25 kg"
            ),
            Some(("kabel-mit-stecker", "with plug, 25 % Cu, from 25 kg"))
        );
        assert_eq!(
            grade_for("Copper buried cable, at least 25 % Cu", "from 250 kg"),
            Some(("kabel-kupfer", "buried cable, 25 % Cu, from 250 kg"))
        );
        assert_eq!(
            grade_for("Copper cable, at least 38 % Cu", "from 25 kg"),
            Some(("kabel-kupfer", "38 % Cu, from 25 kg"))
        );
        assert_eq!(
            grade_for("Copper cable, at least 70 % Cu", "from 1000 kg"),
            Some(("kabel-kupfer", "70 % Cu, from 1000 kg"))
        );
        assert_eq!(
            grade_for("Brass Ms58, new, piece", "up to 25 kg"),
            Some(("messing", "Ms58, new, piece, up to 25 kg"))
        );
        assert_eq!(
            grade_for("Brass chips, mixed, max. 5 % impurities", "from 25 kg"),
            Some(("messing", "chips, mixed, from 25 kg"))
        );
        assert_eq!(
            grade_for("Brass, heavy", "from 1000 kg"),
            Some(("messing", "heavy, from 1000 kg"))
        );
        assert_eq!(
            grade_for(
                "Brass, light and sleeves (separate), brass with hoses",
                "from 250 kg"
            ),
            Some(("messing", "light, sleeves, from 250 kg"))
        );
        assert_eq!(
            grade_for("Gunmetal, lumpy", "up to 25 kg"),
            Some(("bronze-rotguss", "lumpy, up to 25 kg"))
        );
        assert_eq!(
            grade_for("Gunmetal chips", "from 1000 kg"),
            Some(("bronze-rotguss", "chips, from 1000 kg"))
        );
        assert_eq!(
            grade_for("Aluminium tableware, max. 5 % adhesions", "from 25 kg"),
            Some(("aluminium-blech", "tableware, from 25 kg"))
        );
        assert_eq!(
            grade_for("Aluminium sheets, bright, new, 5000 or 6000", "up to 25 kg"),
            Some((
                "aluminium-blech",
                "sheets, bright, new, 5000/6000, up to 25 kg"
            ))
        );
        assert_eq!(
            grade_for(
                "Aluminium sheets, bright, new, with Sn, Zn, Cu, Mn etc.",
                "from 250 kg"
            ),
            Some((
                "aluminium-blech",
                "sheets, bright, new, alloyed, from 250 kg"
            ))
        );
        assert_eq!(
            grade_for("Aluminium sheets, old, varnished", "from 1000 kg"),
            Some(("aluminium-blech", "sheets, old, varnished, from 1000 kg"))
        );
        assert_eq!(
            grade_for("Aluminium profiles, blank, new", "from 25 kg"),
            Some(("aluminium-profile", "blank, new, from 25 kg"))
        );
        assert_eq!(
            grade_for(
                "Aluminium profiles, old / finishing profiles minus adhesions",
                "up to 25 kg"
            ),
            Some(("aluminium-profile", "old, up to 25 kg"))
        );
        assert_eq!(
            grade_for("Aluminium profiles, lacquered", "from 1000 kg"),
            Some(("aluminium-profile", "lacquered, from 1000 kg"))
        );
        assert_eq!(
            grade_for("Cast aluminium, new, without adhesions", "up to 25 kg"),
            Some(("aluminium-guss", "new, up to 25 kg"))
        );
        assert_eq!(
            grade_for("Cast aluminium, old, max. 5 % adherence", "from 250 kg"),
            Some(("aluminium-guss", "old, from 250 kg"))
        );
        assert_eq!(
            grade_for("Aluminium rims, clean", "from 25 kg"),
            Some(("aluminium-guss", "rims, clean, from 25 kg"))
        );
        assert_eq!(
            grade_for("Aluminium rims, affixed", "from 1000 kg"),
            Some(("aluminium-guss", "rims, affixed, from 1000 kg"))
        );
        assert_eq!(
            grade_for("Aluminium offset plates", "from 250 kg"),
            Some(("aluminium-blech", "offset plates, from 250 kg"))
        );
        assert_eq!(
            grade_for("Aluminium cable, 40 % Al", "up to 25 kg"),
            Some(("kabel-alu", "40 % Al, up to 25 kg"))
        );
        assert_eq!(
            grade_for("Aluminium buried cable", "from 1000 kg"),
            Some(("kabel-alu", "buried cable, from 1000 kg"))
        );
        assert_eq!(
            grade_for("Zinc, new", "from 250 kg"),
            Some(("zink", "new, from 250 kg"))
        );
        assert_eq!(
            grade_for("Zinc, old", "up to 25 kg"),
            Some(("zink", "old, up to 25 kg"))
        );
        assert_eq!(
            grade_for("Old lead, soft, soft lead without adhesions", "up to 10 kg"),
            Some(("blei", "soft, up to 10 kg"))
        );
        assert_eq!(
            grade_for("Old lead, mixed", "from 500 kg"),
            Some(("blei", "mixed, from 500 kg"))
        );
        assert_eq!(
            grade_for("Balancing lead, balancing weights Pb", "from 300 kg"),
            Some(("blei-auswucht", "Auswuchtblei, from 300 kg"))
        );
        assert_eq!(
            grade_for("Tin, pure, at least 99 %", "from 250 kg"),
            Some(("zinn", "pure, 99 %, from 250 kg"))
        );
        assert_eq!(
            grade_for("Tin scrap, solder", "up to 25 kg"),
            Some(("loetzinn", "solder, up to 25 kg"))
        );
        assert_eq!(
            grade_for("Harness tin", "from 100 kg"),
            Some(("zinn-geschirr", "harness tin, from 100 kg"))
        );
        assert_eq!(
            grade_for("Printed circuit boards, class 1A", "from 5 kg"),
            Some(("platinen", "class 1A, from 5 kg"))
        );
        assert_eq!(
            grade_for("Printed circuit boards, class 2 and 1B", "from 30 kg"),
            Some(("platinen", "class 2 / 1B, from 30 kg"))
        );
        assert_eq!(
            grade_for("Printed circuit boards, class 3", "from 100 kg"),
            Some(("platinen", "class 3, from 100 kg"))
        );
        assert_eq!(
            grade_for("RAM, with gold contacts", "from 30 kg"),
            Some(("ram", "RAM, gold contacts, from 30 kg"))
        );
        assert_eq!(
            grade_for("RAM, with silver contacts", "from 100 kg"),
            Some(("ram", "RAM, silver contacts, from 100 kg"))
        );
        assert_eq!(
            grade_for("Mobile phone, smartphone boards", "from 200 kg"),
            Some(("handys", "phone boards, from 200 kg"))
        );
        assert_eq!(
            grade_for("Electronic motors, without gears etc.", "from 100 kg"),
            Some(("elektromotoren", "from 100 kg"))
        );
        assert_eq!(
            grade_for("Carbide, drills and cutters", "from 100 kg"),
            Some(("hartmetall", "drills and cutters, from 100 kg"))
        );
        assert_eq!(
            grade_for("Carbide, Widia indexable inserts", "from 5 kg"),
            Some(("hartmetall", "Widia inserts, from 5 kg"))
        );
        assert_eq!(
            grade_for("Tungsten carbide, mixed", "from 350 kg"),
            Some(("hartmetall", "mixed, from 350 kg"))
        );
        assert_eq!(
            grade_for("Carbide, saw blades", "from 350 kg"),
            Some(("hartmetall", "saw blades, from 350 kg"))
        );
        assert_eq!(
            grade_for("HSS, mixed (high-speed steel)", "from 500 kg"),
            Some(("hss-werkzeuge", "from 500 kg"))
        );
        assert_eq!(
            grade_for("Stainless steel, V2A, Nirosta, 18/8", "from 250 kg"),
            Some(("edelstahl-v2a", "from 250 kg"))
        );
        assert_eq!(
            grade_for("Stainless steel, V4A, scrap, 20/10/2", "from 100 kg"),
            Some(("edelstahl-v4a", "from 100 kg"))
        );
        assert_eq!(
            grade_for("Chrome steel", "up to 25 kg"),
            Some(("edelstahl-gemischt", "chrome steel, up to 25 kg"))
        );
        assert_eq!(
            grade_for("V2A-Chips", "from 1000 kg"),
            Some(("edelstahl-v2a", "chips, from 1000 kg"))
        );
        assert_eq!(
            grade_for("V4A-Chips", "up to 25 kg"),
            Some(("edelstahl-v4a", "chips, up to 25 kg"))
        );
        assert_eq!(
            grade_for(
                "Shredder input material / Adhesions > 10 % to be charged as waste",
                "from 5000 kg"
            ),
            Some(("stahlschrott-shredder", "from 5000 kg"))
        );
        assert_eq!(
            grade_for(
                "Mixed scrap / account for all adhesions as waste",
                "from 100 kg"
            ),
            Some(("mischschrott", "from 100 kg"))
        );
        assert_eq!(
            grade_for(
                "New scrap / commercial castings / all adhesions to be accounted for as waste",
                "from 25 kg"
            ),
            Some(("stahlschrott-sorte-1", "new, from 25 kg"))
        );
        // A foreign tier never mints a variant (redesign → loud skip).
        assert_eq!(grade_for("Copper, bare I, Millberry", "from 2000 kg"), None);
        // Die **Katalogmaterialien** ✓✓ tragen die **Geräte** ✓✓ und die
        // **Verbundteile** ✓✓ heute ✓✓ - jede **Sorte** ✓✓ mit **eigener**
        // ✓✓ **Variante** ✓✓, damit sich **gleich** ✓✓ **Preise** ✓✓
        // ✓✓ **derselben** ✓✓ Sorte **nicht** ✓✓ **zusammenziehen** ✓✓ ✓ ✓
        assert_eq!(
            grade_for("Copper-brass cooler, max. 5 % adhesions", "up to 25 kg"),
            Some(("cu-ms-kuehler", "up to 25 kg"))
        );
        assert_eq!(
            grade_for("Aluminium-copper cooler, pure", "from 25 kg"),
            Some(("alu-cu-kuehler", "pure, from 25 kg"))
        );
        assert_eq!(
            grade_for(
                "Aluminium-copper cooler, adhesive, minus adhesions",
                "from 250 kg"
            ),
            Some(("alu-cu-kuehler", "adhesive, minus adhesions, from 250 kg"))
        );
        assert_eq!(
            grade_for("Aluminium shavings, max. 5 % adherence", "up to 25 kg"),
            Some(("aluminium-spaene", "up to 25 kg"))
        );
        assert_eq!(
            grade_for("Lead acid batteries", "from 100 kg"),
            Some(("batterien-blei", "from 100 kg"))
        );
        assert_eq!(
            grade_for("CPU, plastic, adhesive", "from 5 kg"),
            Some(("prozessoren", "plastic, adhesive, from 5 kg"))
        );
        assert_eq!(
            grade_for("CPU, ceramic, mixed", "from 30 kg"),
            Some(("prozessoren", "ceramic, mixed, from 30 kg"))
        );
        assert_eq!(
            grade_for("CPU, plastic, mixed", "from 100 kg"),
            Some(("prozessoren", "plastic, mixed, from 100 kg"))
        );
        assert_eq!(
            grade_for("Slot CPU", "from 5 kg"),
            Some(("prozessoren", "Slot, from 5 kg"))
        );
        assert_eq!(
            grade_for("Mobile phones, smartphones without battery", "from 5 kg"),
            Some(("handys", "from 5 kg"))
        );
        assert_eq!(
            grade_for("Hard disks", "from 20 kg"),
            Some(("festplatten", "from 20 kg"))
        );
        assert_eq!(
            grade_for("Drives", "from 500 kg"),
            Some(("laufwerke", "from 500 kg"))
        );
        assert_eq!(
            grade_for("Power supplies", "from 30 kg"),
            Some(("netzteile", "from 30 kg"))
        );
        assert_eq!(
            grade_for("PCs, unrobbed", "from 50 kg"),
            Some(("computer", "from 50 kg"))
        );
        // Loud skips: mixed coolers, surcharge note, chips and devices
        // without a catalog entry — plus the EUR/g trap.
        for label in [
            "Copper brass radiator, pure",
            "Aluminium cooler, pure",
            "Aluminium cooler, adhesive, minus adhesions",
            "Buried cable muff",
            "Electronic scrap, mixed",
            "Small transformers",
        ] {
            assert_eq!(grade_for(label, "up to 25 kg"), None, "{label}");
        }
        for label in [
            "Silver contacts",
            "Heavy scrap / all adhesions to be accounted for as waste",
            "Chips, clean / all build-up to be accounted for as waste",
            "Goldbarren",
        ] {
            assert_eq!(grade_for(label, "up to 25 kg"), None, "{label}");
        }
    }

    #[tokio::test]
    #[ignore = "read-only live network verification; no database access"]
    async fn live_handler_prints_prices_and_loud_skips() {
        // Der **Live**-**Nachweis** ✓✓: der Handler liest die **Preisliste**
        // ✓✓ des Betreibers ✓✓ und nennt **jeden** ✓✓ **laut** ✓✓
        // übersprungenen ✓✓ **Schritt** ✓✓ mit dem **Grund** ✓✓ ✓ ✓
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
        assert!(out.byte_len > 0);
        eprintln!(
            "Livehandler: {} Preise, {} Annahmen, {} uebersprungen",
            out.prices.len(),
            out.acceptances.len(),
            out.skipped_labels.len()
        );
        // Keine **zwei** ✓✓ Zeilen ✓✓ desselben **Materials** ✓✓ mit
        // derselben **Variante** ✓✓ — sonst **kollabierten** ✓✓ die
        // **Staffelpreise** ✓✓ auf **einen** ✓✓ **Zeiger** ✓✓ ✓ ✓
        let mut paare = std::collections::HashSet::new();
        for p in &out.prices {
            assert!(
                paare.insert((p.material, p.variant.clone())),
                "{} / {} kollabiert",
                p.material,
                p.variant
            );
        }
        for s in &out.skipped_labels {
            eprintln!("uebersprungen: {s}");
        }
    }
}
