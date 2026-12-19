//! Sommer GmbH (Hanau): the operator's timestamped purchase-price page.
//! Gold and dental-gold rows are quoted per gram; the marketable 1 oz
//! coin is quoted per coin. The silver rows have no explicit unit on the
//! page and are therefore reported as skips rather than guessed.

use scraper::{ElementRef, Html, Selector};

use super::super::{
    fetch_text, parse_de_date, parse_eur, Handler, HandlerOutcome, Schedule, ScrapedPrice,
    TraderInfo,
};
use crate::IngestError;

pub const SLUG: &str = "he-hanau-63450-sommer";
pub const URL: &str = "https://goldankauf-hanau.de/preise/";

#[derive(Clone, Copy)]
enum Product {
    Gold(&'static str),
    Dental,
    Coin,
    Silver,
}

// (label, mapping, ascending amount rank). There are no IDs in the amount
// column. Both snapshots have this strict order (legacy omits rank 10).
// Reject ties or crossovers for review; never sort or reassign prices.
type Offer = (&'static str, Product, usize);

// Each slice is one paragraph in BOTH columns. Preserve the two empty
// paragraphs bracketing the coin; flattening them could hide shifted quotes.
const GOLD: &[Offer] = &[
    ("333er Gold", Product::Gold("333"), 3),
    ("585er Gold", Product::Gold("585"), 5),
    ("750er Gold", Product::Gold("750"), 6),
    ("900er Gold", Product::Gold("900"), 7),
    ("986er Gold", Product::Gold("986"), 8),
    ("999er Gold Schmelzware", Product::Gold("999"), 9),
];
const TRADE: &str = "999er Gold Handelsware";
const LEGACY: &[&[Offer]] = &[&[("Zahngold (Sofortankauf nur bis 20 g)", Product::Dental, 4)]];
const CURRENT: &[&[Offer]] = &[
    &[(TRADE, Product::Gold("999 Handelsware"), 10)],
    &[("Zahngold", Product::Dental, 4)],
];
const TAIL: &[&[Offer]] = &[
    &[],
    &[("Goldmünzen 1 oz 999 (handelsfähig)", Product::Coin, 11)],
    &[],
    &[("Ag 800", Product::Silver, 0)],
    &[("Ag 925", Product::Silver, 1)],
    &[("Ag 999 Schmelzware", Product::Silver, 2)],
];

pub fn handler() -> Handler {
    Handler {
        slug: SLUG,
        url: URL,
        schedule: Schedule::every_6h(),
        scrape: |client| Box::pin(scrape(client)),
    }
}

async fn scrape(client: &reqwest::Client) -> Result<HandlerOutcome, IngestError> {
    let (status, html) = fetch_text(client, URL).await?;
    parse_outcome(status, &html)
}

fn parse_outcome(status: u16, html: &str) -> Result<HandlerOutcome, IngestError> {
    let (published_at, rows, skipped_labels) = parse(html)?;
    let prices = rows
        .into_iter()
        .map(|(label, material, variant, price, unit)| ScrapedPrice {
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
        })
        .collect();

    Ok(HandlerOutcome {
        skip_price_acceptances: false,
        prices,
        acceptances: vec![],
        trader_info: TraderInfo::default(),
        website_alive: true,
        skipped_labels,
        fetch_url: URL.to_owned(),
        status_code: status,
        byte_len: html.len(),
        published_at,
    })
}

type ParsedRow = (String, &'static str, &'static str, f64, &'static str);

fn parse(html: &str) -> Result<(Option<String>, Vec<ParsedRow>, Vec<String>), IngestError> {
    let paragraphs = purchase_window(html)?;
    let mut blocks = paragraphs.iter().map(Vec::as_slice).peekable();
    let date = match blocks.next() {
        Some([stamp]) => published_at(stamp),
        _ => None,
    }
    .ok_or_else(|| parse_error("Stand der Ankaufspreise fehlt oder ist ungültig"))?;
    while blocks.next_if(|p| p.is_empty()).is_some() {}
    if !matches!(blocks.next(), Some([unit]) if unit == "Gold je Gramm") {
        return Err(parse_error("Einheit für Gold fehlt"));
    }

    // Accept only the two whole schemas. Never discard unknown labels before pairing.
    let middle = match blocks.clone().nth(1) {
        Some([label]) if label == TRADE => CURRENT,
        _ => LEGACY,
    };
    let layout = std::iter::once(GOLD).chain(middle.iter().chain(TAIL).copied());
    for group in layout.clone() {
        let labels = blocks
            .next()
            .ok_or_else(|| parse_error("Preisetiketten fehlen"))?;
        if !labels
            .iter()
            .map(String::as_str)
            .eq(group.iter().map(|offer| offer.0))
        {
            return Err(parse_error("Preisetiketten oder Reihenfolge unerwartet"));
        }
    }
    if blocks.next_if(|p| p.is_empty()).is_some()
        && !matches!(blocks.next(), Some([notice]) if notice == "Alle Angaben ohne Gewähr!")
    {
        return Err(parse_error("Unerwarteter Text zwischen den Preisspalten"));
    }
    let mut pairs = Vec::new();
    for group in layout {
        let amounts = blocks
            .next()
            .filter(|p| p.len() == group.len())
            .ok_or_else(|| parse_error("Beträge nicht deckungsgleich mit Preisetiketten"))?;
        pairs.extend(group.iter().copied().zip(amounts));
    }
    if blocks.any(|p| !p.is_empty()) {
        return Err(parse_error("Zusätzlicher Inhalt in der Preisliste"));
    }

    let mut rows = Vec::new();
    let mut skipped = Vec::new();
    let mut ranked = [None; 12];
    for ((label, product, rank), quote) in pairs {
        let Some(price) = amount(quote) else {
            return Err(parse_error(&format!("Preis nicht lesbar für {label}")));
        };
        ranked[rank] = Some(price);
        let (material, variant, unit) = match product {
            Product::Gold(variant) => ("gold", variant, "EUR/g"),
            Product::Dental => ("zahngold", "", "EUR/g"),
            Product::Coin => ("gold", "1 oz 999 Goldmünze handelsfähig", "EUR/Stk"),
            Product::Silver => {
                skipped.push(format!(
                    "{label} ({quote}: Einheit auf der Seite nicht ausgewiesen)"
                ));
                continue;
            }
        };
        rows.push((label.to_owned(), material, variant, price, unit));
    }
    if !ranked.into_iter().flatten().is_sorted_by(|a, b| a < b) {
        return Err(parse_error(
            "Doppelte Beträge oder ungeprüfte Preisreihenfolge",
        ));
    }
    Ok((Some(date), rows, skipped))
}

// The two columns have different parents on the live page. Walk in document
// order between real headings, including content outside paragraphs: a new
// heading or a loose quote must not silently disappear from the alignment.
fn purchase_window(html: &str) -> Result<Vec<Vec<String>>, IngestError> {
    let doc = Html::parse_document(html);
    let h2 = Selector::parse("h2").expect("valid selector");
    let mut headings = doc.select(&h2);
    let purchase = |h: &ElementRef<'_>| {
        h.text().collect::<String>().trim() == "Aktuelle Ankaufpreise für Gold"
    };
    let start = headings
        .find(purchase)
        .ok_or_else(|| parse_error("Ankaufpreisliste fehlt"))?;
    let end = headings
        .next()
        .filter(|h| h.text().collect::<String>().trim() == "Service & Beratung")
        .ok_or_else(|| parse_error("Ende der Ankaufpreisliste fehlt"))?;
    if headings.any(|h| purchase(&h)) {
        return Err(parse_error("Mehrere Ankaufpreislisten"));
    }

    let mut blocks = Vec::new();
    let mut column = None;
    for node in doc
        .root_element()
        .descendants()
        .skip_while(|node| node.id() != start.id())
        .skip(1)
        .take_while(|node| node.id() != end.id())
    {
        let parent = node.parent().and_then(ElementRef::wrap);
        let tag = parent.as_ref().map(|p| p.value().name());
        if let Some(el) = ElementRef::wrap(node) {
            if el.attr("hidden").is_some() || el.attr("aria-hidden") == Some("true") {
                return Err(parse_error("Versteckte Inhalte in der Ankaufpreisliste"));
            }
            match el.value().name() {
                "p" => {
                    let lines = lines_in(el);
                    // Each column opens with the six gold lines. Its following
                    // entries must be siblings, not quotes from a different box.
                    if lines.len() == GOLD.len() {
                        column = parent;
                    } else if !lines.is_empty() && column.is_some() && parent != column {
                        return Err(parse_error("Zeilen außerhalb der Preisspalte"));
                    }
                    blocks.push(lines);
                }
                "strong" | "br" if tag == Some("p") => (),
                "div" | "section" | "span" => (),
                _ => return Err(parse_error("Unerwartetes Element in der Ankaufpreisliste")),
            }
        } else if let Some(text) = node.value().as_text() {
            if text.trim().is_empty() || matches!(tag, Some("p" | "strong" | "h2")) {
                continue;
            }
            // Legacy fixture: <p>Stand: ...</p>; December: <div>Stand: ...</div>.
            if blocks.is_empty() && tag == Some("div") && text.trim_start().starts_with("Stand:") {
                blocks.push(vec![text.split_whitespace().collect::<Vec<_>>().join(" ")]);
            } else {
                return Err(parse_error("Unerwarteter Text in der Ankaufpreisliste"));
            }
        }
    }
    Ok(blocks)
}

// parse_eur alone accepts just the first number, including in ranges or sales prose.
fn amount(quote: &str) -> Option<f64> {
    let (euros, cents) = quote.strip_suffix(" €")?.split_once(',')?;
    if euros.is_empty()
        || (euros.len() > 1 && euros.starts_with('0'))
        || cents.len() != 2
        || !euros
            .bytes()
            .chain(cents.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    parse_eur(quote).filter(|price| price.is_finite() && *price > 0.0)
}

/// Split a paragraph at `<br>` while retaining text nested in `<strong>`.
fn lines_in(paragraph: ElementRef<'_>) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for child in paragraph.children() {
        if let Some(element) = ElementRef::wrap(child) {
            if element.value().name() == "br" {
                push_line(&mut lines, &mut current);
            } else {
                current.push_str(&element.text().collect::<String>());
            }
        } else if let Some(text) = child.value().as_text() {
            current.push_str(text);
        }
    }
    if !lines.is_empty() || !current.trim().is_empty() {
        push_line(&mut lines, &mut current);
    }
    lines
}

fn push_line(lines: &mut Vec<String>, current: &mut String) {
    lines.push(current.split_whitespace().collect::<Vec<_>>().join(" "));
    current.clear();
}

fn published_at(stamp: &str) -> Option<String> {
    let stamp = stamp.strip_prefix("Stand: ")?.strip_suffix(" Uhr")?;
    let (date, time) = stamp.split_once(' ')?;
    chrono::NaiveTime::parse_from_str(time, "%H:%M").ok()?;
    let (day, rest) = date.split_once('.')?;
    let (month, year) = rest.split_once('.')?;
    parse_de_date(day, month, year)
}

fn parse_error(detail: &str) -> IngestError {
    IngestError::Parse {
        url: URL.to_owned(),
        detail: detail.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::{parse, parse_outcome, SLUG, URL};
    use crate::{test_support::TempDbDir, traders::record};
    use schrott_mcp_store::{InternalDb, PublicDb};

    const FIXTURE: &str = r#"
        <h2>Aktuelle Ankaufpreise für Gold</h2>
        <p>Stand: 05.10.2026&nbsp; &nbsp;12:50 Uhr</p>
        <p><strong>Gold je Gramm</strong></p>
        <p><strong>333er Gold</strong><br />
        <strong>585er Gold</strong><br />
        <strong>750er Gold</strong><br />
        <strong>900er Gold</strong><br />
        <strong>986er Gold</strong><br />
        <strong>999er Gold Schmelzware</strong></p>
        <p><strong>Zahngold (Sofortankauf nur bis 20 g)</strong></p>
        <p>&nbsp;</p>
        <p><strong>Goldmünzen 1 oz 999 (handelsfähig)</strong></p>
        <p>&nbsp;</p>
        <p><strong>Ag 800</strong></p>
        <p><strong>Ag 925</strong></p>
        <p><strong>Ag 999 Schmelzware</strong></p>
        <p><strong>&nbsp; 30,75 €</strong><br />
        <strong>&nbsp; 55,40 €</strong><br />
        <strong>&nbsp; 71,15 €</strong><br />
        <strong>&nbsp; 95,60 €</strong><br />
        <strong>104,80</strong><strong>&nbsp;€</strong><br />
        <strong>108,30 €</strong></p>
        <p><strong>&nbsp;55,10 €</strong></p>
        <p>&nbsp;</p>
        <p><strong>3472,00 €</strong></p>
        <p>&nbsp;</p>
        <p><strong>0,80 €</strong></p>
        <p><strong>1,05 €</strong></p>
        <p><strong>1,30 €</strong></p>
        <h2>Service &amp; Beratung</h2>
    "#;

    #[test]
    fn parses_timestamped_buy_quotes_and_skips_unclear_silver_units() {
        let (published_at, rows, skipped) = parse(FIXTURE).expect("parses live shape");
        assert_eq!(published_at.as_deref(), Some("2026-10-05T00:00:00+00:00"));
        assert_eq!(rows.len(), 8);
        assert_eq!(rows[0].1, "gold");
        assert_eq!(rows[0].2, "333");
        assert_eq!(rows[0].3, 30.75);
        assert_eq!(rows[0].4, "EUR/g");
        assert_eq!(rows[4].2, "986");
        assert_eq!(rows[5].2, "999");
        assert_eq!(rows[6].1, "zahngold");
        assert_eq!(rows[6].3, 55.10);
        assert_eq!(rows[7].2, "1 oz 999 Goldmünze handelsfähig");
        assert_eq!(rows[7].3, 3472.0);
        assert_eq!(rows[7].4, "EUR/Stk");
        assert_eq!(skipped.len(), 3);
        assert!(skipped
            .iter()
            .all(|row| row.contains("Einheit auf der Seite nicht ausgewiesen")));
    }

    const CURRENT: &str = include_str!("fixtures/sommer-hanau-preise-20261217.html");

    type Quote = (&'static str, &'static str, &'static str, f64, &'static str);

    fn december_quotes() -> [Quote; 9] {
        [
            ("333er Gold", "gold", "333", 29.10, "EUR/g"),
            ("585er Gold", "gold", "585", 52.55, "EUR/g"),
            ("750er Gold", "gold", "750", 67.50, "EUR/g"),
            ("900er Gold", "gold", "900", 89.90, "EUR/g"),
            ("986er Gold", "gold", "986", 99.05, "EUR/g"),
            ("999er Gold Schmelzware", "gold", "999", 101.95, "EUR/g"),
            (
                "999er Gold Handelsware",
                "gold",
                "999 Handelsware",
                103.95,
                "EUR/g",
            ),
            ("Zahngold", "zahngold", "", 52.25, "EUR/g"),
            (
                "Goldmünzen 1 oz 999 (handelsfähig)",
                "gold",
                "1 oz 999 Goldmünze handelsfähig",
                3270.0,
                "EUR/Stk",
            ),
        ]
    }

    const SILVER_SKIPS: [&str; 3] = [
        "Ag 800 (0,60 €: Einheit auf der Seite nicht ausgewiesen)",
        "Ag 925 (0,80 €: Einheit auf der Seite nicht ausgewiesen)",
        "Ag 999 Schmelzware (1,05 €: Einheit auf der Seite nicht ausgewiesen)",
    ];

    #[test]
    fn maps_current_buy_quotes_without_merging_the_two_999_offers() {
        let (date, rows, skipped) = parse(CURRENT).expect("December purchase list");
        assert_eq!(date.as_deref(), Some("2026-12-17T00:00:00+00:00"));
        let expected = december_quotes();
        assert_eq!(rows.len(), expected.len());
        for ((label, material, variant, price, unit), want) in rows.iter().zip(expected) {
            assert_eq!((label.as_str(), *material, *variant, *price, *unit), want);
        }
        assert_eq!(skipped, SILVER_SKIPS);
    }

    async fn legacy_catalog() -> (TempDbDir, PublicDb, InternalDb, i64) {
        let dir = TempDbDir::new("sommer-hanau");
        let public = PublicDb::open(dir.path()).unwrap();
        let internal = InternalDb::open(dir.path()).unwrap();
        crate::seed_metadata(&public).unwrap();
        let trader = public.find_trader_id(SLUG).unwrap().unwrap();
        let old = parse_outcome(200, FIXTURE).unwrap();
        let at = "2026-10-05T13:00:00Z".parse().unwrap();
        let result = record(&public, &internal, SLUG, &old, &at).await.unwrap();
        assert_eq!(result.recorded, 8);
        assert!(result.canaries.is_empty());
        let stamp = at.to_rfc3339();
        let run = internal.create_run(&stamp).unwrap();
        let step = internal.create_step(run, SLUG, &stamp).unwrap();
        internal.finish_step(step, "ok", 8, "", &stamp).unwrap();
        (dir, public, internal, trader)
    }

    #[tokio::test]
    async fn records_nine_december_quotes_and_keeps_all_eight_legacy_rows() {
        let (_dir, public, internal, trader) = legacy_catalog().await;
        let before = public.current_prices_from(trader, URL).unwrap();
        assert_eq!(before.len(), 8);
        let new = parse_outcome(200, CURRENT).unwrap();
        let at = "2026-12-18T01:00:00Z".parse().unwrap();
        let result = record(&public, &internal, SLUG, &new, &at).await.unwrap();
        assert_eq!(result.recorded, 9);
        assert_eq!(result.skipped, SILVER_SKIPS);
        assert!(result.canaries.is_empty());
        assert_eq!(public.current_prices_from(trader, URL).unwrap().len(), 9);
        for (label, material, variant, price, unit) in december_quotes() {
            let mid = public.find_material_id(material).unwrap().unwrap();
            let row = public
                .current_price_for(trader, mid, variant)
                .unwrap()
                .unwrap();
            assert_eq!(
                (row.trader_id, row.material_id, row.variant.as_str()),
                (trader, mid, variant)
            );
            assert_eq!(
                (row.notes.as_str(), row.price, row.unit.as_str()),
                (label, price, unit)
            );
            assert_eq!(row.currency, "EUR");
            assert_eq!(row.price_kind, "exact");
            assert!(row.published);
            assert_eq!(row.source_url, URL);
            assert_eq!(
                row.published_at.as_deref(),
                Some("2026-12-17T00:00:00+00:00")
            );
            assert_eq!(row.observed_at, at.to_rfc3339());
            assert_eq!(row.ingested_at, row.observed_at);
            let extra: serde_json::Value = serde_json::from_str(&row.extra_json).unwrap();
            assert_eq!(extra["published_at_basis"], "page_stated");

            let history = public.price_history(trader, mid, variant, 3).unwrap();
            assert_eq!(history[0], row);
            if variant == "999 Handelsware" {
                assert_eq!(history.len(), 1);
            } else {
                let old = before
                    .iter()
                    .find(|p| p.material_id == mid && p.variant == variant)
                    .unwrap();
                assert_eq!(history.len(), 2);
                assert_eq!(&history[1], old);
            }
        }
    }

    #[tokio::test]
    async fn warns_when_a_failed_dental_write_leaves_nine_currents_but_one_is_stale() {
        let (dir, public, internal, trader) = legacy_catalog().await;
        let dental = public.find_material_id("zahngold").unwrap().unwrap();
        let current = || {
            public
                .current_price_for(trader, dental, "")
                .unwrap()
                .unwrap()
        };
        let old = current();
        assert_eq!(old.notes, "Zahngold (Sofortankauf nur bis 20 g)");
        let conn = rusqlite::Connection::open(dir.path().join("public.db")).unwrap();
        conn.execute_batch(
            "CREATE TRIGGER reject_dental BEFORE INSERT ON prices
            WHEN NEW.notes = 'Zahngold' BEGIN SELECT RAISE(ABORT, 'fixture'); END;",
        )
        .unwrap();
        let new = parse_outcome(200, CURRENT).unwrap();
        let at = "2026-12-18T01:00:00Z".parse().unwrap();
        let result = record(&public, &internal, SLUG, &new, &at).await.unwrap();
        assert_eq!(result.recorded, 8);
        assert_eq!(public.current_prices_from(trader, URL).unwrap().len(), 9);
        assert_eq!(current(), old);
        assert_eq!(&result.skipped[..3], SILVER_SKIPS);
        assert_eq!(&result.skipped[3..], ["Zahngold (Schreibfehler)"]);
        assert_eq!(
            result.canaries,
            ["Schreibfehler bei 1 von 9 geparsten Preisen"]
        );
    }

    #[tokio::test]
    async fn scheduler_persists_a_warning_for_a_failed_dental_write() {
        use crate::traders::{handlers, scheduler::run_due_with};
        use rusqlite::OpenFlags;

        // Run the warning case first, before this test can advance the shared due map.
        for reject_dental in [true, false] {
            let (dir, public, internal, trader) = legacy_catalog().await;
            let previous = (chrono::Utc::now() - chrono::Duration::hours(7)).to_rfc3339();
            let previous_run = internal.create_run(&previous).unwrap();
            let previous_step = internal.create_step(previous_run, SLUG, &previous).unwrap();
            internal
                .finish_step(previous_step, "ok", 8, "", &previous)
                .unwrap();
            let dental = public.find_material_id("zahngold").unwrap().unwrap();
            let current = || {
                public
                    .current_price_for(trader, dental, "")
                    .unwrap()
                    .unwrap()
            };
            let old = current();
            if reject_dental {
                let conn = rusqlite::Connection::open(dir.path().join("public.db")).unwrap();
                conn.execute_batch(
                    "CREATE TRIGGER reject_dental BEFORE INSERT ON prices
                    WHEN NEW.notes = 'Zahngold' BEGIN SELECT RAISE(ABORT, 'fixture'); END;",
                )
                .unwrap();
            }
            let registry = handlers::all();
            assert_eq!(registry.iter().filter(|h| h.slug == SLUG).count(), 1);
            let mut handler = registry.into_iter().find(|h| h.slug == SLUG).unwrap();
            assert_eq!(handler.url, URL);
            handler.scrape = |_| Box::pin(async { parse_outcome(200, CURRENT) });
            let handlers = [handler];
            let run = internal
                .create_run(&chrono::Utc::now().to_rfc3339())
                .unwrap();
            let client = reqwest::Client::builder().no_proxy().build().unwrap();
            // The warning case must actually be due; the second case shares its map entry.
            let (recorded, failed, warnings) =
                run_due_with(&handlers, &internal, &public, &client, run, !reject_dental).await;
            assert!(failed.is_empty());
            let conn = rusqlite::Connection::open_with_flags(
                dir.path().join("internal.db"),
                OpenFlags::SQLITE_OPEN_READ_ONLY,
            )
            .unwrap();
            let (slug, status, items, detail): (String, String, i64, String) = conn
                .query_row(
                    "SELECT scraper, status, items_upserted, message FROM ingestion_steps \
                     WHERE run_id = ?1 AND finished_at IS NOT NULL",
                    [run],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .unwrap();
            assert_eq!(slug, SLUG);
            assert_eq!(items, recorded);
            assert_eq!(public.current_prices_from(trader, URL).unwrap().len(), 9);
            for skip in SILVER_SKIPS {
                assert!(detail.contains(skip));
            }
            if reject_dental {
                assert_eq!(current(), old);
                assert_eq!((status.as_str(), items), ("warning", 8));
                assert!(detail.contains("Zahngold (Schreibfehler)"));
                assert!(detail.contains("CANARY: Schreibfehler bei 1 von 9 geparsten Preisen"));
                assert_eq!(
                    warnings,
                    [format!(
                        "{SLUG}: Schreibfehler bei 1 von 9 geparsten Preisen"
                    )]
                );
            } else {
                assert_eq!((status.as_str(), items), ("ok", 9));
                assert!(warnings.is_empty());
                let dental = current();
                assert_eq!((dental.price, dental.notes.as_str()), (52.25, "Zahngold"));
            }
            if reject_dental {
                // A new scheduler run must not immediately retry the due warning.
                let retry_run = internal
                    .create_run(&chrono::Utc::now().to_rfc3339())
                    .unwrap();
                assert_eq!(
                    run_due_with(&handlers, &internal, &public, &client, retry_run, false).await,
                    (0, vec![], vec![])
                );
                assert_eq!(
                    conn.query_row(
                        "SELECT count(*) FROM ingestion_steps WHERE run_id = ?1",
                        [retry_run],
                        |row| row.get::<_, i64>(0),
                    )
                    .unwrap(),
                    0
                );
            }
            assert_eq!(
                conn.query_row(
                    "SELECT count(*) FROM ingestion_steps WHERE run_id = ?1",
                    [run],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap(),
                1
            );
        }
    }

    fn rejects(html: &str, from: &str, to: &str) {
        assert!(html.contains(from), "missing test input: {from}");
        assert!(
            parse(&html.replacen(from, to, 1)).is_err(),
            "accepted {from:?} → {to:?}"
        );
    }

    #[test]
    fn requires_both_columns_to_match_the_same_complete_layout() {
        // Same amounts in the same order, but the dental offer is now opposite a blank.
        rejects(
            CURRENT,
            "<p><strong>&nbsp; 52,25 €</strong></p>\n<p>&nbsp;</p>",
            "<p>&nbsp;</p>\n<p><strong>&nbsp; 52,25 €</strong></p>",
        );
        rejects(FIXTURE, "55,40 €</strong><br />", "55,40 €</strong></p><p>");
        rejects(
            CURRENT,
            "<strong>900er Gold</strong>",
            "<strong>900er Gold</strong><br />",
        );
        rejects(
            CURRENT,
            "<p><strong>999er Gold Handelsware</strong></p>",
            "",
        );
        rejects(
            CURRENT,
            "Zahngold&nbsp;",
            "Zahngold (Sofortankauf nur bis 20 g)",
        );
        rejects(FIXTURE, "Zahngold (Sofortankauf nur bis 20 g)", "Zahngold");
        let mixed = CURRENT.replace("Zahngold&nbsp;", "Zahngold (Sofortankauf nur bis 20 g)");
        rejects(&mixed, "<p><strong>&nbsp; 52,25 €</strong></p>", "");
        for page in [FIXTURE, CURRENT] {
            rejects(page, "585er Gold", "333er Gold");
            rejects(page, "585er Gold", "Unbekannt");
            rejects(page, "Ag 925", "Ag 925</strong></p><p><strong>Neu");
            rejects(page, "<p><strong>Ag 800</strong></p>", "");
            rejects(page, "<strong>585er Gold</strong><br />", "");
            rejects(
                page,
                "<strong>900er Gold</strong>",
                "<strong>986er Gold</strong><br /><strong>900er Gold</strong>",
            );
            rejects(page, "Gold je Gramm", "Gold je Kilogramm");
            rejects(page, "Gold je Gramm", "");
            rejects(page, "1 oz 999 (handelsfähig)", "999");
        }
    }

    #[test]
    fn requires_one_complete_positive_euro_amount_in_every_slot_including_silver() {
        for page in [FIXTURE, CURRENT] {
            for broken in [
                "ab 0,80 €",
                "0,80 €/g",
                "0,80 € 0,81 €",
                "0,80 € Verkauf",
                "0,80",
                "-0,80 €",
                "0,00 €",
                "0.80 €",
                "0,8 €",
                "0,,80 €",
                "auf Anfrage",
                "",
            ] {
                rejects(page, "0,80 €", broken);
            }
        }
        rejects(CURRENT, "103,95 €", "103,95 USD");
        rejects(CURRENT, "<p><strong>&nbsp; 52,25 €</strong></p>", "");
        rejects(
            CURRENT,
            "<p><strong>3270,00 €</strong></p>",
            "<p>3270,00 €</p><p>3270,00 €</p>",
        );
    }

    fn swap(html: &str, a: &str, b: &str) -> String {
        assert_eq!(html.matches(a).count(), 1);
        assert_eq!(html.matches(b).count(), 1);
        html.replace(a, "#swap#").replace(b, a).replace("#swap#", b)
    }

    #[test]
    fn rejects_price_permutations_and_duplicates_even_with_perfect_column_counts() {
        let old = [
            "30,75", "55,40", "71,15", "95,60", "104,80", "108,30", "55,10", "3472,00", "0,80",
            "1,05", "1,30",
        ];
        let current = [
            "29,10", "52,55", "67,50", "89,90", "99,05", "101,95", "103,95", "52,25", "3270,00",
            "0,60", "0,80", "1,05",
        ];
        for (page, amounts) in [(FIXTURE, old.as_slice()), (CURRENT, current.as_slice())] {
            for (i, a) in amounts.iter().enumerate() {
                for b in &amounts[i + 1..] {
                    assert!(parse(&swap(page, a, b)).is_err(), "swapped {a} and {b}");
                }
            }
            rejects(page, amounts[1], amounts[0]);
            assert!(parse(&swap(page, "333er Gold", "585er Gold")).is_err());
            assert!(parse(&swap(page, "Ag 800", "Ag 925")).is_err());
        }
        assert!(parse(&swap(
            CURRENT,
            "999er Gold Handelsware",
            "999er Gold Schmelzware"
        ))
        .is_err());
        let (_, updated, _) = parse(&CURRENT.replace("103,95 €", "104,00 €")).unwrap();
        assert_eq!(updated[6].3, 104.0);
    }

    #[test]
    fn uses_only_one_complete_ankauf_window_including_its_own_timestamp() {
        let sales = "<h2>Verkauf</h2><p>Stand: 01.01.2020 10:00 Uhr</p><p>9999,00 €</p>";
        let page = format!("{sales}{CURRENT}{sales}");
        assert_eq!(parse(&page).unwrap(), parse(CURRENT).unwrap());
        for page in [FIXTURE, CURRENT] {
            rejects(
                page,
                "Aktuelle Ankaufpreise für Gold",
                "Verkauf: Aktuelle Ankaufpreise für Gold",
            );
            rejects(
                page,
                "Aktuelle Ankaufpreise für Gold",
                "Aktuelle Verkaufspreise für Gold",
            );
            rejects(page, "<h2>Service &amp; Beratung</h2>", "");
            rejects(
                page,
                "<h2>Service &amp; Beratung",
                "<h2>Verkauf</h2><h2>Service &amp; Beratung",
            );
            assert!(parse(&format!("{page}{page}")).is_err());
            assert!(parse(&format!("<script>{page}</script>")).is_err());
            for extra in [
                "<div>Verkauf</div>",
                "<h3>Verkauf</h3>",
                "<div>Neu</div>",
                "7777,00 €",
                "<p>55,00 €</p>",
            ] {
                rejects(
                    page,
                    "<p><strong>Ag 925",
                    &format!("{extra}<p><strong>Ag 925"),
                );
            }
        }
        rejects(CURRENT, "17.12.2026", "32.12.2026");
        rejects(CURRENT, "12:18 Uhr", "12:18 Uhr Verkauf");
        rejects(CURRENT, "103,95 €", "<script>103,95 €</script>");
    }

    #[test]
    fn rejects_rows_moved_out_of_their_column_despite_unchanged_text_order() {
        for row in ["<p><strong>Zahngold&nbsp;", "<p><strong>&nbsp; 52,25 €"] {
            rejects(CURRENT, row, &format!("</div><div>{row}"));
        }
        rejects(
            CURRENT,
            "<p><strong>3270,00 €",
            "<p hidden><strong>3270,00 €",
        );
    }

    #[test]
    fn missing_or_reordered_price_list_fails_loudly() {
        assert!(parse("<h2>Umbau</h2>").is_err());
        assert!(parse(&FIXTURE.replace("<strong>585er Gold</strong><br />", "")).is_err());
        assert!(parse(&FIXTURE.replace("30,75 €", "Preis später")).is_err());
        assert!(URL.contains("goldankauf-hanau.de/preise"));
    }
}
