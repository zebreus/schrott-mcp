//! Compile-time seed codegen: `dossiers/<state>/<slug>.md` → `$OUT_DIR/seed_traders/<state>.json`.
//!
//! The dossiers are the single source of truth. This script runs on every
//! build of `schrott-mcp-ingestion` (and re-runs whenever any dossier
//! changes) and emits one JSON file per state into OUT_DIR, which
//! `seed_traders.rs` embeds via `include_str!`. Nothing is committed:
//! the generated files live under `target/` only.
//!
//! Format contract (must stay in sync with the dossier convention):
//! - Frontmatter: flat `key: value` scalars only (PyYAML-safe_dump shape).
//!   Long values may be folded across indented continuation lines (joined
//!   with a single space, like YAML folding). Single-quoted (`''`
//!   escape) and double-quoted (basic escapes) supported; anything else
//!   (block scalars, nested maps, duplicate or unknown keys) fails the
//!   build LOUDLY — a bad data file must never silently produce a bad
//!   binary. Verified against `yaml.safe_load` over the full corpus.
//! - `notes`: `- ` bullets under `## Timeline` (until the next `## `
//!   heading), wrapped continuation lines re-attached, whitespace
//!   collapsed and joined with ` | ` without truncating the research history.
//!
//! Zero third-party dependencies on purpose: the build must work offline
//! from a fresh clone with only the lockfile cache.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// States in dossier/build order (bw, by, be, bb, hb, hh, he, mv, ni, nw, rp, sl, sn, st, sh, th).
const STATES: &[&str] = &[
    "bw", "by", "be", "bb", "hb", "hh", "he", "mv", "ni", "nw", "rp", "sl", "sn", "st", "sh", "th",
];

/// Frontmatter keys (unknown keys = loud typo protection).
const KNOWN_KEYS: &[&str] = &[
    "slug",
    "name",
    "trader_type",
    "state",
    "city",
    "street",
    "postcode",
    // Evidence-backed WGS84 coordinates imported as a pair; blanks preserve DB values.
    "lat",
    "lon",
    "phone",
    "email",
    "opening_hours",
    "website",
    "website_status",
    "certifications",
    "status",
    "description",
    "dropoff_json",
    "pickup_json",
    "clear_fields",
    "preserve_fields",
    "provenance_section",
    "provenance_ankauf_raw",
    "provenance_origin",
];

fn fail(ctx: &str, msg: &str) -> ! {
    panic!("seed codegen: {ctx}: {msg}");
}

/// A `key:` line starts a new entry (same shape PyYAML accepts as mapping key).
fn is_key_line(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
        i += 1;
    }
    i > 0
        && bytes.get(i) == Some(&b':')
        && matches!(bytes.get(i + 1), None | Some(b' ') | Some(b'\t'))
}

/// Parse one logical `key: value` frontmatter line. Returns (key, scalar string).
fn parse_kv(path: &str, lineno: usize, line: &str) -> (String, String) {
    let ctx = format!("{path}:{lineno}");
    let colon = line
        .find(':')
        .unwrap_or_else(|| fail(&ctx, &format!("kein ':': {line:?}")));
    let key = line[..colon].to_string();
    if !KNOWN_KEYS.contains(&key.as_str()) {
        fail(&ctx, &format!("unbekannter Key {key:?} (Tippfehler?)"));
    }
    let rest = &line[colon + 1..];
    let raw = match rest.strip_prefix([' ', '\t']) {
        Some(v) => v.trim_start_matches([' ', '\t']),
        None if rest.is_empty() => "",
        None => fail(
            &ctx,
            &format!("erwarte Leerzeichen nach ':' bei Key {key:?}"),
        ),
    };
    (key, parse_scalar(&ctx, raw))
}

/// Parse a flat YAML scalar (PyYAML-safe_dump shape): plain, 'single' or
/// "double"-quoted. Empty / null-ish / comment → "".
fn parse_scalar(ctx: &str, raw: &str) -> String {
    if raw.is_empty() {
        return String::new();
    }
    if let Some(inner) = raw.strip_prefix('\'') {
        let body = inner
            .strip_suffix('\'')
            .unwrap_or_else(|| fail(ctx, &format!("unbalanced single quotes: {raw:?}")));
        return body.replace("''", "'");
    }
    if let Some(inner) = raw.strip_prefix('"') {
        let body = inner
            .strip_suffix('"')
            .unwrap_or_else(|| fail(ctx, &format!("unbalanced double quotes: {raw:?}")));
        let mut out = String::with_capacity(body.len());
        let mut it = body.chars();
        while let Some(c) = it.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            match it.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                Some('0') => out.push('\0'),
                Some(other) => fail(ctx, &format!("unbekannter Escape \\{other} in {raw:?}")),
                None => fail(ctx, &format!("trailing backslash in {raw:?}")),
            }
        }
        return out;
    }
    if raw.starts_with(['|', '>', '*', '&', '!', '[', '{', '@', '`']) {
        fail(ctx, &format!("nur flache Skalare erlaubt: {raw:?}"));
    }
    if raw.starts_with('#') {
        return String::new(); // comment
    }
    if raw.contains(" #") || raw.contains("\t#") {
        fail(ctx, &format!("Wert mit Kommentar braucht Quotes: {raw:?}"));
    }
    // Ein **unquotierter** Wert mit ": " ist kein gueltiges YAML: ein
    // Standardparser liest ihn als Mapping. Solche Werte wurden bisher
    // stillschweigend akzeptiert und landeten als Fliesstext im Seed, obwohl
    // das Frontmatter nicht parsebar war.
    if raw.contains(": ") {
        fail(
            ctx,
            &format!(
                "unquotierter Wert mit ': ' - nicht parsebares YAML, \
                 Wert bitte mit einfachen Anfuehrungszeichen quoten: {raw:?}"
            ),
        );
    }
    match raw {
        "null" | "Null" | "NULL" | "~" => String::new(),
        _ => raw.to_string(),
    }
}

/// Collapse all whitespace runs to single spaces (mirrors Python `\s+` → " ").
fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A `## `-level heading (like regex `^## \S`) ends the Timeline section.
fn is_h2(line: &str) -> bool {
    line.starts_with("## ") && line[3..].starts_with(|c: char| !c.is_whitespace())
}

/// Extract `notes` from the `## Timeline` section: `- ` bullets (wrapped
/// continuation lines re-attached), joined with ` | ` without truncation.
fn timeline_notes(body: &str) -> String {
    let mut in_tl = false;
    let mut bullets: Vec<String> = Vec::new();
    for line in body.lines() {
        if !in_tl {
            if line.trim_end() == "## Timeline" {
                in_tl = true;
            }
            continue;
        }
        if is_h2(line) {
            // Ein zweiter "## Timeline"-Abschnitt setzt die Sammlung fort -
            // sonst ginge die aeltere Timeline des Dossiers verloren. Jede
            // andere H2-Ueberschrift beendet die Sammlung.
            if line.trim_end() == "## Timeline" {
                continue;
            }
            break;
        }
        // Eine **eingerueckte** Zeile ist eine Fortsetzungszeile des
        // vorigen Bullets - auch wenn sie mit "- " beginnt. Ohne diese
        // Unterscheidung wurde jede eingerueckte Aufzaehlung zu einem
        // eigenen Bullet und die Notiz bekam einen zusaetzlichen "|"-Trenner.
        let indented = line.starts_with(' ') || line.starts_with('\t');
        let s = line.trim();
        if !indented {
            if let Some(b) = s.strip_prefix("- ") {
                bullets.push(b.trim().to_string());
                continue;
            }
            // Eine Zeile in Spalte 0, die kein Bullet ist (Prosa, Tabelle,
            // Platzhalter), gehoert zu keiner Notiz: sie wird **nicht** an
            // den laufenden Bullet angehaengt. Das entspricht der
            // Pruefer-Referenz in scripts/release/check_note_order.py.
            continue;
        }
        if s.starts_with('#') || s.is_empty() {
            continue;
        }
        if let Some(last) = bullets.last_mut() {
            last.push(' ');
            last.push_str(s);
        }
        // else: stray prose before the first bullet — ignore (old compiler did too).
    }
    let joined = bullets
        .iter()
        .map(|b| collapse(b))
        .collect::<Vec<_>>()
        .join(" | ");
    joined
}

/// Parse one dossier into an ordered (key → value) row for JSON emission.
fn parse_dossier(path: &Path, text: &str, dir_state: &str) -> Vec<(String, String)> {
    let name = path.display().to_string();
    let body_start = text
        .strip_prefix("---\n")
        .unwrap_or_else(|| fail(&name, "muss mit Frontmatter '---' beginnen"));
    let end = body_start
        .find("\n---\n")
        .unwrap_or_else(|| fail(&name, "Frontmatter-Ende ('---') fehlt"));
    let (front, rest) = body_start.split_at(end);
    let body = &rest["\n---\n".len()..];

    // YAML folding: indented continuation lines join the pending entry.
    let mut logical: Vec<(usize, String)> = Vec::new();
    for (i, raw_line) in front.lines().enumerate() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with([' ', '\t']) {
            let cur = logical
                .last_mut()
                .unwrap_or_else(|| fail(&name, "Fortsetzungszeile ohne Key"));
            cur.1.push(' ');
            cur.1.push_str(line.trim());
        } else if is_key_line(line) {
            logical.push((i + 1, line.trim_end().to_string()));
        } else {
            fail(&name, &format!("kein Key und keine Fortsetzung: {line:?}"));
        }
    }

    let mut fm: BTreeMap<String, String> = BTreeMap::new();
    for (lineno, line) in &logical {
        let (k, v) = parse_kv(&name, *lineno, line);
        if fm.insert(k.clone(), v).is_some() {
            fail(&name, &format!("doppelter Key {k:?}"));
        }
    }
    let get = |k: &str| fm.get(k).cloned().unwrap_or_default();
    let directive = get("clear_fields");
    let mut clears = Vec::new();
    if !directive.trim().is_empty() {
        for field in directive.split(',').map(str::trim) {
            if ![
                "phone",
                "email",
                "website",
                "website_status",
                "opening_hours",
                "description",
                "certifications",
                "dropoff_json",
                "pickup_json",
                "geo",
            ]
            .contains(&field)
            {
                fail(&name, &format!("invalid clear_fields token {field:?}"));
            }
            if clears.contains(&field) {
                fail(&name, &format!("duplicate clear_fields token {field:?}"));
            }
            let populated = if field == "geo" {
                !get("lat").is_empty() || !get("lon").is_empty()
            } else {
                !get(field).is_empty()
            };
            if populated {
                fail(
                    &name,
                    &format!("clear_fields conflicts with populated {field}"),
                );
            }
            clears.push(field);
        }
        clears.sort_unstable();
    }
    let directive = get("preserve_fields");
    let mut preserves = Vec::new();
    if !directive.trim().is_empty() {
        for field in directive.split(',').map(str::trim) {
            if !["street", "postcode"].contains(&field) {
                fail(&name, &format!("invalid preserve_fields token {field:?}"));
            }
            if preserves.contains(&field) {
                fail(&name, &format!("duplicate preserve_fields token {field:?}"));
            }
            if !get(field).is_empty() {
                fail(
                    &name,
                    &format!("preserve_fields conflicts with populated {field}"),
                );
            }
            preserves.push(field);
        }
        preserves.sort_unstable();
    }
    let lat = get("lat");
    let lon = get("lon");
    if lat.is_empty() != lon.is_empty() {
        fail(&name, "lat/lon müssen beide gefüllt oder beide leer sein");
    }
    if !lat.is_empty() {
        for (key, raw, bound) in [("lat", &lat, 90.0), ("lon", &lon, 180.0)] {
            let value = raw
                .parse::<f64>()
                .unwrap_or_else(|_| fail(&name, &format!("ungültige Koordinate {key}: {raw:?}")));
            if !value.is_finite() || value.abs() > bound {
                fail(&name, &format!("Koordinate außerhalb WGS84: {key}={raw}"));
            }
        }
    }
    let slug = get("slug");
    if slug.is_empty() {
        fail(&name, "slug fehlt/leer");
    }
    let state = {
        let s = get("state");
        if s.is_empty() {
            dir_state.to_uppercase()
        } else {
            s
        }
    };
    let notes = timeline_notes(body);

    // Emission order (provenance nested).
    let prov = |suffix: &str| get(&format!("provenance_{suffix}"));
    let mut row = Vec::with_capacity(19);
    for k in [
        "slug",
        "name",
        "trader_type",
        "description",
        "street",
        "postcode",
        "lat",
        "lon",
        "phone",
        "email",
        "opening_hours",
        "city",
    ] {
        row.push((k.to_string(), get(k)));
    }
    row.push(("state".to_string(), state));
    for k in [
        "website",
        "website_status",
        "certifications",
        "dropoff_json",
        "pickup_json",
        "status",
    ] {
        row.push((k.to_string(), get(k)));
    }
    row.push(("notes".to_string(), notes));
    // Absent/empty directives must not change historical generated rows.
    if !clears.is_empty() {
        row.push(("clear_fields".to_string(), clears.join(",")));
    }
    if !preserves.is_empty() {
        row.push(("preserve_fields".to_string(), preserves.join(",")));
    }
    row.push((
        "provenance".to_string(),
        format!(
            "{{\"section\":{},\"ankauf_raw\":{},\"origin\":{}}}",
            json_str(&prov("section")),
            json_str(&prov("ankauf_raw")),
            json_str(&prov("origin")),
        ),
    ));
    row
}

/// Minimal JSON string escaper (inputs are plain strings only; non-ASCII raw).
fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn main() {
    let pkg = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let dossiers = pkg.join("../../dossiers");
    if !dossiers.is_dir() {
        panic!(
            "seed codegen: dossiers-Verzeichnis fehlt: {} (Build braucht das Repo)",
            dossiers.display()
        );
    }
    // Re-run when any dossier is added/removed/modified.
    println!("cargo:rerun-if-changed={}", dossiers.display());

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("seed_traders");
    fs::create_dir_all(&out_dir).expect("OUT_DIR/seed_traders anlegen");

    for st in STATES {
        let dir = dossiers.join(st);
        let mut files: Vec<PathBuf> = fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("seed codegen: dossiers/{st} unreadable: {e}"))
            .filter_map(|e| {
                let p = e.expect("dir entry").path();
                (p.extension().and_then(|x| x.to_str()) == Some("md")).then_some(p)
            })
            .collect();
        if files.is_empty() {
            panic!("seed codegen: keine Dossiers in dossiers/{st}");
        }
        files.sort();
        // Per-file watch (directory mtime alone misses content edits on some setups).
        for f in &files {
            println!("cargo:rerun-if-changed={}", f.display());
        }

        let mut out = String::from("[\n");
        for (i, f) in files.iter().enumerate() {
            let text = fs::read_to_string(f)
                .unwrap_or_else(|e| panic!("seed codegen: {} unreadable: {e}", f.display()));
            let row = parse_dossier(f, &text, st);
            out.push_str(" {\n");
            for (j, (k, v)) in row.iter().enumerate() {
                let comma = if j + 1 == row.len() { "" } else { "," };
                if k == "provenance" {
                    out.push_str(&format!("  {k:?}: {v}{comma}\n"));
                } else {
                    out.push_str(&format!("  {k:?}: {}{comma}\n", json_str(v)));
                }
            }
            out.push_str(if i + 1 == files.len() {
                " }\n"
            } else {
                " },\n"
            });
        }
        out.push_str("]\n");
        fs::write(out_dir.join(format!("{st}.json")), out).expect("seed json schreiben");
    }
    println!("cargo:warning=seed codegen ok (dossiers -> $OUT_DIR/seed_traders)");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coordinates(fields: &str) -> Vec<(String, String)> {
        parse_dossier(
            Path::new("coordinate-test.md"),
            &format!("---\nslug: coordinate-test\n{fields}---\n## Timeline\n"),
            "bb",
        )
    }

    #[test]
    fn plain_scalars_with_colon_space_are_rejected() {
        // ": " macht einen unquotierten Wert zu ungueltigem YAML - der Wert
        // muss gequotet werden. Ohne diese Regel landete der Text als
        // Fliesstext im Seed, obwohl das Frontmatter nicht parsebar war.
        let err =
            std::panic::catch_unwind(|| coordinates("description: 'Wert: mit Doppelpunkt'\n"));
        assert!(err.is_ok(), "quotierter Wert muss erlaubt sein");
        let err = std::panic::catch_unwind(|| coordinates("description: Wert: mit Doppelpunkt\n"));
        assert!(
            err.is_err(),
            "unquotierter Wert mit ': ' muss abgelehnt werden"
        );
    }

    #[test]
    fn timeline_notes_follow_the_checker_reference() {
        // 1) Eine eingerueckte Zeile ist eine Fortsetzungszeile - auch wenn
        //    sie mit "- " beginnt (kein eigener Bullet, kein "|"-Trenner).
        let body = "## Timeline\n\n- [A: eins]\n  - zwei\n- [B: drei]\n";
        assert_eq!(timeline_notes(body), "[A: eins] - zwei | [B: drei]");

        // 2) Eine Zeile in Spalte 0, die kein Bullet ist, gehoert zu keiner
        //    Notiz und wird nicht an den vorigen Bullet angehaengt.
        let body = "## Timeline\n\n- [A: eins]\n_Keine Eintraege._\n- [B: drei]\n";
        assert_eq!(timeline_notes(body), "[A: eins] | [B: drei]");

        // 3) Ein zweiter "## Timeline"-Abschnitt setzt die Sammlung fort.
        let body = "## Timeline\n\n- [A: eins]\n\n## Timeline\n\n- [B: zwei]\n";
        assert_eq!(timeline_notes(body), "[A: eins] | [B: zwei]");

        // 4) Eine andere H2-Ueberschrift beendet die Sammlung.
        let body = "## Timeline\n\n- [A: eins]\n\n## Quellen\n\n- [B: zwei]\n";
        assert_eq!(timeline_notes(body), "[A: eins]");
    }

    #[test]
    fn clear_fields_are_opt_in_and_canonical() {
        let old = coordinates("");
        assert_eq!(old, coordinates("clear_fields: ''\n"));
        assert_eq!(old, coordinates("clear_fields: '   '\n"));
        let row = coordinates("clear_fields: 'website, phone'\n");
        assert!(row.contains(&("clear_fields".to_owned(), "phone,website".to_owned())));
        assert_eq!(row, coordinates("clear_fields: 'phone,website'\n"));
    }

    #[test]
    fn preserve_fields_are_opt_in_and_canonical() {
        let old = coordinates("");
        assert_eq!(old, coordinates("preserve_fields: ''\n"));
        assert_eq!(old, coordinates("preserve_fields: '   '\n"));
        let row = coordinates("preserve_fields: 'street, postcode'\n");
        assert!(row.contains(&("preserve_fields".to_owned(), "postcode,street".to_owned())));
        assert_eq!(row, coordinates("preserve_fields: 'postcode,street'\n"));
    }

    #[test]
    fn preserve_fields_allow_only_street_and_postcode_and_require_empty_values() {
        for directive in [
            "city",
            "phone",
            "email",
            "geo",
            "lat",
            "lon",
            "description",
            "Street",
            "street,street",
            "street, street",
            ",street",
            "street,",
            "street,,postcode",
            ",",
            "postcode, ,street",
        ] {
            assert!(
                std::panic::catch_unwind(|| {
                    coordinates(&format!("preserve_fields: '{directive}'\n"))
                })
                .is_err(),
                "accepted {directive:?}"
            );
        }
        for (field, value) in [
            ("street", "Main St 1"),
            ("street", " "),
            ("postcode", "28870"),
        ] {
            assert!(
                std::panic::catch_unwind(|| coordinates(&format!(
                    "preserve_fields: '{field}'\n{field}: '{value}'\n"
                )))
                .is_err(),
                "accepted conflict {field}"
            );
        }
        // The directives are disjoint: clear and preserve may coexist.
        let row = coordinates("clear_fields: 'phone'\npreserve_fields: 'street'\n");
        assert!(row.contains(&("clear_fields".to_owned(), "phone".to_owned())));
        assert!(row.contains(&("preserve_fields".to_owned(), "street".to_owned())));
    }

    #[test]
    fn geo_clear_is_explicit_pairwise_and_requires_empty_coordinates() {
        let row = coordinates("clear_fields: 'geo'\n");
        assert!(row.contains(&("clear_fields".to_owned(), "geo".to_owned())));
        assert!(row.contains(&("lat".to_owned(), String::new())));
        assert!(row.contains(&("lon".to_owned(), String::new())));
        for pair in ["lat: '50.6'\nlon: '8.6'\n", "lat: '50.6'\n", "lon: '8.6'\n"] {
            assert!(
                std::panic::catch_unwind(|| {
                    coordinates(&format!("clear_fields: 'geo'\n{pair}"))
                })
                .is_err(),
                "accepted GEO clear conflict: {pair:?}"
            );
        }
    }

    #[test]
    fn clear_fields_allow_only_the_nine_enrichment_fields() {
        let row = coordinates("clear_fields: 'phone,email,website,website_status,opening_hours,description,certifications,dropoff_json,pickup_json'\n");
        assert!(row.contains(&("clear_fields".to_owned(),
            "certifications,description,dropoff_json,email,opening_hours,phone,pickup_json,website,website_status".to_owned())));
        for directive in [
            "lat",
            "lon",
            "slug",
            "name",
            "state",
            "street",
            "postcode",
            "city",
            "status",
            "trader_type",
            "website_checked_at",
            "unknown",
            "Phone",
            "phone,phone",
            "phone, phone",
            ",phone",
            "phone,",
            "phone,,email",
            ",",
            "phone, ,email",
        ] {
            assert!(
                std::panic::catch_unwind(|| coordinates(&format!("clear_fields: '{directive}'\n")))
                    .is_err(),
                "accepted {directive:?}"
            );
        }
    }

    #[test]
    fn clear_fields_reject_populated_values_including_json_defaults() {
        for (field, value) in [
            ("phone", "123"),
            ("email", "x@y.example"),
            ("website", "https://example.org"),
            ("website_status", "unbekannt"),
            ("opening_hours", "Mo-Fr"),
            ("description", " "),
            ("certifications", "[]"),
            ("dropoff_json", "{}"),
            ("pickup_json", "{}"),
        ] {
            assert!(
                std::panic::catch_unwind(|| coordinates(&format!(
                    "clear_fields: '{field}'\n{field}: '{value}'\n"
                )))
                .is_err(),
                "accepted conflict {field}"
            );
        }
        assert!(std::panic::catch_unwind(|| coordinates("clear_fields: [phone]\n")).is_err());
        assert!(std::panic::catch_unwind(|| coordinates(
            "clear_fields: 'phone'\nclear_fields: 'email'\n"
        ))
        .is_err());
        coordinates("clear_fields: 'phone'\nphone: null\n");
    }

    #[test]
    fn exports_dossier_coordinates_and_preservation_blanks() {
        let row = coordinates("lat: '52.5'\nlon: '13.4'\n");
        assert!(row.contains(&("lat".to_owned(), "52.5".to_owned())));
        assert!(row.contains(&("lon".to_owned(), "13.4".to_owned())));
        for fields in ["", "lat: ''\nlon: ''\n"] {
            let row = coordinates(fields);
            assert!(row.contains(&("lat".to_owned(), String::new())));
            assert!(row.contains(&("lon".to_owned(), String::new())));
        }
    }

    #[test]
    #[should_panic(expected = "lat/lon")]
    fn rejects_unpaired_coordinates() {
        coordinates("lat: '52.5'\n");
    }

    #[test]
    #[should_panic(expected = "ungültige Koordinate")]
    fn rejects_non_numeric_coordinates() {
        coordinates("lat: 'unknown'\nlon: '13.4'\n");
    }

    #[test]
    #[should_panic(expected = "außerhalb WGS84")]
    fn rejects_non_finite_coordinates() {
        coordinates("lat: 'NaN'\nlon: '13.4'\n");
    }

    #[test]
    #[should_panic(expected = "außerhalb WGS84")]
    fn rejects_out_of_range_coordinates() {
        coordinates("lat: '52.5'\nlon: '181'\n");
    }

    #[test]
    #[should_panic(expected = "unbekannter Key")]
    fn still_rejects_unknown_keys() {
        coordinates("latitude: '52.5'\n");
    }
}
