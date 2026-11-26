, exposed AS (SELECT variant, count(*) AS exposed FROM exposures GROUP BY variant),
measured AS (SELECT variant, count(*) AS lcp_n, sum(ms) AS lcp_sum FROM lcp GROUP BY variant),
viewed AS (
    SELECT v.variant, count(*) AS page_views, count(l.pv) AS measured_views
    FROM views v
    LEFT JOIN (SELECT DISTINCT pv FROM lcp) l ON l.pv = v.pv
    GROUP BY v.variant
)
SELECT variant,
       coalesce(exposed, 0)::bigint AS exposed,
       coalesce(page_views, 0)::bigint AS page_views,
       coalesce(measured_views, 0)::bigint AS measured_views,
       coalesce(lcp_n, 0)::bigint AS lcp_n,
       coalesce(lcp_sum, 0)::double precision AS lcp_sum
FROM exposed
FULL JOIN viewed USING (variant)
LEFT JOIN measured USING (variant)
ORDER BY variant
