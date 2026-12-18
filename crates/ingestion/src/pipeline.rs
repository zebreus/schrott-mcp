//! The pipeline: seed the material catalog, then fan out to scrapers.
//!
//! Right now only the static material catalog is seeded — the
//! Händler-scrapers that will fill traders/prices come later. The run
//! bookkeeping (runs/steps in the internal database) already works, so the
//! dashboard and scheduler behave the same before and after.

use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use schrott_mcp_store::{InternalDb, PublicDb};
use tokio::task::JoinHandle;

use super::seed_traders::seed_traders;

/// The static price catalog: (slug, German name, category, unit, description).
/// Seeded into `materials` on every run so the catalog exists even before
/// the first scraper lands a price.
const MATERIAL_CATALOG: &[(&str, &str, &str, &str, &str)] = &[
    ("zinn-rein-formgemischt", "Reinzinn formgemischt einschließlich hochreinem Geschirrzinn", "nichteisen", "EUR/kg",
        "Nahezu unlegiertes Zinn nach Reinheitsanalyse, als Bangka-Zinn, Anoden, Barren, Blöcke und hochreine Geschirr- oder Figurenware gemeinsam angeboten. Keine niedrigprozentigen Zinnlegierungen oder Lötware; nicht nur Geschirr. Bestehendes zinn ohne Geschirrwaren bleibt eine getrennte engere Fraktion."),
    ("kupfer-stanzabfaelle", "Kupfer-Stanzabfälle (blank)", "nichteisen", "EUR/kg",
        "Blanker unlegierter Stanzabfall aus Kupferband, etwa Gitter, Butzen, Randstreifen und Ausschnitte; Reinheit und Fettanhaftungen nach Händlerangabe. Kein flexibler Berry-Draht, kein Millberry und keine Rohrfraktion."),
    // MKM product specifications, verified 2026-10-10. Distinct physical
    // fractions not covered by the existing catalog; see the MKM check-in.
    ("kupfer-granulat", "Kupfergranulat", "nichteisen", "EUR/kg",
        "Granuliertes Kupfer aus der Kabelaufbereitung, vom Isolierkunststoff getrennt; Reinheit und Restanhaftungen nach Händlerangabe. Kein isoliertes Kabel und kein Millberry-Draht."),
    ("cu-ms-kuehler", "Kupfer-Messing-Kühler", "nichteisen", "EUR/kg",
        "Verbundkühler mit Kupfernetz und Messingkästen; Eisenfreiheit und Restanhaftungen als Händlerbedingungen. Kein Alu-Kupfer-Kühler oder sortenreines Kupfer."),
    ("kabel-alu-cu", "Aluminium-Kupfer-Verbundkabel", "kabel", "EUR/kg",
        "Leitungen mit Aluminium- und Kupferleitern als Verbundfraktion; Zusammensetzung und Fremdanteile nach Händlerangabe. Nicht reine Kupfer- oder Aluminiumkabel."),
    ("aluminium-spaene", "Aluminiumspäne", "nichteisen", "EUR/kg",
        "Dreh-, Fräs- und Bohrspäne aus Aluminium; Legierung, Feuchte und Ölanteil als Bedingungen. Keine Kupferspäne oder massiven Alubleche."),
    ("aluminium-profile-beschichtet", "Aluminiumprofile beschichtet", "nichteisen", "EUR/kg",
        "Lackierte oder pulverbeschichtete Aluminiumprofile; Beschichtung und Anhaftungen nach Händlerangabe. Nicht die blanke Profilfraktion."),
    ("aluminium-isoprofile", "Aluminium-Isolierprofile", "nichteisen", "EUR/kg",
        "Thermisch getrennte Fenster-, Tür- und Fassadenprofile mit Kunststoff-Isolierstegen; Glas und Beschläge als Sortierbedingungen. Keine blanken Vollaluminiumprofile."),
    ("nickel", "Nickel / Nickellegierungen", "nichteisen", "EUR/kg",
        "Reinnickel und nickelreiche Legierungen; Nickelgehalt als zwingende Händler-Variante. Kein Edelstahl, Hartmetall oder Neodym-Magnet."),
    ("wolfram", "Wolframmetall", "nichteisen", "EUR/kg",
        "Metallisches Wolfram aus Elektroden, Heizleitern und Gewichten; Reinheit nach Händlerangabe. Kein Wolframcarbid-Hartmetall und kein HSS."),
    ("neodym-magnete", "Neodym-Magnete (NdFeB)", "nichteisen", "EUR/kg",
        "Neodym-Eisen-Bor-Seltenerdmagnete aus Motoren, Festplatten oder Lautsprechern. Kein reines Neodymmetall; Herkunft und Menge bestimmen die Bewertung."),
    ("zinn-legierungen", "Zinnlegierungen (gemischte Formen)", "nichteisen", "EUR/kg",
        "Zinnreiche legierte Waren einschließlich Lot und Zinngegenständen, nach analysiertem Sn-Gehalt. Nicht Reinzinn und nicht ausschließlich Zinn-Blei-Lot oder Geschirr."),
    ("blei-gemischt", "Altblei (gemischte Formen)", "nichteisen", "EUR/kg",
        "Altblei einschließlich Rohr-, Walz-, Blechblei und Auswuchtgewichten, sofern gemeinsam angeboten. Keine Batterien, Akkus oder Geschossblei; Händlerbedingungen beachten."),
    ("blei-geschoss", "Geschossblei / Bleischrot", "nichteisen", "EUR/kg",
        "Bleischrot und Bleiklumpen aus Kugelfängen und Schießanlagen; Sand, Erde, Stahl und Feuchte beeinflussen die Einstufung. Kein sauberes Walzblei oder Akku."),
    ("metallschrott-gemischt", "Metallschrott mit überwiegendem NE-Anteil", "nichteisen", "EUR/kg",
        "Gemischte Anlieferung mit überwiegendem Buntmetallanteil, etwa Kabel, Motoren, Messing und Aluminium; Bewertung nach Zusammensetzung. Keine einzelne sortenreine Metallfraktion."),
    ("schrott-eisen-ne-gemischt", "Ungetrennter Eisen- und NE-Mischschrott", "eisen", "EUR/t",
        "Ungetrennte Anlieferung aus Eisen-, Stahl- und Buntmetallteilen, nach geschätztem NE-Anteil bewertet. Kein rein eisenhaltiger Mischschrott und kein überwiegend NE-haltiger Metallschrott."),
    (
        "stahlschrott-traeger",
        "Trägerschrott",
        "eisen",
        "EUR/t",
        "Stahlträger-Schrott; Aufbereitungszustand und Abmessungen nach Händlerangabe.",
    ),
    (
        "batterien-blei",
        "Bleibatterien / Starterbatterien",
        "elektronik",
        "EUR/kg",
        "Bleiakkumulatoren einschließlich Starterbatterien; keine Lithiumbatterien oder loses Weichblei.",
    ),
    (
        "stahlschrott-sorte-1",
        "Stahlschrott Sorte 1 (Neuschrott)",
        "eisen",
        "EUR/t",
        "Neuschrott aus der Verarbeitung (Händlerpraxis schließt verzinkte Bleche ein).",
    ),
    (
        "stahlschrott-scheren",
        "Stahlschrott Scherenschrott (Altschrott)",
        "eisen",
        "EUR/t",
        "Zerkleinerter Altschrott, scherengerecht aufbereitet.",
    ),
    (
        "stahlschrott-shredder",
        "Stahlschrott Shreddervormaterial",
        "eisen",
        "EUR/t",
        "Leichter, unzerkleinerter Blech-/Mischschrott als Shredder-Input (kein geschredderter Output).",
    ),
    (
        "eisenschrott-gussbruch",
        "Eisenschrott / Gussbruch",
        "eisen",
        "EUR/t",
        "Gussschrott aus Maschinen- und Ofenbruch.",
    ),
    (
        "mischschrott",
        "Mischschrott",
        "eisen",
        "EUR/t",
        "Gemischter Eisen- und Stahlschrott ohne Aufbereitung.",
    ),
    (
        "kupfer-millberry",
        "Kupfer Millberry (blank)",
        "nichteisen",
        "EUR/kg",
        "Blanker, unbeschichteter Kupferdraht ab 1 mm.",
    ),
    (
        "kupfer-gemischt",
        "Kupfer gemischt",
        "nichteisen",
        "EUR/kg",
        "Gemischte Kupferschrotte ohne Sortenreinheit (Raff, Nr. 2 …).",
    ),
    (
        "kupfer-berry",
        "Kupfer Berry (blanker Draht, flexibel/2. Güte)",
        "nichteisen",
        "EUR/kg",
        "Blanker, flexibler Kupferdraht zweiter Güte (Litze), unter Millberry.",
    ),
    (
        "kupfer-candy",
        "Kupfer Candy / Kupferrohr",
        "nichteisen",
        "EUR/kg",
        "Kupferrohre ohne Fitting, auch lackiert oder oxidiert, ohne Mantel, Messing oder Stahl.",
    ),
    (
        "kupfer-schwer",
        "Kupfer schwer",
        "nichteisen",
        "EUR/kg",
        "Blankes, lotfreies Rohrkupfer ohne Anhaftungen (kein Lackdraht — das ist Berry).",
    ),
    (
        "kupfer-leicht",
        "Kupfer leicht",
        "nichteisen",
        "EUR/kg",
        "Unsaubere Rohre mit wenigen Anhaftungen aus Messing, Stahl oder Kunststoff.",
    ),
    (
        "kupfer-verzinnt",
        "Kupfer verzinnt",
        "nichteisen",
        "EUR/kg",
        "Verzinntes Kupfer (nicht verwechseln mit Berry/Litze).",
    ),
    (
        "kupfer-spaene",
        "Kupfer Späne",
        "nichteisen",
        "EUR/kg",
        "Kupferspäne aus der Zerspanung.",
    ),
    (
        "kupfer-wicu",
        "WiCu-Rohre",
        "nichteisen",
        "EUR/kg",
        "Ummantelte Kupferrohre (WICU).",
    ),
    (
        "messing",
        "Messing",
        "nichteisen",
        "EUR/kg",
        "Messing aus Armaturen, Schrauben und Drehspänen.",
    ),
    (
        "messing-leicht",
        "Messing leicht / Wasseruhren",
        "nichteisen",
        "EUR/kg",
        "Leichtes Messing und Wasseruhren, deutlich unter schwerem Messing.",
    ),
    (
        "bronze-rotguss",
        "Bronze / Rotguss",
        "nichteisen",
        "EUR/kg",
        "Bronze und Rotguss aus Lagern und Armaturen.",
    ),
    (
        "aluminium-profile",
        "Aluminium Profile (blank)",
        "nichteisen",
        "EUR/kg",
        "Blanke Aluminiumprofile ohne Anhaftungen.",
    ),
    (
        "aluminium-gemischt",
        "Aluminium gemischt",
        "nichteisen",
        "EUR/kg",
        "Gemischte Aluminiumschrotte ohne Sortenreinheit.",
    ),
    (
        "aluminium-guss",
        "Aluminium Guss",
        "nichteisen",
        "EUR/kg",
        "Aluminiumguss aus Motoren und Gehäusen.",
    ),
    (
        "aluminium-blech",
        "Aluminium Blech",
        "nichteisen",
        "EUR/kg",
        "Alublech und -folien, ggf. lackiert.",
    ),
    (
        "aluminium-felgen",
        "Aluminium Felgen",
        "nichteisen",
        "EUR/kg",
        "Aluminiumfelgen, sauber oder behaftet (Variante).",
    ),
    (
        "aluminium-offset",
        "Aluminium Offsetplatten",
        "nichteisen",
        "EUR/kg",
        "Aluminium-Offsetdruckplatten.",
    ),
    (
        "alu-cu-kuehler",
        "Alu-Kupfer-Kühler",
        "nichteisen",
        "EUR/kg",
        "Kühler aus Aluminium-Kupfer-Verbund (kein sortenreines Metall).",
    ),
    (
        "zink",
        "Zink",
        "nichteisen",
        "EUR/kg",
        "Zinkblech, Dachrinnen und Titanzink-Verschnitt.",
    ),
    (
        "blei",
        "Blei",
        "nichteisen",
        "EUR/kg",
        "Weichblei aus Rohren und Blechen (ohne Auswuchtblei).",
    ),
    (
        "blei-auswucht",
        "Auswuchtblei",
        "nichteisen",
        "EUR/kg",
        "Auswuchtgewichte (Gardinen-)Blei, mit Clipsen; deutlich unter Weichblei. Bleikabel gehören zu kabel-blei.",
    ),
    (
        "zinn",
        "Zinn / Reinzinn",
        "nichteisen",
        "EUR/kg",
        "Reinzinn und hochprozentiges Zinn (ohne Löt- und Geschirrwaren).",
    ),
    (
        "loetzinn",
        "Lötzinn",
        "nichteisen",
        "EUR/kg",
        "Zinn-Blei-Lötlegierungen nach Sn-Gehalt (Variante); deutlich unter Reinzinn.",
    ),
    (
        "zinn-geschirr",
        "Zinngeschirr",
        "nichteisen",
        "EUR/kg",
        "Zinngeschirr/Tellerwaren (Legierung, z.B. 90-95% Sn).",
    ),
    (
        "edelstahl-v2a",
        "Edelstahl V2A (1.4301)",
        "edelstahl",
        "EUR/kg",
        "Nickelhaltiger, austenitischer (nicht magnetischer) Edelstahlschrott; Abgrenzung zu ferritischem Chromstahl.",
    ),
    (
        "edelstahl-gemischt",
        "Edelstahl gemischt",
        "edelstahl",
        "EUR/kg",
        "Gemischte Edelstahlschrotte ohne Sortenreinheit (ohne nickelfreien Chromstahl — eigene Preislage).",
    ),
    (
        "edelstahl-v4a",
        "Edelstahl V4A (1.4401/1.4571)",
        "edelstahl",
        "EUR/kg",
        "Molybdänhaltiger Edelstahlschrott aus Chemie und Meerestechnik.",
    ),
    (
        "kabel-kupfer",
        "Kabelschrott Kupfer (isoliert)",
        "kabel",
        "EUR/kg",
        "Isolierte Kupferkabel, Preis nach Kupferanteil.",
    ),
    (
        "kabel-alu",
        "Kabelschrott Aluminium (isoliert)",
        "kabel",
        "EUR/kg",
        "Isolierte Aluminiumkabel, Preis nach Aluanteil.",
    ),
    (
        "kabel-mit-stecker",
        "Kabel mit Stecker",
        "kabel",
        "EUR/kg",
        "Kabelschrott mit Stecker, eigene Sorte unter blankem Kabel.",
    ),
    (
        "kabel-ohne-stecker",
        "Kabel ohne Stecker (Metall nicht spezifiziert)",
        "kabel",
        "EUR/kg",
        "Isolierter Kabelschrott ohne Stecker, ohne belegten Leitermetallanteil; keine automatische Zuordnung zu Kupfer- oder Aluminiumkabeln.",
    ),
    (
        "kabel-blei",
        "Bleikabel (bleiummantelt)",
        "kabel",
        "EUR/kg",
        "Bleiummantelte Kabel (auch Kupfer-Blei-Mischkabel); eigene Sorte, kein Kupferkabel.",
    ),
    (
        "elektromotoren",
        "Elektromotoren",
        "elektronik",
        "EUR/kg",
        "Ausgebaute E-Motoren aus Geräten und Anlagen.",
    ),
    (
        "platinen",
        "Platinen / Leiterplatten",
        "elektronik",
        "EUR/kg",
        "Bestückte und unbestückte Leiterplatten.",
    ),
    (
        "handys",
        "Handys / Smartphones",
        "elektronik",
        "EUR/kg",
        "Mobiltelefone und Handyplatinen; höhere Edelmetallanteile als Mainboards.",
    ),
    (
        "festplatten",
        "Festplatten",
        "elektronik",
        "EUR/kg",
        "Festplattenlaufwerke und HDD-Platinen; eigene Sorte neben Mainboards.",
    ),
    (
        "keramik-platinen",
        "Keramikplatinen",
        "elektronik",
        "EUR/kg",
        "Keramiksubstrat-Platinen (weiß/braun); Hochwert-Sonderfraktion.",
    ),
    (
        "ram",
        "Arbeitsspeicher / RAM-Module",
        "elektronik",
        "EUR/kg",
        "RAM-Module (Gold-/Silberkontakte als Variante); gelten zusätzlich als Leiterplatten-Annahme (platinen).",
    ),
    (
        "prozessoren",
        "Prozessoren / CPUs",
        "elektronik",
        "EUR/kg",
        "Ausgebaute Prozessoren; Gehäuse, Pins und Anhaftungen als Händler-Variante. Keine Leiterplatten.",
    ),
    (
        "integrierte-schaltungen",
        "Integrierte Schaltungen / ICs",
        "elektronik",
        "EUR/kg",
        "Lose integrierte Schaltungen aus Kunststoff oder Keramik; keine kompletten Leiterplatten.",
    ),
    (
        "elektronikstecker",
        "Elektronikstecker",
        "elektronik",
        "EUR/kg",
        "Abgetrennte Elektronikstecker; Kontaktvergoldung und Kabelreste als Sortierbedingungen. Keine Kabelpreise.",
    ),
    (
        "notebooks",
        "Notebooks / Laptops",
        "elektronik",
        "EUR/kg",
        "Komplette Notebooks; Akkus und Vollständigkeit als Händler-Bedingungen. Keine Laptopplatinen.",
    ),
    (
        "computer",
        "Computer / Server",
        "elektronik",
        "EUR/kg",
        "Komplette Computer und Server; Vollständigkeit als Händler-Bedingung. Keine einzelnen Platinen.",
    ),
    (
        "netzteile",
        "Netzteile",
        "elektronik",
        "EUR/kg",
        "Ausgebaute Netzteile und Steckernetzteile; Kabel und Bauart als Variante.",
    ),
    (
        "laufwerke",
        "Optische und Diskettenlaufwerke",
        "elektronik",
        "EUR/kg",
        "CD-/DVD- und Diskettenlaufwerke; keine HDDs oder losen Leiterplatten.",
    ),
    (
        "optische-datentraeger",
        "Optische Datenträger / CDs / DVDs",
        "kunststoff",
        "EUR/kg",
        "Optische Datenträger als Recyclingfraktion, keine Laufwerke oder Elektronikplatinen.",
    ),
    (
        "ablenkeinheiten",
        "Ablenkeinheiten",
        "elektronik",
        "EUR/kg",
        "Ausgebaute Ablenkeinheiten von Bildröhren; eigene Bauteilfraktion, keine ganzen Motoren.",
    ),
    (
        "panzersicherungen",
        "Panzersicherungen / NH-Sicherungen",
        "elektronik",
        "EUR/kg",
        "NH-Sicherungseinsätze als Bauteilfraktion; keine reine Metallfraktion.",
    ),
    (
        "elektrobauteile",
        "Elektrobauteile",
        "elektronik",
        "EUR/kg",
        "Gemischte Schütze, Schalter und Sicherungsautomaten; keine kompletten Geräte oder Leiterplatten.",
    ),
    (
        "luefter",
        "Lüfter",
        "elektronik",
        "EUR/kg",
        "Komplette ausgebaute Lüfter; keine Gleichsetzung mit losen Elektromotoren.",
    ),
    (
        "katalysatoren",
        "Katalysatoren (Keramik)",
        "elektronik",
        "EUR/Stk",
        "Keramik-Katalysatoren aus dem Kfz-Bereich, Preis je Stück.",
    ),
    (
        "katalysatoren-monolith",
        "Katalysator-Monolith lose",
        "elektronik",
        "EUR/t",
        "Loses Katalysator-Monolithmaterial (Schüttgut) — eigene Sorte neben Stückpreisen, nie vermischen.",
    ),
    (
        "hartmetall",
        "Hartmetall / VHM / Widia",
        "nichteisen",
        "EUR/kg",
        "Hartmetallschrott aus Werkzeugen, Wendeschneidplatten und Fräsern.",
    ),
    (
        "hss-werkzeuge",
        "HSS-Werkzeuge / Schnellarbeitsstahl",
        "eisen",
        "EUR/kg",
        "Schnellarbeitsstahl aus Bohrern und Fräsern (eisenbasisch, kein Hartmetall).",
    ),
    (
        "gold",
        "Goldlegierungen",
        "edelmetall",
        "EUR/g",
        "Goldlegierungen nach Feingehalt (Variante = Feingehalt), Ankauf je Gramm.",
    ),
    (
        "zahngold",
        "Zahngold / Dentalgold",
        "edelmetall",
        "EUR/g",
        "Dentalgold aus Praxen und Laboren, Ankauf je Gramm.",
    ),
    (
        "silber",
        "Silber",
        "edelmetall",
        "EUR/g",
        "Silberlegierungen und Silberwaren, Ankauf je Gramm.",
    ),
    (
        "platin",
        "Platin",
        "edelmetall",
        "EUR/g",
        "Platinlegierungen, Ankauf je Gramm.",
    ),
    (
        "palladium",
        "Palladium",
        "edelmetall",
        "EUR/g",
        "Palladiumlegierungen, Ankauf je Gramm.",
    ),
];

/// Outcome of one pipeline run.
#[derive(Debug, Clone, Default)]
pub struct IngestSummary {
    /// Total items written across all scrapers.
    pub upserted: i64,
    /// Items whose write failed (should stay zero; surfaced, not swallowed).
    pub write_failures: i64,
    /// Scrapers that failed, with reasons.
    pub failed: Vec<String>,
    /// Canary trips (data recorded, human should check the scraper).
    pub warnings: Vec<String>,
}

/// Descriptive trigger label recorded when a run row is created.
///
/// This is not a trusted scheduler provenance boundary. All ingestion runs
/// carry a NULL scheduler invocation until a scheduler-only writer exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RunTriggerKind {
    Scheduler,
    Forced,
    Manual,
}

impl RunTriggerKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Scheduler => "scheduler",
            Self::Forced => "forced",
            Self::Manual => "manual",
        }
    }

    /// Label for a public [`run_once`] call. A forced run is `'forced'`;
    /// a plain (due-only) public run is explicitly `'manual'`.
    fn for_public(force: bool) -> Self {
        if force {
            Self::Forced
        } else {
            Self::Manual
        }
    }

    /// Handler selection is derived from the trigger, never passed as a
    /// second, independently settable flag that could contradict it:
    /// only a forced (public) run runs every handler; scheduler and
    /// plain manual runs run only what is due.
    fn forces_all_handlers(self) -> bool {
        matches!(self, Self::Forced)
    }
}

/// Non-blocking, shared by every run path. Dropping a cancelled run releases it.
static RUNNING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Make sure every catalog material exists in the public database.
pub fn seed_metadata(public: &PublicDb) -> Result<(), super::IngestError> {
    use super::IngestError;
    use schrott_mcp_store::NewMaterial;
    let now = database_timestamp(Utc::now());
    for (slug, name_de, category, unit, description) in MATERIAL_CATALOG {
        public
            .upsert_material(&NewMaterial {
                slug,
                name_de,
                category,
                unit,
                description,
                updated_at: &now,
            })
            .map_err(|source| IngestError::Catalog {
                what: "material",
                name: (*slug).to_owned(),
                source,
            })?;
    }
    // Trader seed (embedded JSON, idempotent via payload hashes).
    let wrote = seed_traders(public, &now)?;
    tracing::info!("ingestion: trader seed up to date ({wrote} rows written)");
    Ok(())
}

fn database_timestamp(now: chrono::DateTime<Utc>) -> String {
    now.to_rfc3339_opts(chrono::SecondsFormat::Nanos, false)
}

#[cfg(test)]
mod tests {
    use super::{database_timestamp, RunTriggerKind};
    use chrono::{DateTime, Utc};
    use schrott_mcp_store::InternalDb;

    #[test]
    fn seed_timestamp_uses_fixed_nanosecond_utc_offset() {
        let at = DateTime::parse_from_rfc3339("2026-09-30T21:14:19Z")
            .expect("RFC3339 timestamp")
            .with_timezone(&Utc);

        assert_eq!(
            database_timestamp(at),
            "2026-09-30T21:14:19.000000000+00:00"
        );
    }

    // These tests exercise the real process-wide overlap guard.
    static TEST_RUNS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    static HANDLER_ENTERED: tokio::sync::Notify = tokio::sync::Notify::const_new();
    static SCHEDULER_TICK: tokio::sync::Notify = tokio::sync::Notify::const_new();

    #[test]
    fn public_run_once_triggers_are_forced_or_manual_never_scheduler() {
        assert_eq!(RunTriggerKind::for_public(true), RunTriggerKind::Forced);
        assert_eq!(RunTriggerKind::for_public(true).as_str(), "forced");
        assert_eq!(RunTriggerKind::for_public(false), RunTriggerKind::Manual);
        assert_eq!(RunTriggerKind::for_public(false).as_str(), "manual");
        // The scheduler label is descriptive, not positive provenance.
        assert_eq!(RunTriggerKind::Scheduler.as_str(), "scheduler");
        for force in [true, false] {
            assert_eq!(
                RunTriggerKind::for_public(force).forces_all_handlers(),
                force,
                "public handler selection derives from the trigger"
            );
        }
        assert!(RunTriggerKind::Forced.forces_all_handlers());
        assert!(!RunTriggerKind::Manual.forces_all_handlers());
        assert!(!RunTriggerKind::Scheduler.forces_all_handlers());
    }

    /// Exercise the actual guard, run insert and finish without any network handlers.
    #[tokio::test]
    async fn manual_forced_and_scheduler_runs_carry_null_invocations_offline() {
        let _serial = TEST_RUNS.lock().await;
        let dir = crate::test_support::TempDbDir::new("trigger-labels");
        let internal = InternalDb::open(dir.path()).unwrap();
        let public = super::PublicDb::open(dir.path()).unwrap();
        let client = reqwest::Client::new();
        let triggers = [
            RunTriggerKind::for_public(false),
            RunTriggerKind::for_public(true),
            RunTriggerKind::Scheduler,
        ];
        {
            let _busy = super::RUNNING.try_lock().unwrap();
            for trigger in triggers {
                let result =
                    super::run_once_guarded(&internal, &public, &client, trigger, Vec::new).await;
                assert_eq!(result.failed, ["previous run still active"]);
            }
            assert!(internal.last_runs(1).unwrap().is_empty());
        }
        for trigger in triggers {
            let result =
                super::run_once_guarded(&internal, &public, &client, trigger, Vec::new).await;
            assert!(result.failed.is_empty());
            assert_eq!(result.write_failures, 0);
        }
        let runs = internal.last_runs(10).unwrap();
        assert!(runs
            .iter()
            .all(|r| r.status == "ok" && r.finished_at.is_some()));
        assert_eq!(
            runs.iter()
                .map(|r| (r.trigger_kind.as_str(), r.scheduler_invocation.as_deref()))
                .collect::<Vec<_>>(),
            [("scheduler", None), ("forced", None), ("manual", None)]
        );
    }

    #[tokio::test]
    async fn public_entry_points_submit_null_invocations_offline() {
        let _serial = TEST_RUNS.lock().await;
        let dir = crate::test_support::TempDbDir::new("public-trigger-labels");
        let internal = InternalDb::open(dir.path()).unwrap();
        let public = super::PublicDb::open(dir.path()).unwrap();
        let client = reqwest::Client::new();
        let fixture = rusqlite::Connection::open(dir.path().join("internal.db")).unwrap();
        for (force, label) in [(true, "forced"), (false, "manual")] {
            // Both branches abort before handlers can run: inspect the real
            // public entry point's insert without ever making network calls.
            fixture
                .execute_batch(&format!(
                    "CREATE TRIGGER inspect_public_run BEFORE INSERT ON ingestion_runs BEGIN
                 SELECT CASE WHEN NEW.trigger_kind = '{label}' AND NEW.scheduler_invocation IS NULL
                     THEN RAISE(ABORT,'expected public trigger with NULL invocation')
                     ELSE RAISE(ABORT,'unexpected public trigger or invocation') END;
                 END;"
                ))
                .unwrap();
            let summary = super::run_once(&internal, &public, &client, force).await;
            assert_eq!(summary.write_failures, 1);
            assert_eq!(summary.failed.len(), 1);
            assert!(summary.failed[0].contains("expected public trigger with NULL invocation"));
            assert!(internal.last_runs(1).unwrap().is_empty());
            fixture
                .execute_batch("DROP TRIGGER inspect_public_run")
                .unwrap();
        }
    }

    #[tokio::test]
    async fn scheduler_ticks_carry_null_invocations_offline() {
        let _serial = TEST_RUNS.lock().await;
        let dir = crate::test_support::TempDbDir::new("scheduler-ticks");
        let internal = std::sync::Arc::new(InternalDb::open(dir.path()).unwrap());
        let public = std::sync::Arc::new(super::PublicDb::open(dir.path()).unwrap());
        let task = super::spawn_scheduler_with_handlers(
            internal.clone(),
            public,
            std::time::Duration::ZERO,
            std::time::Duration::from_millis(1),
            || {
                SCHEDULER_TICK.notify_one();
                Vec::new()
            },
        );
        let ticks = tokio::time::timeout(std::time::Duration::from_secs(5), async {
            for _ in 0..2 {
                SCHEDULER_TICK.notified().await;
            }
        })
        .await;
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        ticks.expect("two offline scheduler ticks entered their handler loop");
        let runs = internal.last_runs(10).unwrap();
        assert!(runs.len() >= 2);
        assert!(runs.iter().all(|r| r.status == "ok"
            && r.finished_at.is_some()
            && r.trigger_kind == "scheduler"
            && r.scheduler_invocation.is_none()));
    }

    #[test]
    fn canonical_invocation_env_does_not_change_null_invocation_policy() {
        // Set the canonical fixture ID only in child processes. Mutating the
        // parent environment would race unrelated tests on other threads.
        for test in [
            "manual_forced_and_scheduler_runs_carry_null_invocations_offline",
            "public_entry_points_submit_null_invocations_offline",
            "scheduler_ticks_carry_null_invocations_offline",
        ] {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    &format!("pipeline::tests::{test}"),
                    "--nocapture",
                ])
                .env("INVOCATION_ID", "0123456789abcdef0123456789abcdef")
                .output()
                .expect("run offline fixture with canonical process invocation ID");
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success() && stdout.contains("1 passed;"),
                "{test}: {stdout}\n{}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }

    #[tokio::test]
    async fn run_bookkeeping_errors_are_reported_without_claiming_completion() {
        let _serial = TEST_RUNS.lock().await;
        let dir = crate::test_support::TempDbDir::new("run-bookkeeping-failures");
        let internal = InternalDb::open(dir.path()).unwrap();
        let public = super::PublicDb::open(dir.path()).unwrap();
        let client = reqwest::Client::new();
        let fixture = rusqlite::Connection::open(dir.path().join("internal.db")).unwrap();
        for (operation, trigger) in [
            ("create", "BEFORE INSERT ON ingestion_runs"),
            ("finish", "BEFORE UPDATE OF finished_at ON ingestion_runs"),
        ] {
            fixture
                .execute_batch(&format!(
                    "CREATE TRIGGER blocked {trigger} BEGIN SELECT RAISE(ABORT,'fixture'); END;"
                ))
                .unwrap();
            let handlers: fn() -> Vec<_> = if operation == "create" {
                || panic!("a failed run insert must not enter the handler loop")
            } else {
                Vec::new
            };
            let summary = super::run_once_guarded(
                &internal,
                &public,
                &client,
                RunTriggerKind::Scheduler,
                handlers,
            )
            .await;
            assert_eq!(summary.write_failures, 1, "{operation}");
            assert!(
                summary.failed.iter().any(|e| e.contains(operation)),
                "{operation}"
            );
            fixture.execute_batch("DROP TRIGGER blocked").unwrap();
            let runs = internal.last_runs(10).unwrap();
            if operation == "create" {
                assert!(
                    runs.is_empty(),
                    "failed insert must not create a phantom run"
                );
            } else {
                assert_eq!(runs.len(), 1);
                assert_eq!(runs[0].status, "running");
                assert!(
                    runs[0].finished_at.is_none(),
                    "failed finish remains ineligible"
                );
                assert_eq!(runs[0].trigger_kind, "scheduler");
                assert!(runs[0].scheduler_invocation.is_none());
            }
        }
        let summary = super::run_once_guarded(
            &internal,
            &public,
            &client,
            RunTriggerKind::for_public(false),
            Vec::new,
        )
        .await;
        assert!(
            summary.failed.is_empty(),
            "errors must release the overlap guard"
        );
        assert_eq!(internal.last_runs(1).unwrap()[0].status, "ok");
    }

    #[tokio::test]
    async fn failed_catalog_seed_remains_visible_after_the_handler_loop() {
        let _serial = TEST_RUNS.lock().await;
        let dir = crate::test_support::TempDbDir::new("catalog-seed-failure");
        let internal = InternalDb::open(dir.path()).unwrap();
        let public = super::PublicDb::open(dir.path()).unwrap();
        let fixture = rusqlite::Connection::open(dir.path().join("public.db")).unwrap();
        fixture.execute_batch(
            "CREATE TRIGGER blocked BEFORE INSERT ON materials BEGIN SELECT RAISE(ABORT,'fixture'); END;"
        ).unwrap();
        let summary = super::run_once_guarded(
            &internal,
            &public,
            &reqwest::Client::new(),
            RunTriggerKind::for_public(false),
            Vec::new,
        )
        .await;
        assert_eq!(summary.write_failures, 1);
        assert!(summary
            .failed
            .iter()
            .any(|e| e.starts_with("catalog seed:")));
        let run = internal.last_runs(1).unwrap().remove(0);
        assert_eq!(run.status, "partial");
        assert!(run.finished_at.is_some());
        assert!(run.detail.starts_with("Katalog-Seed fehlgeschlagen"));
    }

    #[tokio::test]
    async fn cancelling_a_run_releases_overlap_guard_without_finishing_its_row() {
        let _serial = TEST_RUNS.lock().await;
        let dir = crate::test_support::TempDbDir::new("cancelled-run");
        let internal = std::sync::Arc::new(InternalDb::open(dir.path()).unwrap());
        let public = std::sync::Arc::new(super::PublicDb::open(dir.path()).unwrap());
        let task = {
            let internal = internal.clone();
            let public = public.clone();
            tokio::spawn(async move {
                super::run_once_guarded(
                    &internal,
                    &public,
                    &reqwest::Client::new(),
                    RunTriggerKind::for_public(true),
                    || {
                        vec![super::super::traders::Handler {
                            slug: "pipeline-cancellation-fixture",
                            url: "https://fixture.invalid/no-network",
                            schedule: super::super::traders::Schedule::every_6h(),
                            scrape: |_| {
                                Box::pin(async {
                                    HANDLER_ENTERED.notify_one();
                                    std::future::pending().await
                                })
                            },
                        }]
                    },
                )
                .await
            })
        };
        tokio::time::timeout(
            std::time::Duration::from_secs(5),
            HANDLER_ENTERED.notified(),
        )
        .await
        .expect("offline handler entered");
        assert_eq!(internal.last_runs(1).unwrap()[0].status, "running");
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        let incomplete = internal.last_runs(1).unwrap().remove(0);
        assert_eq!(incomplete.status, "running");
        assert!(incomplete.finished_at.is_none());
        assert_eq!(incomplete.trigger_kind, "forced");
        assert!(incomplete.scheduler_invocation.is_none());
        let summary = super::run_once_guarded(
            &internal,
            &public,
            &reqwest::Client::new(),
            RunTriggerKind::Scheduler,
            Vec::new,
        )
        .await;
        assert!(
            summary.failed.is_empty(),
            "cancellation must release the overlap guard"
        );
        let completed = internal.last_runs(1).unwrap().remove(0);
        assert!(completed.id > incomplete.id);
        assert_eq!(completed.status, "ok");
        assert!(completed.finished_at.is_some());
        assert_eq!(completed.trigger_kind, "scheduler");
        assert!(completed.scheduler_invocation.is_none());
    }
}

/// Run the whole pipeline once: seed the catalog, run due trader handlers.
///
/// `force=true` runs every handler regardless of schedule and records
/// the run as `'forced'`; `force=false` runs only due handlers and
/// records the run explicitly as `'manual'`. Both carry a NULL scheduler
/// invocation even if `INVOCATION_ID` is present in the environment.
/// The background loop also records NULL: positive scheduler provenance
/// is disabled until a scheduler-only write boundary and trusted writer exist.
pub async fn run_once(
    internal: &InternalDb,
    public: &PublicDb,
    client: &reqwest::Client,
    force: bool,
) -> IngestSummary {
    run_once_guarded(
        internal,
        public,
        client,
        RunTriggerKind::for_public(force),
        super::traders::handlers::all,
    )
    .await
}

/// Shared overlap guard for every trigger path (public and scheduler).
async fn run_once_guarded(
    internal: &InternalDb,
    public: &PublicDb,
    client: &reqwest::Client,
    trigger_kind: RunTriggerKind,
    handlers: fn() -> Vec<super::traders::Handler>,
) -> IngestSummary {
    let Ok(_permit) = RUNNING.try_lock() else {
        tracing::warn!("ingestion: previous run still active, skipping overlap");
        return IngestSummary {
            failed: vec!["previous run still active".to_owned()],
            ..IngestSummary::default()
        };
    };
    let run_started = std::time::Instant::now();
    let started = Utc::now().to_rfc3339();
    // Handler selection follows from the trigger alone.
    let force = trigger_kind.forces_all_handlers();
    // Fail-closed stopgap: even genuine scheduler ticks are unattested.
    // Do not turn caller-controlled environment data into positive evidence;
    // Store rejects every Some invocation until a trusted writer exists.
    let run_id = match internal.create_run_with_provenance(&started, trigger_kind.as_str(), None) {
        Ok(id) => id,
        Err(e) => {
            tracing::error!("ingestion: cannot open run: {e}");
            return IngestSummary {
                write_failures: 1,
                failed: vec![format!("run bookkeeping: cannot create run: {e}")],
                ..IngestSummary::default()
            };
        }
    };
    let mut summary = IngestSummary::default();
    let seed_ok = match seed_metadata(public) {
        Ok(()) => true,
        Err(e) => {
            tracing::warn!("ingestion: seeding catalog failed: {e}");
            summary.write_failures += 1;
            summary.failed.push(format!("catalog seed: {e}"));
            false
        }
    };
    let handlers = handlers();
    let (recorded, failed, warnings) =
        super::traders::scheduler::run_due_with(&handlers, internal, public, client, run_id, force)
            .await;
    summary.upserted = recorded;
    summary.failed.extend(failed);
    summary.warnings = warnings;

    let status = if summary.write_failures > 0 || !summary.failed.is_empty() {
        "partial"
    } else if !summary.warnings.is_empty() {
        "warning"
    } else {
        "ok"
    };
    let mut detail = format!(
        "{}, {} Preise übernommen, {} Fehler",
        if seed_ok {
            "Katalog aktuell"
        } else {
            "Katalog-Seed fehlgeschlagen"
        },
        summary.upserted,
        summary.failed.len()
    );
    if !summary.warnings.is_empty() {
        detail.push_str(&format!(", {} Warnungen", summary.warnings.len()));
    }
    if let Err(e) = internal.finish_run(run_id, status, &detail, &Utc::now().to_rfc3339()) {
        tracing::error!("ingestion: cannot close run {run_id}: {e}");
        summary.write_failures += 1;
        summary
            .failed
            .push(format!("run bookkeeping: cannot finish run {run_id}: {e}"));
        return summary;
    }
    tracing::info!(
        "ingestion run {run_id} finished in {}ms: {detail}",
        run_started.elapsed().as_millis()
    );
    summary
}

/// Background scheduler: ticks often, runs what's due.
/// Trader handlers stagger themselves across their 6 h cadence, so the
/// tick only needs to be finer than the smallest schedule (15 min).
/// Runs inside the same process as the web + MCP server.
/// Scheduler ticks retain their descriptive label but always carry a NULL
/// invocation. This fail-closed stopgap is not positive scheduler provenance.
pub fn spawn_scheduler(
    internal: Arc<InternalDb>,
    public: Arc<PublicDb>,
    interval_secs: u64,
) -> JoinHandle<()> {
    // Let the server finish booting before the first run.
    spawn_scheduler_with_handlers(
        internal,
        public,
        Duration::from_secs(15),
        Duration::from_secs(interval_secs),
        super::traders::handlers::all,
    )
}

/// Private timing/handler seam for offline tests of the real background loop.
/// There is deliberately no invocation input or environment capture.
fn spawn_scheduler_with_handlers(
    internal: Arc<InternalDb>,
    public: Arc<PublicDb>,
    initial_delay: Duration,
    interval: Duration,
    handlers: fn() -> Vec<super::traders::Handler>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let client = reqwest::Client::builder()
            .user_agent("schrott-mcp-ingestion/0.1")
            .timeout(Duration::from_secs(30))
            .build()
            .expect("ingestion http client builds");
        tokio::time::sleep(initial_delay).await;
        loop {
            // Keep the scheduler label and due-only handler selection, with
            // the same overlap guard as public runs and no invocation evidence.
            run_once_guarded(
                &internal,
                &public,
                &client,
                RunTriggerKind::Scheduler,
                handlers,
            )
            .await;
            tokio::time::sleep(interval).await;
        }
    })
}
