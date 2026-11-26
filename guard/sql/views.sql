-- Every measured page view with its arm and visitor, for the difference interval computed in the guard.
SELECT variant, identifier, ms
FROM lcp
ORDER BY variant, identifier
