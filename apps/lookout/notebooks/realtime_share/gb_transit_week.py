# /// script
# dependencies = [
#     "altair==6.3.0",
#     "lookout-medallion",
#     "marimo>=0.26.1",
#     "polars==2.1.0",
#     "pyarrow==25.0.0",
# ]
#
# [tool.uv.sources]
# lookout-medallion = { path = "../../crates/medallion-py" }
# ///

import marimo

__generated_with = "0.25.2"
app = marimo.App(width="medium")


@app.cell
def _():
    import zipfile
    from datetime import date, timedelta

    import marimo as mo
    import altair as alt
    import polars as pl
    import pyarrow as pa

    import lookout_medallion

    return alt, date, lookout_medallion, mo, pa, pl, timedelta, zipfile


@app.cell
def _(mo):
    mo.md(r"""
    # A week of Great Britain, predicted from gb-transit's timetable

    The local UK server predicted every train in Great Britain from Monday 14 to Sunday 20 December
    2026, in 10-minute windows, from gb-transit's timetable. This notebook counts the trains and legs
    the prediction captured by mode and by hour. It then sets each day's trains against the trips the
    timetable runs that day.

    A train is one trip on one service day. Motis prefixes each trip id with its service day, and the
    rest of the id is gb-transit's own trip id.

    Timetable from [gb-transit](https://github.com/planarnetwork/gb-transit).
    """)
    return


@app.cell
def _(date, lookout_medallion, mo, pa, pl, timedelta):
    LABEL = "gb-transit-2026-12-08.route-shapes"
    GTFS = (
        mo.notebook_dir()
        / "../../../../tools/motis-server/gb/geo_data/great_britain_gtfs.zip"
    )
    WEEK = [date(2026, 12, 14) + timedelta(days=_day) for _day in range(7)]
    source = pl.DataFrame(
        pa.table(
            lookout_medallion.query_bronze(
                "SELECT * FROM motis_source_v5 WHERE label = $label AND method = 'predicted'",
                params={"label": LABEL},
            )
        )
    )
    assert source.height == 1, source
    source_id = source["source_id"].item()
    source
    return GTFS, WEEK, source_id


@app.cell
def _(mo):
    mo.md(r"""
    ## What the prediction captured

    `legs` holds every leg the prediction captured. `service_day` comes from the trip id's prefix, and
    `gtfs_trip_id` is the rest of it.
    """)
    return


@app.cell
def _(lookout_medallion, pa, pl, source_id):
    legs = pl.DataFrame(
        pa.table(
            lookout_medallion.query_bronze(
                """
                SELECT to_date(split_part(trip_id, '_', 1), '%Y%m%d') AS service_day,
                       regexp_replace(trip_id, '^[^_]+_[^_]+_[^_]+_', '') AS gtfs_trip_id,
                       mode, agency_name, scheduled_departure, as_of
                FROM motis_segment_v4
                WHERE source_id = $source
                """,
                params={"source": source_id},
            )
        )
    )
    legs.group_by("service_day").agg(
        legs=pl.len(), trains=pl.col("gtfs_trip_id").n_unique()
    ).sort("service_day")
    return (legs,)


@app.cell
def _(mo):
    mo.md(r"""
    `trains` keeps one row per train on each day of the week, with its mode and operator. The trains of
    Sunday 13 December still running after Monday's first window opens are left out. `modes` counts the
    trains whose legs carry more than one mode, which would make a train's mode ambiguous.
    """)
    return


@app.cell
def _(WEEK, legs, pl):
    _in_week = legs.filter(pl.col("service_day").is_in(WEEK))
    trains = _in_week.group_by("service_day", "gtfs_trip_id").agg(
        mode=pl.col("mode").first(),
        modes=pl.col("mode").n_unique(),
        agency_name=pl.col("agency_name").first(),
        legs=pl.len(),
    )
    trains.select(
        trains=pl.len(), with_several_modes=(pl.col("modes") > 1).sum()
    )
    return (trains,)


@app.cell
def _(mo):
    mo.md(r"""
    ### By mode

    Each day's trains and legs in each mode.
    """)
    return


@app.cell
def _(pl, trains):
    trains.group_by("service_day", "mode").agg(
        trains=pl.len(), legs=pl.col("legs").sum()
    ).pivot(on="mode", index="service_day", values=["trains", "legs"]).sort(
        "service_day"
    )
    return


@app.cell
def _(mo):
    mo.md(r"""
    The trains each window captured over the week, by mode, stacked. A window counts every train with a
    leg running within it.
    """)
    return


@app.cell
def _(WEEK, alt, legs, pl):
    _per_window = (
        legs.filter(pl.col("service_day").is_in(WEEK))
        .group_by("as_of", "mode")
        .agg(trains=pl.struct("service_day", "gtfs_trip_id").n_unique())
    )
    (
        alt.Chart(_per_window)
        .mark_area()
        .encode(
            x=alt.X("as_of:T", title="window (UTC)"),
            y=alt.Y("trains:Q", stack="zero", title="trains"),
            color=alt.Color("mode:N"),
            tooltip=["as_of:T", "mode:N", "trains:Q"],
        )
        .properties(width=640, height=140)
    )
    return


@app.cell
def _(mo):
    mo.md(r"""
    ### By hour

    The legs departing in each hour of each day, by their scheduled departure, and the trains with a leg
    departing in that hour. Great Britain keeps UTC in December, so the hour is also local time.
    """)
    return


@app.cell
def _(WEEK, alt, legs, pl):
    by_hour = (
        legs.filter(pl.col("scheduled_departure").dt.date().is_in(WEEK))
        .with_columns(
            day=pl.col("scheduled_departure").dt.date(),
            hour=pl.col("scheduled_departure").dt.hour(),
        )
        .group_by("day", "hour", "mode")
        .agg(
            legs=pl.len(),
            trains=pl.struct("service_day", "gtfs_trip_id").n_unique(),
        )
    )
    alt.vconcat(
        *[
            alt.Chart(by_hour)
            .mark_line(point=True)
            .encode(
                x=alt.X("hour:O", title="hour (UTC)"),
                y=alt.Y(f"sum({_measure}):Q", title=_measure),
                color=alt.Color("day:N", timeUnit="yearmonthdate"),
                strokeDash=alt.StrokeDash("mode:N"),
                tooltip=["day:T", "hour:O", "mode:N", f"{_measure}:Q"],
            )
            .properties(width=640, height=220)
            for _measure in ["trains", "legs"]
        ]
    )
    return


@app.cell
def _(mo):
    mo.md(r"""
    ## What the timetable runs

    `read` reads one file of gb-transit's timetable from the zip the local server imported.
    `service_days` keeps, for each day of the week, the services the calendar runs that day: those whose
    weekday and date range include it, less the dates `calendar_dates.txt` removes.
    """)
    return


@app.cell
def _(GTFS, WEEK, mo, pl, zipfile):
    def read(name: str, columns: list[str]) -> pl.DataFrame:
        with zipfile.ZipFile(GTFS) as _zip, _zip.open(name) as _file:
            return pl.read_csv(_file, columns=columns, infer_schema=False)

    _calendar = read(
        "calendar.txt",
        [
            "service_id",
            "monday",
            "tuesday",
            "wednesday",
            "thursday",
            "friday",
            "saturday",
            "sunday",
            "start_date",
            "end_date",
        ],
    ).with_columns(pl.col("start_date", "end_date").str.to_date("%Y%m%d"))
    _removed = read(
        "calendar_dates.txt", ["service_id", "date", "exception_type"]
    ).with_columns(pl.col("date").str.to_date("%Y%m%d"))
    _week = pl.DataFrame({"service_day": WEEK}).with_columns(
        weekday=pl.col("service_day").dt.to_string("%A").str.to_lowercase()
    )
    service_days = (
        _calendar.unpivot(
            index=["service_id", "start_date", "end_date"],
            variable_name="weekday",
            value_name="runs",
        )
        .filter(pl.col("runs") == "1")
        .join(_week, on="weekday")
        .filter(
            pl.col("service_day").is_between(
                pl.col("start_date"), pl.col("end_date")
            )
        )
        .join(
            _removed.filter(pl.col("exception_type") == "2"),
            left_on=["service_id", "service_day"],
            right_on=["service_id", "date"],
            how="anti",
        )
        .select("service_id", "service_day")
    )
    mo.vstack(
        [
            _removed.group_by("exception_type").len(),
            service_days.group_by("service_day")
            .agg(services=pl.len())
            .sort("service_day"),
        ]
    )
    return read, service_days


@app.cell
def _(mo):
    mo.md(r"""
    `scheduled` holds each trip the timetable runs on each day of the week, with its route and the
    route's type. `gb-rail.lua` drops route type 714, rail replacement buses, at import, and sets nine
    routes suburban, which the capture leaves out as `METRO`.
    """)
    return


@app.cell
def _(read, service_days):
    _routes = read(
        "routes.txt",
        ["route_id", "agency_id", "route_short_name", "route_type"],
    )
    scheduled = (
        read("trips.txt", ["route_id", "service_id", "trip_id"])
        .join(service_days, on="service_id")
        .join(_routes, on="route_id")
        .rename({"trip_id": "gtfs_trip_id"})
    )
    scheduled.pivot(
        on="route_type",
        index="service_day",
        values="gtfs_trip_id",
        aggregate_function="len",
    ).sort("service_day")
    return (scheduled,)


@app.cell
def _(mo):
    mo.md(r"""
    ## Each day's trains against the timetable

    `compared` joins each day's scheduled trips to the trains captured that day, on the service day and
    gb-transit's trip id. A trip the timetable runs and the prediction missed is `scheduled only`, and a
    train the prediction captured that the timetable does not run that day is `captured only`.
    """)
    return


@app.cell
def _(pl, scheduled, trains):
    compared = scheduled.join(
        trains, on=["service_day", "gtfs_trip_id"], how="full", coalesce=True
    ).with_columns(
        outcome=pl.when(pl.col("mode").is_null())
        .then(pl.lit("scheduled only"))
        .when(pl.col("route_id").is_null())
        .then(pl.lit("captured only"))
        .otherwise(pl.lit("both"))
    )
    compared.pivot(
        on="outcome",
        index="service_day",
        values="gtfs_trip_id",
        aggregate_function="len",
    ).fill_null(0).sort("service_day")
    return (compared,)


@app.cell
def _(mo):
    mo.md(r"""
    ### By route

    For each route, the trips the timetable runs over the week, and how many the prediction captured. A
    route the capture leaves out shows none captured.
    """)
    return


@app.cell
def _(compared, pl):
    compared.filter(pl.col("route_id").is_not_null()).group_by(
        "route_id", "agency_id", "route_short_name", "route_type"
    ).agg(
        scheduled=pl.len(),
        captured=(pl.col("outcome") == "both").sum(),
        modes=pl.col("mode").drop_nulls().unique().sort().str.join(", "),
    ).with_columns(missed=pl.col("scheduled") - pl.col("captured")).sort(
        "missed", "scheduled", descending=True
    )
    return


@app.cell
def _(mo):
    mo.md(r"""
    ### The trips missed on routes the capture keeps

    Every `scheduled only` trip on a route where the prediction captured at least one trip that week.
    """)
    return


@app.cell
def _(compared, pl):
    _kept_routes = (
        compared.filter(pl.col("outcome") == "both")
        .select("route_id")
        .unique()
    )
    compared.filter(pl.col("outcome") == "scheduled only").join(
        _kept_routes, on="route_id"
    ).select(
        "service_day",
        "gtfs_trip_id",
        "route_id",
        "agency_id",
        "route_short_name",
        "route_type",
    ).sort("service_day", "route_id", "gtfs_trip_id")
    return


if __name__ == "__main__":
    app.run()
