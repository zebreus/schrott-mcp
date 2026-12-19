//! VHM's numeric and after-analysis observations both use the same atomic
//! source writer. Do not let the generic per-price acceptance loop see them.

use chrono::{DateTime, Utc};
use schrott_mcp_store::{
    public::{VhmContact, VhmQuote, VhmSludge, VhmSnapshot},
    PublicDb,
};

use super::{
    handlers::vhm_hartmetall as handler, HandlerOutcome, RecordSummary, CANARY_JUMP_RATIO,
};
use crate::IngestError;

pub(super) fn record_snapshot(
    public: &PublicDb,
    outcome: &HandlerOutcome,
    now: &DateTime<Utc>,
) -> Result<RecordSummary, IngestError> {
    let bad = |detail: &str| IngestError::Parse {
        url: handler::API_URL.to_owned(),
        detail: detail.to_owned(),
    };
    if outcome.fetch_url != handler::API_URL
        || outcome.status_code != 200
        || outcome.byte_len == 0
        || !outcome.website_alive
        || !outcome.skipped_labels.is_empty()
    {
        return Err(bad("incomplete VHM API observation"));
    }
    let published_at = outcome
        .published_at
        .as_deref()
        .ok_or_else(|| bad("missing VHM source date"))?;
    let sludge = match (
        outcome.skip_price_acceptances,
        outcome.acceptances.as_slice(),
    ) {
        (false, []) if outcome.prices.len() == 5 => VhmSludge::Numeric,
        (true, [a])
            if outcome.prices.len() == 4
                && a.material == "hartmetall"
                && a.label == "Hartmetallschlamm"
                && a.conditions == handler::SLUDGE_REQUEST_CONDITIONS =>
        {
            VhmSludge::AfterAnalysis
        }
        _ => return Err(bad("invalid VHM sludge acceptance")),
    };
    let mut quotes = Vec::with_capacity(outcome.prices.len());
    for p in &outcome.prices {
        if p.material != "hartmetall" || p.currency != "EUR" || p.unit != "EUR/kg" {
            return Err(bad("wrong VHM price material, currency or unit"));
        }
        let minimum = match (p.price_kind, p.price_min, p.price_max, p.confidence) {
            ("exact", None, None, Some(confidence)) if confidence == 1.0 => None,
            ("range", Some(minimum), Some(maximum), Some(confidence))
                if maximum == p.price && confidence == 0.5 =>
            {
                Some(minimum)
            }
            _ => return Err(bad("invalid VHM price range or confidence")),
        };
        quotes.push(VhmQuote {
            variant: p.variant.as_ref(),
            label: &p.label,
            price: p.price,
            minimum,
        });
    }
    // Preserve the generic writer's price-jump warning. This read only
    // informs diagnostics; the store rechecks its actual preimage under lock.
    let before = public
        .find_trader_id(handler::SLUG)
        .ok()
        .flatten()
        .and_then(|id| public.current_prices_from(id, handler::API_URL).ok())
        .unwrap_or_default();
    let info = &outcome.trader_info;
    let retired = public
        .record_vhm_snapshot(&VhmSnapshot {
            quotes: &quotes,
            sludge,
            published_at,
            observed_at: &now.to_rfc3339(),
            contact: VhmContact {
                street: &info.street,
                postcode: &info.postcode,
                city: &info.city,
                phone: &info.phone,
                email: &info.email,
            },
        })
        .map_err(|source| IngestError::Catalog {
            what: "VHM source snapshot",
            name: handler::SLUG.to_owned(),
            source,
        })?;
    if retired != 0 {
        tracing::info!(
            slug = handler::SLUG,
            retired,
            "VHM Schlamm quote retired from Current"
        );
    }
    let canaries = before
        .iter()
        .filter(|p| p.currency == "EUR" && p.unit == "EUR/kg" && p.price > 0.0)
        .filter_map(|p| {
            let new = quotes.iter().find(|q| q.variant == p.variant.as_str())?;
            let ratio = new.price / p.price;
            (ratio >= CANARY_JUMP_RATIO || ratio <= 1.0 / CANARY_JUMP_RATIO).then(|| {
                format!(
                    "Preissprung hartmetall ({}): {:.3} -> {:.3} (x{:.1})",
                    new.variant, p.price, new.price, ratio
                )
            })
        })
        .collect();
    Ok(RecordSummary {
        recorded: quotes.len() as i64,
        accepted: outcome.acceptances.len(),
        canaries,
        ..RecordSummary::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        test_support::TempDbDir,
        traders::{record, record_outcome, RecordOutcome, ScrapedPrice, TraderInfo},
    };
    use schrott_mcp_store::InternalDb;

    const FIRST: &str = "2026-12-17T02:25:00Z";
    const NEXT: &str = "2026-12-18T02:25:00Z";
    const FIXTURE: &str = include_str!("handlers/fixtures/vhm-preise-aktuell-20261218.json");

    fn setup() -> (TempDbDir, PublicDb, InternalDb) {
        let dir = TempDbDir::new("vhm-record-boundary");
        let public = PublicDb::open(dir.path()).unwrap();
        let internal = InternalDb::open(dir.path()).unwrap();
        let fixture_conn = rusqlite::Connection::open(dir.path().join("public.db")).unwrap();
        fixture_conn
            .execute(
                "INSERT INTO traders(id,slug,name,first_seen_at,updated_at) VALUES
             (31,?1,'VHM','2026-10-01T00:00:00Z','2026-10-01T00:00:00Z'),
             (32,'foreign-trader','Foreign','2026-10-01T00:00:00Z','2026-10-01T00:00:00Z')",
                [handler::SLUG],
            )
            .unwrap();
        fixture_conn
            .execute_batch(
                "INSERT INTO materials(id,slug,name_de,unit,updated_at) VALUES
             (41,'hartmetall','Hartmetall','EUR/kg','2026-10-01T00:00:00Z'),
             (42,'kupfer-millberry','Millberry','EUR/kg','2026-10-01T00:00:00Z');",
            )
            .unwrap();
        (dir, public, internal)
    }

    // Only the preceding numeric states are synthetic. For the inquiry use
    // the API parser's actual prices, conditions and source date together.
    fn numeric_observation() -> HandlerOutcome {
        let rows = [
            ("Wendeschneidplatten", "Wendeschneidplatten", 54.0, 62.0),
            ("gemischt", "Hartmetall gemischt", 52.5, 60.5),
            ("VHM-Fräser & Bohrer", "VHM-Fräser & VHM-Bohrer", 54.0, 62.0),
            ("Widia", "Widia", 50.0, 58.0),
            ("Schlamm", "Hartmetallschlamm", 32.0, 40.0),
        ];
        with_transport(HandlerOutcome {
            prices: rows
                .into_iter()
                .map(|(variant, label, min, max)| ScrapedPrice {
                    material: "hartmetall",
                    variant: variant.into(),
                    label: label.to_owned(),
                    price: max,
                    currency: "EUR",
                    unit: "EUR/kg",
                    price_kind: "range",
                    price_min: Some(min),
                    price_max: Some(max),
                    confidence: Some(0.5),
                })
                .collect(),
            published_at: Some("2026-12-04".to_owned()),
            ..Default::default()
        })
    }

    fn with_transport(parsed: HandlerOutcome) -> HandlerOutcome {
        HandlerOutcome {
            trader_info: TraderInfo {
                street: "Grünenplatzstraße 1a".to_owned(),
                postcode: "42899".to_owned(),
                city: "Remscheid".to_owned(),
                phone: "017670524959".to_owned(),
                email: "info@vhm-hartmetall.de".to_owned(),
            },
            website_alive: true,
            fetch_url: handler::API_URL.to_owned(),
            status_code: 200,
            byte_len: FIXTURE.len(),
            ..parsed
        }
    }

    fn time(raw: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(raw)
            .unwrap()
            .with_timezone(&Utc)
    }

    fn state(db: &PublicDb) -> [Vec<Vec<serde_json::Value>>; 5] {
        [
            "SELECT * FROM prices ORDER BY id",
            "SELECT * FROM current_prices ORDER BY trader_id,material_id,variant",
            "SELECT * FROM trader_materials ORDER BY trader_id,material_id",
            "SELECT * FROM traders ORDER BY id",
            "SELECT * FROM vhm_hartmetall_snapshots ORDER BY trader_id,material_id",
        ]
        .map(|sql| db.query_sql(sql).unwrap().rows)
    }

    #[tokio::test]
    async fn vhm_record_dispatch_accepts_fixed_tiered_and_inquiry_states() {
        let (_dir, public, internal) = setup();
        let mut fixed = numeric_observation();
        fixed.published_at = Some("2026-10-05".to_owned());
        for (price, amount) in fixed.prices.iter_mut().zip([53.0, 50.0, 53.0, 50.0, 28.0]) {
            price.price = amount;
            price.price_kind = "exact";
            price.price_min = None;
            price.price_max = None;
            price.confidence = Some(1.0);
        }
        let r = record(
            &public,
            &internal,
            handler::SLUG,
            &fixed,
            &time("2026-10-08T02:25:00Z"),
        )
        .await
        .unwrap();
        assert_eq!((r.recorded, r.accepted), (5, 0));
        assert_eq!(
            public.existing_acceptance(31, 41).unwrap(),
            Some((true, String::new()))
        );
        let numeric = numeric_observation();
        let r = record(&public, &internal, handler::SLUG, &numeric, &time(FIRST))
            .await
            .unwrap();
        assert_eq!((r.recorded, r.accepted), (5, 0));
        let old_sludge = public
            .current_price_for(31, 41, "Schlamm")
            .unwrap()
            .unwrap();
        assert_eq!(
            (old_sludge.price, old_sludge.price_min, old_sludge.price_max),
            (40.0, Some(32.0), Some(40.0))
        );
        let old_widia = public.current_price_for(31, 41, "Widia").unwrap().unwrap();
        assert_eq!((old_widia.price_min, old_widia.price), (Some(50.0), 58.0));
        let inquiry = with_transport(handler::parse_api(FIXTURE).unwrap());
        let r = record_outcome(
            &public,
            &internal,
            handler::SLUG,
            &RecordOutcome::Observation(inquiry),
            &time(NEXT),
        )
        .await
        .unwrap();
        assert_eq!((r.recorded, r.accepted), (4, 1));
        assert!(public
            .current_price_for(31, 41, "Schlamm")
            .unwrap()
            .is_none());
        assert_eq!(
            public.existing_acceptance(31, 41).unwrap(),
            Some((true, handler::SLUDGE_REQUEST_CONDITIONS.to_owned()))
        );
        assert_eq!(
            public.price_history(31, 41, "Schlamm", 10).unwrap()[0],
            old_sludge
        );
        assert_eq!(
            public
                .current_prices_from(31, handler::API_URL)
                .unwrap()
                .len(),
            4
        );
        for (variant, min, max) in [
            ("Wendeschneidplatten", 54.0, 62.0),
            ("gemischt", 52.5, 60.5),
            ("VHM-Fräser & Bohrer", 54.0, 62.0),
            ("Widia", 54.0, 62.0),
        ] {
            let row = public.current_price_for(31, 41, variant).unwrap().unwrap();
            assert_eq!(row.variant, variant);
            assert_eq!((row.price_min, row.price_max), (Some(min), Some(max)));
            assert_eq!(row.price, max);
            assert_eq!(row.unit, "EUR/kg");
            assert_eq!(row.published_at.as_deref(), Some("2026-12-16"));
        }
        assert_eq!(
            public.price_history(31, 41, "Widia", 10).unwrap()[1],
            old_widia
        );
        assert!(r.skipped.is_empty());
    }

    #[tokio::test]
    async fn vhm_record_dispatch_rejects_malformed_or_wrong_scope_atomically() {
        let (_dir, public, internal) = setup();
        let before = state(&public);
        let valid = with_transport(handler::parse_api(FIXTURE).unwrap());
        let cases: [(&str, fn(&mut HandlerOutcome)); 29] = [
            ("page URL", |o| o.fetch_url = handler::URL.to_owned()),
            ("HTTP error", |o| o.status_code = 502),
            ("HTTP partial content", |o| o.status_code = 206),
            ("missing body", |o| o.byte_len = 0),
            ("no successful scrape", |o| o.website_alive = false),
            ("skipped grade", |o| {
                o.skipped_labels.push("unknown".to_owned())
            }),
            ("missing date", |o| o.published_at = None),
            ("bad date", |o| {
                o.published_at = Some("2026-12-32".to_owned())
            }),
            ("future date", |o| {
                o.published_at = Some("2026-12-19".to_owned())
            }),
            ("missing Impressum", |o| {
                o.trader_info = TraderInfo::default()
            }),
            ("wrong postcode", |o| {
                o.trader_info.postcode = "123X7".to_owned()
            }),
            ("unconditional inquiry", |o| {
                o.skip_price_acceptances = false
            }),
            ("missing acceptance", |o| o.acceptances.clear()),
            ("two acceptances", |o| {
                o.acceptances.push(o.acceptances[0].clone())
            }),
            ("unscoped acceptance", |o| {
                o.acceptances[0].conditions = "Preis nach Analyse".to_owned()
            }),
            ("wrong acceptance label", |o| {
                o.acceptances[0].label = "Schlamm".to_owned()
            }),
            ("wrong acceptance material", |o| {
                o.acceptances[0].material = "kupfer-millberry"
            }),
            ("wrong price material", |o| {
                o.prices[0].material = "kupfer-millberry"
            }),
            ("wrong unit", |o| o.prices[0].unit = "EUR/t"),
            ("wrong currency", |o| o.prices[0].currency = "USD"),
            ("contradictory maximum", |o| {
                o.prices[0].price_max = Some(120.0)
            }),
            ("duplicate variant", |o| {
                let variant = o.prices[0].variant.clone();
                o.prices[1].variant = variant;
            }),
            ("wrong grade label", |o| {
                o.prices[0].label = "Unbekannt".to_owned()
            }),
            ("negative amount", |o| {
                o.prices[0].price = -1.0;
                o.prices[0].price_min = Some(-2.0);
                o.prices[0].price_max = Some(-1.0);
            }),
            ("NaN exact amount", |o| {
                o.prices[0].price_kind = "exact";
                o.prices[0].price = f64::NAN;
                o.prices[0].price_min = None;
                o.prices[0].price_max = None;
                o.prices[0].confidence = Some(1.0);
            }),
            ("infinite exact amount", |o| {
                o.prices[0].price_kind = "exact";
                o.prices[0].price = f64::INFINITY;
                o.prices[0].price_min = None;
                o.prices[0].price_max = None;
                o.prices[0].confidence = Some(1.0);
            }),
            ("inverted range", |o| o.prices[0].price_min = Some(100.0)),
            ("missing price", |o| {
                o.prices.pop();
            }),
            ("numeric sludge in an inquiry", |o| {
                o.prices.push(numeric_observation().prices.pop().unwrap());
            }),
        ];
        for (name, mutate) in cases {
            let mut outcome = valid.clone();
            mutate(&mut outcome);
            let result = record(&public, &internal, handler::SLUG, &outcome, &time(NEXT)).await;
            assert!(result.is_err(), "accepted {name}");
            assert_eq!(state(&public), before, "wrote unexpectedly for {name}");
        }
        assert!(
            record(&public, &internal, "foreign-trader", &valid, &time(NEXT))
                .await
                .is_err()
        );
        assert_eq!(state(&public), before);
    }
}
