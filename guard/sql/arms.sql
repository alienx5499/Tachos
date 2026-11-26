-- Shared CTEs. $1 environment key, $2 flag, $3 window start, $4 window end.
-- exposures: one row per identity with a single variant, as Flagsmith counts them (two variants = quarantined).
-- lcp: one LCP per measured page view (with its visitor), only after that identity's first exposure.
-- views: one row per page_view event of this flag, carrying the variant it rendered.
WITH exposures AS (
    SELECT identifier, min(value) AS variant, min("timestamp") AS first_exposure
    FROM experimentation_sdkexperimentationevent
    WHERE environment_key = $1 AND event = '$flag_exposure' AND feature_name = $2
      AND "timestamp" >= $3 AND "timestamp" < $4
    GROUP BY identifier
    HAVING count(DISTINCT coalesce(value, '')) = 1
),
lcp AS (
    SELECT e.variant, m.metadata::jsonb ->> 'pv' AS pv, min(m.value::double precision) AS ms, m.identifier
    FROM experimentation_sdkexperimentationevent m
    JOIN exposures e ON e.identifier = m.identifier
    WHERE m.environment_key = $1 AND m.event = 'lcp_ms'
      AND m."timestamp" >= e.first_exposure AND m."timestamp" < $4
      AND m.value ~ '^[0-9]+(\.[0-9]+)?$'
    GROUP BY e.variant, m.identifier, 2
),
views AS (
    SELECT j ->> 'pv' AS pv, min(j ->> 'variant') AS variant
    FROM (
        -- OFFSET 0 keeps this subquery apart, so each metadata text is parsed once, not once per field.
        SELECT metadata::jsonb AS j
        FROM experimentation_sdkexperimentationevent
        WHERE environment_key = $1 AND event = 'page_view'
          AND "timestamp" >= $3 AND "timestamp" < $4
        OFFSET 0
    ) AS page_views
    WHERE j ->> 'flag' = $2
    GROUP BY 1
)
