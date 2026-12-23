SELECT
    run.* EXCLUDE (fingerprints),
    summary.sessions AS sessions_replayed,
    summary.* EXCLUDE (run_date, run_id, sessions),
    skew.passes AS skew_passes,
    skew.seen_passes AS skew_seen_passes,
    skew.visits AS skew_visits,
    skew.unmatched_visits AS skew_unmatched_visits,
    skew.seen AS skew_seen,
    skew.seen_low AS skew_seen_low,
    skew.seen_high AS skew_seen_high,
    skew.unmatched AS skew_unmatched,
    skew.unmatched_low AS skew_unmatched_low,
    skew.unmatched_high AS skew_unmatched_high,
    skew.offset_p10 AS skew_offset_p10,
    skew.offset_median AS skew_offset_median,
    skew.offset_p90 AS skew_offset_p90
FROM evaluation_run_v7 AS run
JOIN evaluation_summary_v3 AS summary
    USING (run_id)
LEFT JOIN evaluation_skew_v2 AS skew
    USING (run_id)
ORDER BY run.started_at;
