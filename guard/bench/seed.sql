-- Benchmark data only (never mixed with real events): :n page views per size, half per arm, 10% lose their LCP.
DELETE FROM experimentation_sdkexperimentationevent WHERE environment_key = 'bench-' || :'n';
INSERT INTO experimentation_sdkexperimentationevent (environment_key, event, feature_name, "timestamp", identifier, value, metadata)
SELECT 'bench-' || :'n', e.event, e.feature, timestamptz '2026-11-26 04:00Z' + (g || ' seconds')::interval + e.lag,
       'v' || g, e.value, json_build_object('pv', 'pv' || g, 'flag', 'f', 'variant', CASE WHEN g % 2 = 0 THEN 'control' ELSE 'ssr' END)::text
FROM generate_series(1, :n) g
CROSS JOIN LATERAL (VALUES
    ('page_view', NULL, '1', interval '0'),
    ('$flag_exposure', 'f', CASE WHEN g % 2 = 0 THEN 'control' ELSE 'ssr' END, interval '5 seconds'),
    ('lcp_ms', NULL, (1000 + (g * 7919) % 4000)::text, interval '5 seconds')
) AS e(event, feature, value, lag)
WHERE NOT (e.event = 'lcp_ms' AND g % 10 = 0);
ANALYZE experimentation_sdkexperimentationevent;
