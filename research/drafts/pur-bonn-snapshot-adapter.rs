//! UNCOMPILED DESIGN DRAFT, not wired into the application.
//! The proposed store method is not implemented yet. This preserves preparation
//! work interrupted by the agent usage limit; it is not a tested correction.
//! Bonn-owned PUR tariff: prepare all fallible catalog work before the store's
//! proposed atomic location/mapping cutover.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use schrott_mcp_store::{NewPrice, PublicDb};

use super::{
    handlers::pur_umwelt_bonn, normalize_unit, HandlerOutcome, RecordSummary, CANARY_JUMP_RATIO,
    MAP_VERSION, MATERIAL_FALLBACKS,
};
use crate::IngestError;

pub(super) fn record_snapshot(
    public: &PublicDb,
    outcome: &HandlerOutcome,
    now: &DateTime<Utc>,
) -> Result<RecordSummary, IngestError> {
    let parse_error = |detail: &str| IngestError::Parse {
        url: pur_umwelt_bonn::URL.to_owned(),
        detail: detail.to_owned(),
    };
    let catalog_error = |source| IngestError::Catalog {
        what: "PUR Bonn source snapshot",
        name: pur_umwelt_bonn::SLUG.to_owned(),
        source,
    };
    if outcome.fetch_url != pur_umwelt_bonn::URL
        || !(200..300).contains(&outcome.status_code)
        || outcome.prices.len() != 25
        || outcome.skip_price_acceptances
        || !outcome.acceptances.is_empty()
        || !outcome.trader_info.is_empty()
    {
        return Err(parse_error("invalid or incomplete PUR Bonn snapshot"));
    }
    // A cutover must not infer the source date from a price difference or clock.
    let published = outcome
        .published_at
        .as_deref()
        .ok_or_else(|| parse_error("PUR Bonn source date is missing"))?;
    let publication = DateTime::parse_from_rfc3339(published)
        .map_err(|_| parse_error("PUR Bonn source date is invalid"))?;
    if publication > *now {
        return Err(parse_error("PUR Bonn source date is in the future"));
    }
    let trader = public
        .find_trader_id(pur_umwelt_bonn::SLUG)
        .map_err(&catalog_error)?
        .ok_or_else(|| parse_error("PUR Bonn trader is missing"))?;
    let now_s = now.to_rfc3339();
    let extra = serde_json::json!({
        "map_v": MAP_VERSION,
        "published_at_basis": "page_stated"
    })
    .to_string();
    let mut prepared = Vec::with_capacity(outcome.prices.len());
    let mut acceptances = BTreeMap::new();
    let mut canaries = Vec::new();
    for price in &outcome.prices {
        let material = public
            .find_material_id(price.material)
            .map_err(&catalog_error)?
            .ok_or_else(|| parse_error("PUR Bonn catalog material is missing"))?;
        let (amount, minimum, maximum, unit) = normalize_unit(
            public,
            material,
            price.price,
            price.price_min,
            price.price_max,
            price.unit,
        )?;
        if let Some(previous) = public
            .current_price_for(trader, material, price.variant.as_ref())
            .map_err(&catalog_error)?
        {
            if previous.unit == unit
                && previous.currency == price.currency
                && previous.price > 0.0
            {
                let ratio = amount / previous.price;
                if ratio >= CANARY_JUMP_RATIO || ratio <= 1.0 / CANARY_JUMP_RATIO {
                    canaries.push(format!(
                        "Preissprung {} ({}): {} -> {} {}",
                        price.material, price.variant, previous.price, amount, unit
                    ));
                }
            }
        }
        prepared.push((material, amount, minimum, maximum, unit));
        // Match normal recorder ordering, including a later direct write
        // replacing an earlier fallback and vice versa.
        acceptances.insert(material, String::new());
        for (_, targets) in MATERIAL_FALLBACKS
            .iter()
            .filter(|(source, _)| *source == price.material)
        {
            for target in *targets {
                let fallback = public
                    .find_material_id(target)
                    .map_err(&catalog_error)?
                    .ok_or_else(|| parse_error("PUR Bonn fallback material is missing"))?;
                acceptances.insert(fallback, format!("Annahme via {}-Ankauf", price.material));
            }
        }
    }
    let rows: Vec<_> = outcome
        .prices
        .iter()
        .zip(&prepared)
        .map(|(price, (material, amount, minimum, maximum, unit))| NewPrice {
            trader_id: trader,
            material_id: *material,
            variant: price.variant.as_ref(),
            price: *amount,
            currency: price.currency,
            unit,
            price_kind: price.price_kind,
            price_min: *minimum,
            price_max: *maximum,
            confidence: price.confidence,
            source_type: "haendler_angabe",
            published: true,
            source_url: pur_umwelt_bonn::URL,
            observed_at: &now_s,
            published_at: Some(published),
            valid_from: None,
            valid_to: None,
            notes: &price.label,
            extra_json: &extra,
            ingested_at: &now_s,
        })
        .collect();
    let acceptances: Vec<_> = acceptances.into_iter().collect();
    public
        .record_pur_bonn_snapshot(&rows, &acceptances)
        .map_err(catalog_error)?;
    Ok(RecordSummary {
        recorded: rows.len() as i64,
        accepted: 0,
        skipped: outcome.skipped_labels.clone(),
        canaries,
    })
}
