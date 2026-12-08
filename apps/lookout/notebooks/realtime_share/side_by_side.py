# /// script
# dependencies = [
#     "altair==6.3.0",
#     "geopandas==1.1.4",
#     "lonboard==0.16.0",
#     "lookout-medallion",
#     "marimo",
#     "polars==2.1.0",
#     "polyline==2.0.2",
#     "pyarrow==25.0.0",
#     "shapely==2.1.2",
# ]
# requires-python = ">=3.13"
#
# [tool.uv.sources]
# lookout-medallion = { path = "../../crates/medallion-py" }
# ///

import marimo

__generated_with = "0.25.2"
app = marimo.App(width="medium")


@app.cell
def _():
    from datetime import UTC, datetime

    import marimo as mo
    import altair as alt
    import geopandas as gpd
    import lonboard
    import polars as pl
    import polyline
    import pyarrow as pa
    import shapely

    import lookout_medallion

    return (
        UTC,
        alt,
        datetime,
        gpd,
        lonboard,
        lookout_medallion,
        mo,
        pa,
        pl,
        polyline,
        shapely,
    )


@app.cell
def _(mo):
    mo.md(r"""
    # Scotland from the local server and Transitous

    Two pollers capture every train in Scotland every 10 minutes, one from the local UK server and one
    from [Transitous](https://transitous.org/). Both run on Aubin's timetable, so a leg on one server
    joins the same leg on the other on the train's UID and the scheduled departure. The two servers'
    trip ids differ in the dataset prefix and, where a short-term variant applies, in the calendar
    dates. Their stop ids differ in the prefix, and Aubin's sometimes carry a platform suffix.

    The notebook reads landing, so it covers the polls landed by the last refresh.

    Train data from [Transitous](https://transitous.org/) and the
    [sources it draws on](https://transitous.org/sources/).
    """)
    return


@app.cell
def _(lookout_medallion, pa, pl):
    LABEL = "aubin-2026-11-18.route-shapes.side-by-side"
    SERVER_COLOUR = {"local": [27, 175, 122], "transitous": [232, 123, 164]}
    METRIC_CRS = lookout_medallion.projected_crs("GB")
    sources = pl.DataFrame(
        pa.table(
            lookout_medallion.query_bronze(
                """
                WITH local AS (SELECT * FROM motis_source_v4 WHERE label = $label)
                SELECT 'local' AS server, local.* FROM local
                UNION ALL
                SELECT 'transitous' AS server, transitous.*
                FROM motis_source_v4 AS transitous JOIN local
                  ON transitous.feed = 'transitous'
                 AND transitous.overture_region_id = local.overture_region_id
                 AND transitous.motis_version = local.motis_version
                """,
                params={"label": LABEL},
            )
        )
    )
    assert sources["server"].to_list() == ["local", "transitous"], sources
    source_ids = dict(sources.select("server", "source_id").iter_rows())
    sources
    return METRIC_CRS, SERVER_COLOUR, source_ids


@app.cell
def _(UTC, datetime, mo):
    refresh = mo.ui.button(
        value=datetime.now(UTC),
        on_click=lambda _: datetime.now(UTC),
        label="Refresh polls",
    )
    refresh
    return (refresh,)


@app.cell
def _(lookout_medallion, mo, pa, pl, refresh, source_ids):
    def landing(sql: str, steps: tuple[str, ...] = ()) -> pl.DataFrame:
        if steps:
            sql = "WITH " + ",\n".join(steps) + "\n" + sql
        return pl.DataFrame(
            pa.table(
                lookout_medallion.query_landing(
                    sql,
                    params={
                        "local": source_ids["local"],
                        "transitous": source_ids["transitous"],
                    },
                )
            )
        )

    mo.md(f"Polls landed by {refresh.value:%Y-%m-%d %H:%M:%S} UTC")
    return (landing,)


@app.cell
def _(mo):
    mo.md(r"""
    ## The polls

    Each server's legs and realtime share in each poll. The two pollers start together, so a poll on
    one server lands within a second of its pair on the other.
    """)
    return


@app.cell
def _(alt, landing, mo):
    polls = landing(
        """
        SELECT CASE source_id WHEN $local THEN 'local' ELSE 'transitous' END AS server,
               captured_at, count(*) AS legs,
               sum(CAST(realtime AS INT)) AS realtime,
               avg(CAST(realtime AS DOUBLE)) AS share
        FROM motis_poll_v2
        WHERE source_id IN ($local, $transitous)
        GROUP BY source_id, captured_at
        ORDER BY captured_at, server
        """
    )
    mo.vstack(
        [
            alt.Chart(polls)
            .mark_line(point=True)
            .encode(
                x=alt.X("captured_at:T", title="poll (UTC)"),
                y=alt.Y("legs:Q", title="legs"),
                color=alt.Color("server:N"),
                tooltip=[
                    "server:N",
                    "captured_at:T",
                    "legs:Q",
                    "realtime:Q",
                    alt.Tooltip("share:Q", format=".3f"),
                ],
            )
            .properties(width=640, height=200),
            polls,
        ]
    )
    return


@app.cell
def _(mo):
    mo.md(r"""
    ## Joining the two servers' legs

    `sighting` holds every leg each server returned, keyed by the train's UID and its scheduled
    departure. The UID is the trip id stripped of its dataset prefix and calendar dates. `poll` truncates
    the capture time to the minute, so a poll's pair on the other server shares it.
    """)
    return


@app.cell
def _(landing):
    SIGHTING = (
        """
    sighting AS (
        SELECT CASE source_id WHEN $local THEN 'local' ELSE 'transitous' END AS server,
               date_trunc('minute', captured_at) AS poll,
               regexp_replace(trip_id, '^[^_]+_[^_]+_[^_]+_(.*)_[0-9]{8}_[0-9]{8}$', '\\1') AS uid,
               trip_id, route_name, agency_name, mode,
               from_stop_id, to_stop_id,
               scheduled_departure, scheduled_arrival, departure, arrival,
               realtime, polyline
        FROM motis_poll_v2
        WHERE source_id IN ($local, $transitous)
    )""",
    )
    landing(
        """
        SELECT server, count(*) AS sightings, count(DISTINCT poll) AS polls,
               count(DISTINCT uid) AS trains, count(DISTINCT trip_id) AS trip_ids
        FROM sighting GROUP BY server ORDER BY server
        """,
        SIGHTING,
    )
    return (SIGHTING,)


@app.cell
def _(mo):
    mo.md(r"""
    `shared_poll` lists, for each leg, the polls in which both servers returned it. `latest` keeps one
    sighting of each leg per server: the last shared poll, or the last poll for a leg with none.
    `repeated_keys` counts the keys a server holds more than once in `latest`, each of which would join
    to several legs on the other side.
    """)
    return


@app.cell
def _(SIGHTING, landing):
    LATEST = SIGHTING + (
        """
    shared_poll AS (
        SELECT uid, scheduled_departure, poll
        FROM sighting
        GROUP BY uid, scheduled_departure, poll
        HAVING count(DISTINCT server) = 2
    )""",
        """
    latest AS (
        SELECT sighting.*, shared_poll.poll IS NOT NULL AS at_shared_poll
        FROM sighting LEFT JOIN shared_poll
            ON sighting.uid = shared_poll.uid
           AND sighting.scheduled_departure = shared_poll.scheduled_departure
           AND sighting.poll = shared_poll.poll
        QUALIFY row_number() OVER (
            PARTITION BY server, trip_id, from_stop_id, sighting.scheduled_departure
            ORDER BY shared_poll.poll IS NOT NULL DESC, sighting.poll DESC
        ) = 1
    )""",
    )
    landing(
        """
        SELECT server, count(*) AS legs,
               sum(CAST(at_shared_poll AS INT)) AS at_shared_poll,
               count(*) - count(DISTINCT (uid, scheduled_departure)) AS repeated_keys
        FROM latest GROUP BY server ORDER BY server
        """,
        LATEST,
    )
    return (LATEST,)


@app.cell
def _(LATEST, landing):
    landing(
        """
        SELECT latest.server, latest.uid, latest.scheduled_departure, trip_id, from_stop_id, to_stop_id, scheduled_arrival, poll
        FROM latest JOIN (
            SELECT server, uid, scheduled_departure FROM latest
            GROUP BY server, uid, scheduled_departure HAVING count(*) > 1
        ) AS repeated
          ON latest.server = repeated.server
         AND latest.uid = repeated.uid
         AND latest.scheduled_departure = repeated.scheduled_departure
        ORDER BY latest.server, latest.uid, latest.scheduled_departure
        """,
        LATEST,
    )
    return


@app.cell
def _(LATEST, landing):
    JOINED = LATEST + (
        """
    local_leg AS (SELECT * FROM latest WHERE server = 'local')""",
        """
    transitous_leg AS (SELECT * FROM latest WHERE server = 'transitous')""",
        """
    joined AS (
        SELECT
            coalesce(l.uid, t.uid) AS uid,
            coalesce(l.scheduled_departure, t.scheduled_departure) AS scheduled_departure,
            CASE
                WHEN t.uid IS NULL THEN 'local only'
                WHEN l.uid IS NULL THEN 'transitous only'
                ELSE 'joined'
            END AS outcome,
            l.at_shared_poll OR t.at_shared_poll AS in_same_poll,
            coalesce(l.mode, t.mode) AS mode,
            coalesce(l.agency_name, t.agency_name) AS agency_name,
            l.trip_id AS local_trip_id, t.trip_id AS transitous_trip_id,
            l.from_stop_id AS local_from_stop, t.from_stop_id AS transitous_from_stop,
            l.to_stop_id AS local_to_stop, t.to_stop_id AS transitous_to_stop,
            l.scheduled_arrival AS local_scheduled_arrival,
            t.scheduled_arrival AS transitous_scheduled_arrival,
            l.departure AS local_departure, t.departure AS transitous_departure,
            l.arrival AS local_arrival, t.arrival AS transitous_arrival,
            l.realtime AS local_realtime, t.realtime AS transitous_realtime,
            l.poll AS local_poll, t.poll AS transitous_poll,
            l.polyline AS local_polyline, t.polyline AS transitous_polyline
        FROM local_leg AS l
        FULL JOIN transitous_leg AS t
            ON l.uid = t.uid
           AND l.scheduled_departure = t.scheduled_departure
    )""",
    )
    matched = landing("SELECT * FROM joined", JOINED)
    matched.pivot(
        on="in_same_poll",
        index="outcome",
        values="uid",
        aggregate_function="len",
    ).sort("outcome")
    return (matched,)


@app.cell
def _(matched):
    matched.pivot(
        on="outcome",
        index=["mode", "agency_name"],
        values="uid",
        aggregate_function="len",
    ).fill_null(0).sort("mode", "agency_name")
    return


@app.cell
def _(mo):
    mo.md(r"""
    ### Legs one server alone returned

    A poll returns the legs running during its window. The local server places a leg in the window by
    its realtime times, and Transitous by its timetabled ones. A late train therefore shows earlier legs
    locally and later ones at Transitous. `train_delay` is the train's median delay on the local server
    across its legs, in minutes. A leg one server alone returned with no delay points to the servers
    numbering the train differently.
    """)
    return


@app.cell
def _(matched, mo, pl):
    train_delay = (
        matched.filter(pl.col("local_arrival").is_not_null())
        .group_by("uid")
        .agg(
            train_delay=(
                pl.col("local_arrival") - pl.col("local_scheduled_arrival")
            )
            .dt.total_seconds()
            .median()
            / 60
        )
    )
    unjoined = (
        matched.filter(pl.col("outcome") != "joined")
        .join(train_delay, on="uid", how="left")
        .select(
            "outcome",
            "train_delay",
            "mode",
            "agency_name",
            "uid",
            "scheduled_departure",
            "local_trip_id",
            "transitous_trip_id",
            "local_from_stop",
            "transitous_from_stop",
            "local_to_stop",
            "transitous_to_stop",
            "local_poll",
            "transitous_poll",
        )
        .sort("uid", "scheduled_departure")
    )
    mo.vstack(
        [
            unjoined.group_by("outcome", late=pl.col("train_delay") >= 2)
            .len()
            .sort("outcome", "late"),
            unjoined,
        ]
    )
    return (unjoined,)


@app.cell
def _(SERVER_COLOUR, gpd, lonboard, pl, polyline, shapely):
    POLYLINE_PRECISION = 5

    def shape_of(encoded: pl.Series) -> gpd.GeoSeries:
        return gpd.GeoSeries(
            [
                shapely.LineString(
                    polyline.decode(line, POLYLINE_PRECISION, geojson=True)
                )
                for line in encoded
            ],
            crs="EPSG:4326",
        )

    def server_map(legs: pl.DataFrame) -> lonboard.Map:
        return lonboard.Map(
            [
                lonboard.PathLayer.from_geopandas(
                    gpd.GeoDataFrame(
                        _legs.drop("polyline")
                        .with_columns(pl.col(pl.Datetime).cast(pl.String))
                        .to_pandas(),
                        geometry=shape_of(_legs["polyline"]),
                    ),
                    get_color=SERVER_COLOUR[server],
                    width_units="pixels",
                    get_width=3,
                )
                for server in SERVER_COLOUR
                if not (
                    _legs := legs.filter(pl.col("server") == server)
                ).is_empty()
            ]
        )

    def by_server(legs: pl.DataFrame, columns: list[str]) -> pl.DataFrame:
        return pl.concat(
            [
                legs.filter(pl.col(f"{server}_polyline").is_not_null()).select(
                    pl.lit(server).alias("server"),
                    *columns,
                    pl.col(f"{server}_from_stop").alias("from_stop"),
                    pl.col(f"{server}_to_stop").alias("to_stop"),
                    pl.col(f"{server}_polyline").alias("polyline"),
                )
                for server in SERVER_COLOUR
            ]
        )

    return by_server, server_map, shape_of


@app.cell
def _(mo):
    mo.md(r"""
    ### A train's legs on each server

    Every leg of the chosen train that either server returned, joined or not, local in green and
    Transitous in pink. The trains offered are those with a leg one server alone returned.
    """)
    return


@app.cell
def _(mo, unjoined):
    unjoined_train = mo.ui.dropdown(
        sorted(unjoined["uid"].unique()), label="train UID"
    )
    unjoined_train
    return (unjoined_train,)


@app.cell
def _(by_server, matched, mo, pl, server_map, unjoined_train):
    mo.stop(unjoined_train.value is None, mo.md("Choose a train."))
    _legs = by_server(
        matched.filter(pl.col("uid") == unjoined_train.value),
        ["outcome", "uid", "agency_name", "mode", "scheduled_departure"],
    )
    mo.vstack(
        [
            server_map(_legs),
            _legs.drop("polyline").sort("scheduled_departure", "server"),
        ]
    )
    return


@app.cell
def _(mo):
    mo.md(r"""
    ## Each joined leg, compared

    `shape_distance` is the Hausdorff distance between the two servers' shapes, in metres: the
    furthest any point of one shape lies from the other. `arrival_difference` is the local arrival less
    Transitous's, in minutes, each from that server's latest sighting. Legs whose two sides arrive at
    different scheduled times cover different track, so they are left out.
    """)
    return


@app.cell
def _(METRIC_CRS, matched, mo, pl, shape_of):
    def shape_distance(local: pl.Series, transitous: pl.Series) -> pl.Series:
        return pl.Series(
            shape_of(local)
            .to_crs(METRIC_CRS)
            .hausdorff_distance(shape_of(transitous).to_crs(METRIC_CRS))
        )

    _joined = matched.filter(
        (pl.col("outcome") == "joined")
        & (
            pl.col("local_scheduled_arrival")
            == pl.col("transitous_scheduled_arrival")
        )
    )
    compared = _joined.select(
        "mode",
        "agency_name",
        "uid",
        "scheduled_departure",
        "local_from_stop",
        "local_to_stop",
        "local_realtime",
        "transitous_realtime",
        shape_distance=shape_distance(
            _joined["local_polyline"], _joined["transitous_polyline"]
        ),
        arrival_difference=(
            pl.col("local_arrival") - pl.col("transitous_arrival")
        ).dt.total_seconds()
        / 60,
        local_polyline="local_polyline",
        transitous_polyline="transitous_polyline",
    )
    mo.vstack(
        [
            mo.md(
                f"{compared.height} of {_joined.height} joined legs arrive at the same scheduled time on both servers."
            ),
            compared.drop("local_polyline", "transitous_polyline"),
        ]
    )
    return (compared,)


@app.cell
def _(mo):
    mo.md(r"""
    ### By mode

    The spread of each measure in each mode.
    """)
    return


@app.cell
def _(compared, pl):
    compared.group_by("mode").agg(
        legs=pl.len(),
        local_realtime=pl.col("local_realtime").sum(),
        transitous_realtime=pl.col("transitous_realtime").sum(),
        **{
            f"shape_distance_{_name}": _quantile
            for _name, _quantile in {
                "median": pl.col("shape_distance").median(),
                "p90": pl.col("shape_distance").quantile(0.9),
                "max": pl.col("shape_distance").max(),
            }.items()
        },
        over_100_m=(pl.col("shape_distance") > 100).sum(),
        arrival_difference_median=pl.col("arrival_difference").median(),
        arrival_difference_max=pl.col("arrival_difference").max(),
        arrival_difference_min=pl.col("arrival_difference").min(),
    ).sort("mode")
    return


@app.cell
def _(alt, compared, mo):
    mo.hstack(
        [
            alt.Chart(compared.select("mode", "shape_distance"))
            .mark_bar()
            .encode(
                x=alt.X(
                    "shape_distance:Q",
                    bin=alt.Bin(maxbins=40),
                    title="shape distance (m)",
                ),
                y=alt.Y(
                    "count():Q", title="legs", scale=alt.Scale(type="symlog")
                ),
                color=alt.Color("mode:N"),
            )
            .properties(width=320, height=220),
            alt.Chart(compared.select("mode", "arrival_difference"))
            .mark_bar()
            .encode(
                x=alt.X(
                    "arrival_difference:Q",
                    bin=alt.Bin(step=1),
                    title="local arrival less Transitous's (min)",
                ),
                y=alt.Y("count():Q", title="legs"),
                color=alt.Color("mode:N"),
            )
            .properties(width=320, height=220),
        ]
    )
    return


@app.cell
def _(mo):
    mo.md(r"""
    ### Any joined leg on a map

    Select legs in the table to draw them, local in green and Transitous in pink. The legs with the
    smallest, median, and largest shape distance in each mode start selected.
    """)
    return


@app.cell
def _(compared, mo, pl):
    _ranked = compared.with_row_index().sort("shape_distance")
    _examples = (
        _ranked.group_by("mode", maintain_order=True)
        .agg(
            smallest=pl.col("index").first(),
            median=pl.col("index").get(pl.len() // 2),
            largest=pl.col("index").last(),
        )
        .unpivot(index="mode")["value"]
        .unique()
        .to_list()
    )
    compared_table = mo.ui.table(
        compared.to_pandas(),
        hidden_columns=["local_polyline", "transitous_polyline"],
        initial_selection=_examples,
        page_size=10,
    )
    compared_table
    return (compared_table,)


@app.cell
def _(by_server, compared_table, mo, pl, server_map):
    mo.stop(compared_table.value.empty, mo.md("Select a leg."))
    server_map(
        by_server(
            pl.from_pandas(compared_table.value).with_columns(
                local_from_stop="local_from_stop",
                transitous_from_stop="local_from_stop",
                local_to_stop="local_to_stop",
                transitous_to_stop="local_to_stop",
            ),
            [
                "uid",
                "agency_name",
                "mode",
                "scheduled_departure",
                "shape_distance",
            ],
        )
    )
    return


if __name__ == "__main__":
    app.run()
