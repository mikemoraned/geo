import datetime

import pyarrow as pa
import pytest

import lookout_medallion

def episode_table(session_indexes):
    rows = len(session_indexes)
    return pa.table(
        {
            "session_index": pa.array(session_indexes, pa.uint32()),
            "crossing_compact_id": pa.array(range(1, rows + 1), pa.uint32()),
            "start_offset_ms": pa.array([0] * rows, pa.uint32()),
            "path": pa.array(["candidate_pass,out_of_reach"] * rows, pa.string()),
            "gaps_ms": pa.array([[10_000]] * rows, pa.list_(pa.uint32())),
        }
    )


def write(store, session_indexes, run_id="00000000-0000-0000-0000-000000000001", run_date="2026-11-06"):
    return lookout_medallion.write_gold(
        "evaluation_episode_v1",
        episode_table(session_indexes),
        run_date=run_date,
        run_id=run_id,
        root=str(store),
    )


def query(store, sql):
    return pa.table(lookout_medallion.query_gold(sql, root=str(store)))


def test_a_written_run_is_read_back_with_its_date_and_id(store):
    written = write(store, [0, 1])

    assert (written.rows, written.partitions_written, written.partitions_removed) == (2, 1, 0)
    assert (
        store / "gold/evaluation_episode_v1/run_date=2026-11-06/run_id=00000000-0000-0000-0000-000000000001/part-0.parquet"
    ).exists()
    assert query(
        store,
        "SELECT run_date, run_id, session_index FROM evaluation_episode_v1 ORDER BY session_index",
    ).to_pylist() == [
        {"run_date": "2026-11-06", "run_id": "00000000-0000-0000-0000-000000000001", "session_index": 0},
        {"run_date": "2026-11-06", "run_id": "00000000-0000-0000-0000-000000000001", "session_index": 1},
    ]


def test_a_query_picks_one_run_by_its_id(store):
    write(store, [0], run_id="00000000-0000-0000-0000-000000000001")
    write(store, [1, 2], run_id="00000000-0000-0000-0000-000000000002", run_date="2026-11-07")

    picked = query(store, "SELECT session_index FROM evaluation_episode_v1 WHERE run_id = '00000000-0000-0000-0000-000000000002'")

    assert sorted(picked.column("session_index").to_pylist()) == [1, 2]


def test_a_run_written_again_is_refused(store):
    write(store, [0])

    with pytest.raises(ValueError, match="already holds run 00000000-0000-0000-0000-000000000001"):
        write(store, [1], run_date="2026-11-07")


def test_a_dataset_gold_does_not_hold_is_refused(store):
    with pytest.raises(ValueError, match="no gold dataset named `train_session_v4`"):
        lookout_medallion.write_gold(
            "train_session_v4",
            episode_table([0]),
            run_date="2026-11-06",
            run_id="00000000-0000-0000-0000-000000000001",
            root=str(store),
        )


def test_a_run_date_that_is_not_a_date_is_refused(store):
    with pytest.raises(ValueError, match="run_date"):
        write(store, [0], run_date="6 November")


def test_a_table_lacking_a_column_of_the_dataset_is_refused(store):
    with pytest.raises(ValueError):
        lookout_medallion.write_gold(
            "evaluation_episode_v1",
            episode_table([0]).drop_columns(["path"]),
            run_date="2026-11-06",
            run_id="00000000-0000-0000-0000-000000000001",
            root=str(store),
        )


def test_a_table_holding_a_column_the_dataset_does_not_define_is_refused(store):
    table = episode_table([0])
    with pytest.raises(ValueError, match="run_id"):
        lookout_medallion.write_gold(
            "evaluation_episode_v1",
            table.append_column("run_id", pa.array(["abc"] * table.num_rows, pa.string())),
            run_date="2026-11-06",
            run_id="00000000-0000-0000-0000-000000000001",
            root=str(store),
        )


def test_a_query_of_a_gold_dataset_never_written_is_refused(store):
    with pytest.raises(ValueError, match="evaluation_summary_v3"):
        query(store, "SELECT * FROM evaluation_summary_v3")


def test_a_duration_is_read_back_as_a_millisecond_duration(store):
    lookout_medallion.write_gold(
        "evaluation_skew_v2",
        pa.table(
            {
                "sessions": pa.array([1], pa.uint64()),
                "passes": pa.array([1], pa.uint64()),
                "visits": pa.array([1], pa.uint64()),
                "seen_passes": pa.array([1], pa.uint64()),
                "unmatched_visits": pa.array([0], pa.uint64()),
                "seen": pa.array([1.0], pa.float64()),
                "seen_low": pa.array([1.0], pa.float64()),
                "seen_high": pa.array([1.0], pa.float64()),
                "unmatched": pa.array([0.0], pa.float64()),
                "unmatched_low": pa.array([0.0], pa.float64()),
                "unmatched_high": pa.array([0.0], pa.float64()),
                "offset_p10": pa.array([datetime.timedelta(seconds=-10)], pa.duration("ms")),
                "offset_median": pa.array(
                    [datetime.timedelta(milliseconds=-5_250)], pa.duration("ms")
                ),
                "offset_p90": pa.array([None], pa.duration("ms")),
            }
        ),
        run_date="2026-11-06",
        run_id="00000000-0000-0000-0000-000000000001",
        root=str(store),
    )

    read = query(store, "SELECT offset_p10, offset_median, offset_p90 FROM evaluation_skew_v2")

    assert read.schema.field("offset_median").type == pa.duration("ms")
    assert read.to_pylist() == [
        {
            "offset_p10": datetime.timedelta(seconds=-10),
            "offset_median": datetime.timedelta(milliseconds=-5_250),
            "offset_p90": None,
        }
    ]
