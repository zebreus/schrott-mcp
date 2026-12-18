// Included only inside recording.rs's #[cfg(test)] module.
#[tokio::test]
async fn reviewed_20261218_all_request_capture_preserves_typed_price_history() {
    use serde_json::{json, Value};

    const BEFORE: &str = include_str!("../fixtures/mkm-overview-20261122-sanitized.html");
    const ALL_REQUEST: &str =
        include_str!("../fixtures/mkm-overview-20261218-all-request-sanitized.html");
    const AT: &str = "2026-12-18T02:00:00.000000000+00:00";
    const PAGE_DATE: &str = "2026-12-16T00:00:00+00:00";
    let oracle: Value = serde_json::from_str(include_str!(
        "../fixtures/mkm-reviewed-mapping-oracle-20261124.json"
    ))
    .unwrap();
    let parse = |html: &str| {
        let snapshot = super::super::overview::parse(html, LIVE_IMP, 200).unwrap();
        assert!(
            snapshot.diagnostics.is_empty(),
            "{:?}",
            snapshot.diagnostics
        );
        assert!(snapshot.outcome.skipped_labels.is_empty());
        assert_eq!(snapshot.articles.len(), 61);
        snapshot
    };
    let (_dir, db, internal, _) = setup("mkm-reviewed-forty-seven-to-all-request");
    let tid = db.find_trader_id(SLUG).unwrap().unwrap();
    // Fixed observation times for the test, not the capture/page dates.
    let before_at = DateTime::parse_from_rfc3339("2026-11-24T18:00:00+00:00")
        .unwrap()
        .with_timezone(&Utc);
    let request_at = DateTime::parse_from_rfc3339(AT)
        .unwrap()
        .with_timezone(&Utc);
    let before = parse(BEFORE);
    for (name, request_only) in [("numeric", false), ("request", true)] {
        let ids: BTreeSet<_> = before
            .articles
            .iter()
            .filter(|article| article.request_only == request_only)
            .map(|article| article.article.as_str())
            .collect();
        let reviewed: BTreeSet<_> = oracle["partition"][name]
            .as_array()
            .unwrap()
            .iter()
            .map(|id| id.as_str().unwrap())
            .collect();
        assert_eq!(ids, reviewed, "wrong baseline {name} partition");
    }
    let summary = commit(&db, &internal, before, before_at).await.unwrap();
    assert_eq!((summary.recorded, summary.accepted), (47, 14));
    let initial_current = db.current_prices_from(tid, URL).unwrap();
    assert_eq!(initial_current.len(), 47);
    for id in oracle["partition"]["numeric"].as_array().unwrap() {
        let mapping = &oracle["expected"][id.as_str().unwrap()];
        let row = current(
            &db,
            mapping[0].as_str().unwrap(),
            mapping[1].as_str().unwrap(),
        )
        .expect("reviewed numeric article must have a current quote");
        let extra: Value = serde_json::from_str(&row.extra_json).unwrap();
        assert_eq!(row.source_url, URL);
        assert_eq!(extra["snapshot_owner"], OWNER);
        assert_eq!(&extra["article"]["article"], id);
    }

    let evidence = || {
        [
            "prices",
            "current_prices",
            "source_article_snapshots",
            "trader_materials",
            "article_acceptance_owners",
        ]
        .map(|table| {
            db.query_sql(&format!("SELECT * FROM {table} ORDER BY rowid"))
                .unwrap()
                .rows
        })
    };
    let [old_prices, _, old_ledger, _, _] = evidence();
    assert_eq!((old_prices.len(), old_ledger.len()), (47, 1));

    let requests = parse(ALL_REQUEST);
    assert_eq!(requests.report()["groups"], 8);
    assert_eq!(requests.page_change_date.as_deref(), Some(PAGE_DATE));
    assert!(requests.outcome.prices.is_empty());
    assert_eq!(requests.outcome.acceptances.len(), 61);
    let mut articles: Vec<_> = requests.articles.iter().collect();
    articles.sort_by_key(|article| &article.article);
    let mut expected_conditions: BTreeMap<_, Vec<_>> = BTreeMap::new();
    let mut expected_articles = Vec::new();
    for article in articles {
        let id = article.article.as_str();
        let material = article.material.unwrap();
        assert_eq!(json!([material, article.variant]), oracle["expected"][id]);
        assert_eq!(article.price_cell, "auf Anfrage", "{id}");
        assert!(article.request_only && !article.flat_quote, "{id}");
        assert!(article.price_eur_per_kg.is_none(), "{id}");
        assert!(article.minimum_for_upper_bound_kg.is_none(), "{id}");
        assert!(article.tiers.is_empty(), "{id}");
        assert!(article.product_change_date.is_none(), "{id}");
        assert_eq!(article.product_change_text, "–", "{id}");
        let condition = format!(
            "{}; auf Anfrage; Artikel {id}; {}",
            article.label, article.url
        );
        assert_eq!(
            requests
                .outcome
                .acceptances
                .iter()
                .filter(|a| {
                    a.material == material && a.label == article.label && a.conditions == condition
                })
                .count(),
            1,
            "missing or duplicate source acceptance for {id}"
        );
        // Express the stored request contract independently of Article's serializer.
        let mut semantic = json!({
            "article": id, "group": article.group, "label": article.label, "url": article.url,
            "material": material, "variant": article.variant, "price_cell": "auf Anfrage",
            "request_only": true, "price_eur_per_kg": null, "minimum_for_upper_bound_kg": null,
            "tiers": [], "product_change_date": null
        });
        expected_conditions
            .entry(material)
            .or_default()
            .push(semantic.clone());
        semantic["product_change_text"] = json!("–");
        expected_articles.push(semantic);
    }
    assert_eq!(expected_conditions.len(), 40);

    let summary = commit(&db, &internal, requests, request_at).await.unwrap();
    assert_eq!((summary.recorded, summary.accepted), (0, 61));
    assert!(summary.skipped.is_empty() && summary.canaries.is_empty());
    let after = evidence();
    let [prices, current_rows, ledgers, acceptances, owners] = &after;
    assert_eq!(
        prices, &old_prices,
        "every stored price field must survive unchanged"
    );
    assert!(
        current_rows.is_empty(),
        "same-source quotes must not stay current"
    );
    assert_eq!(ledgers.len(), 2);
    assert_eq!(
        &ledgers[..1],
        old_ledger.as_slice(),
        "old ledger including raw JSON"
    );
    let new_row = &ledgers[1];
    assert_eq!(
        new_row[1..5],
        [json!(tid), json!(URL), json!(OWNER), json!(AT)]
    );
    let manifest: Value = serde_json::from_str(new_row[5].as_str().unwrap()).unwrap();
    assert_eq!(manifest["trader_id"], tid);
    assert_eq!(manifest["source_url"], URL);
    assert_eq!(manifest["owner"], OWNER);
    assert_eq!(manifest["observed_at"], AT);
    assert_eq!(manifest["page_change_date"], PAGE_DATE);
    assert_eq!(manifest["articles"].as_array().unwrap(), &expected_articles);

    assert_eq!((acceptances.len(), owners.len()), (40, 40));
    let joined = db
        .query_sql(
            "SELECT m.slug, tm.trader_id, tm.accepts, tm.conditions, tm.valid_from, tm.valid_to,
                tm.observed_at, tm.updated_at, o.source_url, o.owner, o.conditions, o.observed_at
         FROM trader_materials tm
         JOIN article_acceptance_owners o USING (trader_id, material_id)
         JOIN materials m ON m.id = tm.material_id",
        )
        .unwrap()
        .rows;
    for row in &joined {
        let [material, trader, accepts, raw, from, to, observed, updated, source, owner, owner_raw, owner_at] =
            row.as_slice()
        else {
            panic!("expected a complete material/owner row");
        };
        let material = material.as_str().unwrap();
        assert_eq!(*trader, tid);
        assert_eq!(*accepts, 1);
        assert!(from.is_null() && to.is_null(), "{material}");
        assert_eq!(*observed, AT);
        assert_eq!(*updated, AT);
        assert_eq!(*source, URL);
        assert_eq!(*owner, OWNER);
        assert_eq!(owner_raw, raw, "{material}");
        assert_eq!(*owner_at, AT);
        let conditions: Vec<Value> = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        assert_eq!(
            conditions,
            expected_conditions.remove(material).unwrap(),
            "{material}"
        );
    }
    assert!(
        expected_conditions.is_empty(),
        "some materials lack acceptance or ownership"
    );

    // Replaying the same observation is idempotent; stale 47/14 cannot revive a price.
    let replay = commit(&db, &internal, parse(ALL_REQUEST), request_at)
        .await
        .unwrap();
    assert_eq!((replay.recorded, replay.accepted), (0, 61));
    assert_eq!(evidence(), after);
    let error = commit(&db, &internal, parse(BEFORE), before_at)
        .await
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("late or conflicting article snapshot"),
        "{error}"
    );
    assert_eq!(evidence(), after);
}
