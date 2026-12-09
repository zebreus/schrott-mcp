-- Discover material names and grades before selecting a specific slug.
SELECT slug, name_de, category, unit
FROM materials
WHERE name_de LIKE '%Kupfer%'
ORDER BY name_de
LIMIT 30;

-- Find traders, keeping uncertain/closed status visible.
SELECT slug, name, city, postcode, status, website,
       dropoff_json, pickup_json
FROM traders
WHERE city = 'Berlin'
ORDER BY name
LIMIT 30;

-- Compare exact observations within one known catalog grade and unit.
-- Inspect variant and conditions before claiming the rows are comparable.
SELECT trader_slug, trader, city, material, variant, price, currency, unit,
       price_kind, source_url, published_at, observed_at, valid_from, valid_to
FROM v_current_prices
WHERE material_slug = 'kupfer-millberry'
  AND price_kind = 'exact'
  AND currency = 'EUR' AND unit = 'EUR/kg'
  AND (valid_from IS NULL OR julianday(valid_from) <= julianday('now'))
  AND (valid_to IS NULL OR julianday(valid_to) >= julianday('now'))
ORDER BY price DESC, trader_slug, variant
LIMIT 20;

-- Inspect acceptance separately; a missing row is unknown.
SELECT t.slug, t.name, t.status, m.slug AS material_slug,
       a.accepts, a.conditions, a.valid_from, a.valid_to, a.observed_at
FROM trader_materials a
JOIN traders t ON t.id = a.trader_id
JOIN materials m ON m.id = a.material_id
WHERE t.city = 'Berlin' AND m.slug = 'kupfer-millberry'
ORDER BY t.name
LIMIT 30;

-- Historical observations retain the trader's grade and date provenance.
-- Correction reasons annotate retained observations; they are not valid offers
-- for the original material/location merely because their history is retained.
-- Replace the discovered trader slug before running a real history lookup.
SELECT t.slug, m.slug AS material_slug, p.variant, p.price, p.unit,
       p.price_kind, p.observed_at, p.published_at, p.source_url,
       p.notes, json_extract(p.extra_json, '$.published_at_basis') AS date_basis,
       c.correction_kind, c.reason AS correction_reason
FROM prices p
JOIN traders t ON t.id = p.trader_id
JOIN materials m ON m.id = p.material_id
LEFT JOIN pur_bonn_price_corrections c ON c.price_id = p.id
WHERE t.slug = 'replace-with-discovered-trader-slug'
  AND m.slug = 'kupfer-millberry'
ORDER BY p.observed_at DESC, p.id DESC
LIMIT 50;
