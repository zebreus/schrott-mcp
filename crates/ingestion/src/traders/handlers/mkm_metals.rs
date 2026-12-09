//! MKM Metals (Ludwigshafen), operator purchase-price overview.
//!
//! The scheduler transports the complete typed article snapshot through the
//! MKM-only atomic recording seam. A lossy plain Outcome cannot be recorded.
//! Historical copper-only helpers remain test-only regression evidence.
//!
//! Höchstpreise are "upto", not universal small-quantity prices. Current
//! source has heterogeneous minimum quantities and product dates; the page's
//! "zuletzt geändert" date must not become every row's publication date.

use scraper::{ElementRef, Html, Selector};
use sha2::{Digest, Sha256};

#[cfg(test)]
use super::super::parse_eur;
use super::super::{parse_de_date, Handler, HandlerOutcome, Schedule, TraderInfo};
use crate::IngestError;

/// Full article-aware parser and diagnostic inventory.
pub mod overview;
mod recording;
pub use recording::record_articles;

pub const SLUG: &str = "rp-ludwigshafen-mkm-metals";
/// Bespoke, live-verified impressum URL (site footer's own "Impressum"
/// link). A move fails the step loudly (fix the URL) — never guessed,
/// never shared.
pub const IMPRESSUM_URL: &str = "https://mkm-metals.de/impressum";

/// Operator's eight purchase tables; sales/fees are not quotes.
pub const URL: &str = "https://mkm-metals.de/metallpreise";
/// The visibility-affecting stylesheet's *path*. The query string is a
/// cache buster that the operator regenerates (`?v=1794748841` became
/// `?v=1794911825` on 17.11.2026) without touching the file. Pinning the
/// query string would invalidate the contract on every deploy; the pinned
/// content hash below is what actually decides whether the reviewed CSS is
/// still the served CSS.
const STYLESHEET_PATH: &str = "/assets/css/gesamt.min.css";
/// The reviewed **content** of that stylesheet.
///
/// The operator regenerated the file again on 05.12.2026 (`?v=1796477034`,
/// 79.983 bytes, SHA-256 `b930e6ab...`). The review of 05.12.2026 read the
/// whole file again: 826 rules, no `@import`, exactly one stylesheet
/// reference and no inline `<style>` (the page carries the reviewed path
/// and nothing else). Every rule with a hiding technique was listed and
/// checked against every class on the path to a consumed row - `btn`,
/// `btn--ghost`, `btn--primary`, `btn--sm`, `muted`, `num`, `qty-form`,
/// `qty-input`, `qty-input__unit`, `small`, `table`, `visually-hidden` - and
/// against the three reviewed classes of `overview.rs`: `visually-hidden`,
/// `sterne-wahl__feld`, `sortierleiste__wort`. All three still use the
/// reviewed 1 px/clip technique; `.btn` and `.qty-form` are hidden while
/// printing, `.btn--primary` only in windows up to 1024 px, and the
/// `.ablage--bereit .ablage__feld` technique (1 px, `opacity: 0`) still does
/// not occur in the page at all. No new rule hides a consumed element on
/// screen, so the content stays reviewable and the hash is pinned anew.
///
/// The owner-approved 09.12.2026 review (`?v=1796826441`, 80,030 bytes)
/// found exactly 47 appended bytes before the final newline:
/// `.footer__urheber{font-size: inherit !important}`. Every other byte is
/// identical to the reviewed 05.12.2026 body. The selector matches only the
/// footer's software-credit link, never a consumed price element or ancestor.
/// Evidence: `research/mkm-asset-drift-20261209-1717.md`. This remains a
/// whole-body content pin, not permission for further footer or price changes.
const STYLESHEET_SHA256: &str = "835f4f06b0f2dcd38f0a2cb28f92d7c87173de0c0e669d908d2f043b5e222499";

pub fn handler() -> Handler {
    Handler {
        slug: SLUG,
        url: URL,
        schedule: Schedule::every_6h(),
        scrape: |c| Box::pin(scrape(c)),
    }
}

async fn scrape(client: &reqwest::Client) -> Result<HandlerOutcome, IngestError> {
    Ok(scrape_articles(client).await?.outcome)
}

/// Typed transport used by the scheduler. Fetching is read-only; diagnostics
/// are carried into the fail-closed recording boundary, never partial writes.
pub async fn scrape_articles(client: &reqwest::Client) -> Result<overview::Snapshot, IngestError> {
    let (status, html) = fetch_owned_source(client, URL).await?;
    let stylesheet_url = validate_visibility_asset_references(&html)?;
    let (_, stylesheet) = fetch_owned_source(client, &stylesheet_url).await?;
    validate_reviewed_asset(&stylesheet_url, &stylesheet, STYLESHEET_SHA256)?;
    if stylesheet.to_ascii_lowercase().contains("@import") {
        return Err(asset_error(
            &stylesheet_url,
            "stylesheet now imports an unreviewed asset",
        ));
    }
    let (_, imp_html) = fetch_owned_source(client, IMPRESSUM_URL).await?;
    overview::parse(&html, &imp_html, status)
}

fn asset_error(url: &str, detail: &str) -> IngestError {
    IngestError::Parse {
        url: url.to_owned(),
        detail: detail.to_owned(),
    }
}

/// Keep the page's visibility-affecting external stylesheet pinned to the
/// version reviewed alongside the current product table. A changed stylesheet
/// or inline stylesheet stops the article parser from authorizing a snapshot.
///
/// The pinned value is the stylesheet's *path*, not its full href: the
/// operator's cache-busting query string changes with every deploy while the
/// file stays the same. The served content is checked separately against
/// `STYLESHEET_SHA256`, so a new query string alone authorizes nothing new —
/// it only re-fetches the same reviewed CSS. A *different* path, a second
/// stylesheet or an unreviewed media scope still fails closed.
///
/// Returns the absolute URL of the referenced stylesheet so the caller fetches
/// exactly the asset the page uses.
fn validate_visibility_asset_references(html: &str) -> Result<String, IngestError> {
    let doc = Html::parse_document(html);
    let links = Selector::parse("link[rel]").expect("valid selector");
    let stylesheets: Vec<_> = doc
        .select(&links)
        .filter(|link| {
            link.value()
                .attr("rel")
                .unwrap_or_default()
                .split_ascii_whitespace()
                .any(|rel| rel.eq_ignore_ascii_case("stylesheet"))
        })
        .collect();
    if stylesheets.len() != 1
        || !is_reviewed_stylesheet_path(stylesheets[0].value().attr("href"))
        || stylesheets[0]
            .value()
            .attr("media")
            .is_some_and(|media| !media.eq_ignore_ascii_case("all"))
    {
        return Err(asset_error(
            URL,
            "stylesheet reference or media scope changed",
        ));
    }

    let style = Selector::parse("style").expect("valid selector");
    if doc.select(&style).next().is_some() {
        return Err(asset_error(URL, "unreviewed inline stylesheet"));
    }
    Ok(stylesheet_absolute_url(
        stylesheets[0].value().attr("href").unwrap_or_default(),
    ))
}

/// The stylesheet reference must point at the reviewed path. A `?v=...` cache
/// buster is allowed and stripped, because the operator regenerates it on
/// every deploy while the file itself is unchanged; the content hash is the
/// binding check. Any other query, fragment or path is unreviewed.
fn is_reviewed_stylesheet_path(href: Option<&str>) -> bool {
    let Some(href) = href else {
        return false;
    };
    let Some((path, query)) = href.split_once('?') else {
        return href == STYLESHEET_PATH;
    };
    if path != STYLESHEET_PATH {
        return false;
    }
    let Some((key, value)) = query.split_once('=') else {
        return false;
    };
    key == "v" && !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
}

/// The absolute URL of the stylesheet the page references, so the fetched
/// asset is the very one the page uses.
fn stylesheet_absolute_url(href: &str) -> String {
    format!("https://mkm-metals.de{href}")
}

fn validate_reviewed_asset(
    url: &str,
    body: &str,
    expected_sha256: &str,
) -> Result<(), IngestError> {
    let normalized = body.replace("\r\n", "\n").replace('\r', "\n");
    let actual = format!("{:x}", Sha256::digest(normalized.as_bytes()));
    if actual != expected_sha256 {
        return Err(asset_error(
            url,
            "visibility asset differs from reviewed content",
        ));
    }
    Ok(())
}

async fn fetch_owned_source(
    client: &reqwest::Client,
    url: &str,
) -> Result<(u16, String), IngestError> {
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|source| IngestError::Fetch {
            url: url.to_owned(),
            source,
        })?;
    validate_source_response(url, response.url().as_str(), response.status().as_u16())?;
    let body = response.text().await.map_err(|source| IngestError::Body {
        url: url.to_owned(),
        source,
    })?;
    Ok((200, body))
}

fn validate_source_response(expected: &str, actual: &str, status: u16) -> Result<(), IngestError> {
    if expected != actual || status != 200 {
        return Err(IngestError::Parse {
            url: expected.to_owned(),
            detail: format!("changed MKM source identity/status: {actual} HTTP {status}"),
        });
    }
    Ok(())
}

/// Explicit label → (material, variant) mapping. Anything unlisted is
/// skipped. Specific-before-generic: "Kupfer Kerze" must hit berry
/// before any copper fallback, "Cu/Ms Kühler" must die on the kühler
/// arm before cable/copper arms, and cable percentages stay apart via
/// distinct variants (70% vs 60% vs 38-40% vs Stecker 30%).
#[cfg(test)]
fn grade_for(label: &str) -> Option<(&'static str, &'static str)> {
    let l = label.to_lowercase();
    let l = l.as_str();
    if l.contains("millberry") {
        Some(("kupfer-millberry", ""))
    } else if l.contains("kerze") {
        Some(("kupfer-berry", "Kerze"))
    } else if l.contains("berry") {
        Some(("kupfer-berry", "Berry 98%"))
    } else if l.contains("granulat") {
        // Kupfergranulat ohne Katalogmaterial (Vorschlag: kupfer-granulat).
        None
    } else if l.contains("kühler") || l.contains("kuehler") {
        // Cu/Ms-Mischprodukt ohne Katalogmaterial (Vorschlag: kühler).
        None
    } else if l.contains("sammelschienen") {
        Some(("kupfer-gemischt", "Sammelschienen"))
    } else if l.contains("schwer") {
        Some(("kupfer-gemischt", "schwer"))
    } else if l.contains("raff") {
        Some(("kupfer-gemischt", "Raff"))
    } else if l.contains("leicht") {
        Some(("kupfer-gemischt", "leicht"))
    } else if l.contains("kabel") || l.contains("steck") {
        if l.contains("70%") {
            Some(("kabel-kupfer", "70%"))
        } else if l.contains("60%") {
            Some(("kabel-kupfer", "60%"))
        } else if l.contains("38") {
            Some(("kabel-kupfer", "38-40%"))
        } else if l.contains("steck") {
            Some(("kabel-mit-stecker", "Stecker 30%"))
        } else {
            None
        }
    } else {
        None
    }
}

/// Bespoke contact extraction for THIS impressum only: the `<p>` after
/// "Angaben gemäß § 5 DDG" carries firm + "Inhaber: …" + street + PLZ
/// city inline (no `<br>`), and the `<p>` after "Kontakt" holds
/// "Telefon:" / "E-Mail:" lines (address also via mailto-href). Missing
/// anchors mean the page changed shape → loud error, never a fallback.
fn extract_info(imp: &str) -> Result<TraderInfo, IngestError> {
    let doc = Html::parse_document(imp);
    let h2 = Selector::parse("h2").expect("valid selector");
    let a = Selector::parse("a").expect("valid selector");
    let anchor = |title: &str| {
        doc.select(&h2)
            .find(|h| h.text().collect::<String>().trim() == title)
    };
    let Some(addr_h) = anchor("Angaben gemäß § 5 DDG") else {
        return Err(IngestError::Parse {
            url: IMPRESSUM_URL.to_owned(),
            detail: "Angaben-Block fehlt".to_owned(),
        });
    };
    let addr_p = addr_h
        .next_siblings()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "p");
    // Inline address: strip tags (source already spaces tokens — no
    // glued neighbours here) then read street/PLZ/city off the tokens.
    let addr_text = addr_p
        .map(|p| strip_tags(&p.inner_html()))
        .unwrap_or_default();
    let toks: Vec<&str> = addr_text.split_whitespace().collect();
    let mut street = String::new();
    for (k, t) in toks.iter().enumerate() {
        if *t == "Industriestraße" {
            if let Some(n) = toks.get(k + 1) {
                street = format!("Industriestraße {n}");
                break;
            }
        }
    }
    let (mut postcode, mut city) = (String::new(), String::new());
    for (k, t) in toks.iter().enumerate() {
        if t.len() == 5 && t.chars().all(|c| c.is_ascii_digit()) {
            if let Some(ci) = toks.get(k + 1) {
                if ci.chars().next().is_some_and(|c| c.is_uppercase()) {
                    postcode = (*t).to_owned();
                    city = (*ci).to_owned();
                    break;
                }
            }
        }
    }
    let Some(kontakt_h) = anchor("Kontakt") else {
        return Err(IngestError::Parse {
            url: IMPRESSUM_URL.to_owned(),
            detail: "Kontakt-Block fehlt".to_owned(),
        });
    };
    let mut phone = String::new();
    let mut email = String::new();
    if let Some(p) = kontakt_h
        .next_siblings()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "p")
    {
        for el in p.select(&a) {
            if email.is_empty() {
                if let Some(href) = el.value().attr("href") {
                    if let Some(addr) = href.strip_prefix("mailto:") {
                        email = addr.trim().to_owned();
                    }
                }
            }
        }
        for part in p.inner_html().split("<br") {
            let t = strip_fragment(part);
            if let Some(v) = t.strip_prefix("Telefon:") {
                if phone.is_empty() {
                    phone = v.trim().to_owned();
                }
            } else if email.is_empty() {
                if let Some(v) = t.strip_prefix("E-Mail:") {
                    email = v.split_whitespace().next().unwrap_or_default().to_owned();
                }
            }
        }
    }
    if street.is_empty() {
        return Err(IngestError::Parse {
            url: IMPRESSUM_URL.to_owned(),
            detail: "Adress-Block fehlt".to_owned(),
        });
    }
    if phone.is_empty() && email.is_empty() {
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

/// Strip tags from a fragment (html5ever already decoded entities).
fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        if c == '<' {
            in_tag = true;
        } else if c == '>' {
            in_tag = false;
        } else if !in_tag {
            out.push(c);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Strip tags from a `<br>`-split fragment. Only fragments that START
/// with a tag remnant drop everything up to the first '>' — a fragment
/// starting with text ("Telefon: <a …>…") keeps its label, or the
/// prefix would be cut off with the tag.
fn strip_fragment(s: &str) -> String {
    let s = s.trim_start();
    let s = if s.starts_with('<') {
        match s.find('>') {
            Some(i) => &s[i + 1..],
            None => s,
        }
    } else {
        s
    };
    strip_tags(s)
}

/// Legacy page-date reader for historical "Stand" markup only. The current
/// overview has per-product dates and a separate page-change date. Later
/// "Stand …" decoys (JSON-LD FAQ: "mit dem Stand des jeweiligen Tages")
/// parse to no date and are skipped — the first parseable dd.mm.yyyy
/// after a "Stand " wins.
#[cfg(test)]
fn stand_date(html: &str) -> Option<String> {
    let mut rest = html;
    while let Some(i) = rest.find("Stand ") {
        rest = &rest[i + "Stand ".len()..];
        let mut parts = rest.trim_start().split('.');
        if let (Some(d), Some(m), Some(y)) = (parts.next(), parts.next(), parts.next()) {
            let year: String = y.chars().take_while(|c| c.is_ascii_digit()).collect();
            if year.len() == 4 {
                if let Some(date) = parse_de_date(d.trim(), m.trim(), &year) {
                    return Some(date);
                }
            }
        }
    }
    None
}

#[cfg(test)]
fn parse(
    html: &str,
) -> Result<
    (
        Option<String>,
        Vec<(String, f64, &'static str)>,
        Vec<String>,
    ),
    IngestError,
> {
    // Window: the Kupfer section only — from its opening tag to the
    // Messing section. Other metal groups are out of scope; a whole-page
    // walk would silently absorb their sorts into copper mapping.
    let kupfer = html
        .find("id=\"kupfer\"")
        .ok_or_else(|| IngestError::Parse {
            url: URL.to_owned(),
            detail: "Kupfer-Block fehlt".to_owned(),
        })?;
    let sec_start = html[..kupfer].rfind('<').unwrap_or(0);
    let after = &html[kupfer..];
    let messing = after
        .find("id=\"messing\"")
        .ok_or_else(|| IngestError::Parse {
            url: URL.to_owned(),
            detail: "Kupfer-Block offen".to_owned(),
        })?;
    let sec_end_rel = after[..messing].rfind('<').unwrap_or(messing);
    let window = &html[sec_start..kupfer + sec_end_rel];
    // Head-content check (never the first table): the copper price
    // caption must be in the window, or the page changed shape.
    if !window.contains("Ankaufpreise für Kupfer") {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "Kupfer-Preistabelle fehlt".to_owned(),
        });
    }
    let doc = Html::parse_fragment(window);
    let row = Selector::parse("tbody tr").expect("valid selector");
    let th_link = Selector::parse("th a").expect("valid selector");
    let price_cell = Selector::parse("td.num").expect("valid selector");
    let strong = Selector::parse("strong").expect("valid selector");
    let mut rows = Vec::new();
    let mut unit_skips = Vec::new();
    for tr in doc.select(&row) {
        let Some(link) = tr.select(&th_link).next() else {
            continue;
        };
        let label: String = link
            .text()
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if label.is_empty() {
            continue;
        }
        // Two td.num cells per row (Höchstpreis + Geändert): the price
        // cell is the one quoting "/kg".
        let cell = tr
            .select(&price_cell)
            .find(|c| c.text().collect::<String>().contains("/kg"));
        let Some(cell) = cell else {
            unit_skips.push(format!("{label} (Einheit unverständlich)"));
            continue;
        };
        let cell_text: String = cell.text().collect();
        let num_src: String = cell
            .select(&strong)
            .next()
            .map(|s| s.text().collect())
            .unwrap_or_else(|| cell_text.clone());
        // parse_eur reads the FIRST number — the "11,24" up front, never
        // the "250" of the "ab 250 kg" minimum quantity behind it.
        let Some(price) = parse_eur(&num_src) else {
            continue;
        };
        // An unparseable unit is a loud skip, never a silent default.
        let Some(unit) = unit_of(&cell_text) else {
            unit_skips.push(format!(
                "{label} (Einheit unverständlich: {})",
                cell_text.trim()
            ));
            continue;
        };
        rows.push((label, price, unit));
    }
    if rows.is_empty() {
        return Err(IngestError::Parse {
            url: URL.to_owned(),
            detail: "Kupfer-Tabelle leer".to_owned(),
        });
    }
    Ok((stand_date(html), rows, unit_skips))
}

/// Bespoke unit matcher for THIS table's Höchstpreis cells (live: "/kg"
/// on every copper row). Only kg exists here — anything else skips
/// loudly at the call site.
#[cfg(test)]
fn unit_of(cell: &str) -> Option<&'static str> {
    if cell.to_lowercase().contains("kg") {
        Some("EUR/kg")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn owned_source_response_cannot_redirect_or_change_http_contract() {
        for url in [super::URL, super::IMPRESSUM_URL] {
            assert!(super::validate_source_response(url, url, 200).is_ok());
            for actual in [
                "https://foreign.test/impressum",
                "https://mkm-metals.de/impressum/",
                "http://mkm-metals.de/metallpreise",
            ] {
                assert!(super::validate_source_response(url, actual, 200).is_err());
            }
            for status in [201, 204, 301, 404, 500] {
                assert!(super::validate_source_response(url, url, status).is_err());
            }
        }
    }

    #[test]
    fn reviewed_visibility_assets_are_pinned_and_inline_styles_are_rejected() {
        // Der Cache-Buster darf sich aendern: der Betreiber regeneriert ihn
        // bei jedem Deploy, die Datei selbst bleibt dieselbe. Der Inhalt wird
        // ueber den Hash geprueft, nicht ueber die Query.
        let html = format!(r#"<link rel="stylesheet" href="{STYLESHEET_PATH}">"#);
        assert!(super::validate_visibility_asset_references(&html).is_ok());
        for buster in ["?v=1794748841", "?v=1794911825", "?v=1"] {
            let with_buster =
                format!(r#"<link rel="stylesheet" href="{STYLESHEET_PATH}{buster}">"#);
            let url = super::validate_visibility_asset_references(&with_buster)
                .expect("cache buster is allowed");
            assert_eq!(
                url,
                format!("https://mkm-metals.de{STYLESHEET_PATH}{buster}")
            );
        }
        // Ein anderer Pfad, eine andere Query und ein zweites Stylesheet
        // bleiben unreviewed und fallen weiterhin zu.
        for href in [
            "/assets/css/gesamt.min.css?v=unreviewed",
            "/assets/css/gesamt.min.css?sha=123",
            "/assets/css/gesamt.min.css?v=1&x=2",
            "/assets/css/other.min.css?v=1",
            "/assets/css/gesamt.min.css?v=",
            "https://foreign.test/gesamt.min.css?v=1",
        ] {
            assert!(
                super::validate_visibility_asset_references(&format!(
                    r#"<link rel="stylesheet" href="{href}">"#
                ))
                .is_err(),
                "{href} muss abgelehnt werden"
            );
        }
        assert!(super::validate_visibility_asset_references(&format!(
            r#"<link rel="stylesheet" href="{STYLESHEET_PATH}"><link rel="stylesheet" href="/x.css">"#
        ))
        .is_err());
        assert!(super::validate_visibility_asset_references(&format!(
            r#"<link rel="stylesheet" href="{STYLESHEET_PATH}" media="print">"#
        ))
        .is_err());
        assert!(super::validate_visibility_asset_references(&format!(
            "{html}<style>.table{{display:none}}</style>"
        ))
        .is_err());
    }

    #[test]
    fn reviewed_asset_hash_normalizes_line_endings_but_rejects_content_changes() {
        let expected = format!("{:x}", Sha256::digest(b"reviewed css\n"));
        let url = super::stylesheet_absolute_url(super::STYLESHEET_PATH);
        assert!(super::validate_reviewed_asset(&url, "reviewed css\r\n", &expected).is_ok());
        assert!(super::validate_reviewed_asset(&url, "changed css\n", &expected).is_err());
    }

    use super::{grade_for, parse, stand_date, STYLESHEET_PATH};
    use sha2::{Digest, Sha256};

    #[test]
    fn current_overview_all_numeric_articles_reach_real_mapping() {
        let html = include_str!("fixtures/mkm-overview-20261018-sanitized.html");
        let imp = include_str!("fixtures/mkm-impressum-20261018-sanitized.html");
        let snapshot = super::overview::parse(html, imp, 200).expect("current operator snapshot");
        assert_eq!(snapshot.outcome.prices.len(), 56);
        assert_eq!(snapshot.outcome.acceptances.len(), 5);
        assert!(
            snapshot.diagnostics.is_empty(),
            "{:?}",
            snapshot.diagnostics
        );
        assert!(snapshot
            .outcome
            .prices
            .iter()
            .any(|p| p.label == "Nickel rein ab 99 %" && p.material == "nickel"));
    }

    // Real live markup of the Kupfer table (caption + 4 of 13 rows: the
    // mapping-critical shapes Millberry/Kerze/Kabel-70/Kühler).
    const FIXTURE: &str = "<section id=\"kupfer\"><header><h2>Kupfer</h2>\
        <p>13 Sorten · bis <strong>11,24 €/kg</strong></p></header>\
        <div class=\"table-wrap\"><table class=\"table\">\
        <caption class=\"visually-hidden\">Ankaufpreise für Kupfer</caption>\
        <thead><tr><th scope=\"col\">Sorte</th><th scope=\"col\">Artikelnummer</th>\
        <th scope=\"col\" class=\"num\">Höchstpreis</th><th scope=\"col\" class=\"num\">Geändert</th>\
        <th scope=\"col\">Menge</th></tr></thead><tbody>\
        <tr><th scope=\"row\"><a href=\"/metallankauf/produkt/kupfer-millberry\">Kupfer Millberry</a></th>\
        <td class=\"muted small\">MET-KU-MILL</td>\
        <td class=\"num\"><strong>11,24 €</strong><span class=\"muted small\">/kg</span>\
        <span class=\"muted small\">ab 250 kg</span></td>\
        <td class=\"num muted small\"><time datetime=\"2026-09-26\">gestern</time></td><td></td></tr>\
        <tr><th scope=\"row\"><a href=\"/metallankauf/produkt/kupfer-kerze\">Kupfer Kerze</a></th>\
        <td class=\"muted small\">MKM-CU-01</td>\
        <td class=\"num\"><strong>11,03 €</strong><span class=\"muted small\">/kg</span>\
        <span class=\"muted small\">ab 250 kg</span></td>\
        <td class=\"num muted small\"><time datetime=\"2026-09-26\">gestern</time></td><td></td></tr>\
        <tr><th scope=\"row\"><a href=\"/metallankauf/produkt/kupferkabel-ca-70\">Kupferkabel ca. 70%</a></th>\
        <td class=\"muted small\">MET-KA-70</td>\
        <td class=\"num\"><strong>5,99 €</strong><span class=\"muted small\">/kg</span>\
        <span class=\"muted small\">ab 250 kg</span></td>\
        <td class=\"num muted small\">vor zwei Wochen</td><td></td></tr>\
        <tr><th scope=\"row\"><a href=\"/metallankauf/produkt/cu-ms-kuehler-ohne-fe\">Cu/Ms Kühler ohne Fe</a></th>\
        <td class=\"muted small\">SW10017</td>\
        <td class=\"num\"><strong>5,10 €</strong><span class=\"muted small\">/kg</span>\
        <span class=\"muted small\">ab 250 kg</span></td>\
        <td class=\"num muted small\">am 27.07.2026</td><td></td></tr>\
        </tbody></table></div></section><section id=\"messing\">";

    #[test]
    fn copper_table_and_stand_date_parse() {
        let html = "<p>Preisliste · Stand 27.09.2026</p>".to_owned() + FIXTURE;
        let (published_at, rows, skips) = parse(&html).expect("parses");
        assert_eq!(published_at.as_deref(), Some("2026-09-27T00:00:00+00:00"));
        assert_eq!(rows.len(), 4);
        assert!(skips.is_empty());
        assert_eq!(rows[0].0, "Kupfer Millberry");
        assert_eq!(rows[0].1, 11.24);
        assert_eq!(rows[0].2, "EUR/kg");
        // The 250 of "ab 250 kg" must never win over the Höchstpreis.
        assert_eq!(rows[2].0, "Kupferkabel ca. 70%");
        assert_eq!(rows[2].1, 5.99);
    }

    #[test]
    fn stand_date_reader() {
        assert_eq!(
            stand_date("Preisliste · Stand 27.09.2026"),
            Some("2026-09-27T00:00:00+00:00".to_owned())
        );
        // JSON-LD FAQ decoy first ("mit dem Stand des jeweiligen Tages"):
        // skipped, the real Stand date behind it still wins.
        assert_eq!(
            stand_date("mit dem Stand des jeweiligen Tages. Preisliste · Stand 27.09.2026"),
            Some("2026-09-27T00:00:00+00:00".to_owned())
        );
        assert_eq!(stand_date("Preisliste ohne Datum"), None);
    }

    #[test]
    fn wrong_section_and_unit_are_rejected_loudly() {
        // Messing table before the copper section must not win.
        let html = FIXTURE.replace("id=\"kupfer\"", "id=\"edelstahl\"");
        assert!(parse(&html).is_err());
        // Unknown unit: skipped loudly, valid rows survive.
        let html = FIXTURE.replacen("/kg</span>", "/Stk</span>", 1);
        let (_, rows, skips) = parse(&("Stand 27.09.2026".to_owned() + &html)).expect("parses");
        assert_eq!(rows.len(), 3);
        assert_eq!(skips.len(), 1);
        assert!(skips[0].contains("Millberry"));
    }

    #[test]
    fn mapping_separates_grades_and_skips_gaps() {
        assert_eq!(
            grade_for("Kupfer Millberry"),
            Some(("kupfer-millberry", ""))
        );
        assert_eq!(grade_for("Kupfer Kerze"), Some(("kupfer-berry", "Kerze")));
        assert_eq!(
            grade_for("Cu Berry / 98%"),
            Some(("kupfer-berry", "Berry 98%"))
        );
        assert_eq!(
            grade_for("Kupfer Sammelschienen"),
            Some(("kupfer-gemischt", "Sammelschienen"))
        );
        assert_eq!(
            grade_for("Cu schwer Basis 95% Kupfer-Inhalt"),
            Some(("kupfer-gemischt", "schwer"))
        );
        assert_eq!(grade_for("Kupfer Raff"), Some(("kupfer-gemischt", "Raff")));
        assert_eq!(
            grade_for("Kupfer leicht"),
            Some(("kupfer-gemischt", "leicht"))
        );
        assert_eq!(
            grade_for("Kupferkabel ca. 70%"),
            Some(("kabel-kupfer", "70%"))
        );
        assert_eq!(
            grade_for("Kupferkabel ca. 60%"),
            Some(("kabel-kupfer", "60%"))
        );
        assert_eq!(
            grade_for("Cu Kabel gemischt (38-40%Cu)"),
            Some(("kabel-kupfer", "38-40%"))
        );
        assert_eq!(
            grade_for("Cu Steckerkabel (30%Cu)"),
            Some(("kabel-mit-stecker", "Stecker 30%"))
        );
        assert_eq!(grade_for("Kupfergranulat"), None, "kein Granulat-Material");
        assert_eq!(
            grade_for("Cu/Ms Kühler ohne Fe"),
            None,
            "kein Kühler-Material"
        );
    }

    #[test]
    fn impressum_extracts_contact() {
        let imp = "<h2 id=\"angaben-gemaess-5-ddg\">Angaben gemäß § 5 DDG</h2>\
            <p><strong>MKM Metals e.K.</strong> Inhaber: Mubarik Ahmad Industriestraße 4 67063 Ludwigshafen am Rhein Deutschland</p>\
            <h2 id=\"kontakt\">Kontakt</h2>\
            <p>Telefon: <a href=\"tel:+4917622016840\">0176 220 168 40</a><br>\
            E-Mail: <a href=\"mailto:contact@mkm-metals.de\">contact@mkm-metals.de</a><br></p>";
        let info = super::extract_info(imp).expect("parses");
        assert_eq!(info.street, "Industriestraße 4");
        assert_eq!(info.postcode, "67063");
        assert_eq!(info.city, "Ludwigshafen");
        assert_eq!(info.phone, "0176 220 168 40");
        assert_eq!(info.email, "contact@mkm-metals.de");
        // Redesign without anchors fails loudly.
        assert!(super::extract_info("<html><body><p>Neu hier</p></body></html>").is_err());
    }
}
