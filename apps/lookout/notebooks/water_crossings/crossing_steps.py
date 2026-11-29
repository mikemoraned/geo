# /// script
# dependencies = [
#     "duckdb==1.5.5",
#     "lonboard==0.17.0",
#     "lookout-medallion",
#     "marimo>=0.25.2",
#     "polars==2.1.0",
#     "pyarrow==25.0.0",
#     "shapely==2.2.0",
# ]
# requires-python = ">=3.13"
#
# [tool.uv.sources]
# lookout-medallion = { path = "../../crates/medallion-py" }
# ///

import marimo

__generated_with = "0.25.0"
app = marimo.App(width="medium")


@app.cell
def _():
    import json
    import math

    import duckdb

    import lonboard
    import lookout_medallion
    import marimo as mo
    import polars as pl
    import pyarrow as pa
    import shapely

    MEDALLION_ROOT = str(lookout_medallion.default_root())

    _features = json.loads(
        (mo.notebook_dir() / "test_cases.geojson").read_text()
    )["features"]
    cases = pl.DataFrame(
        [
            {
                "name": _feature["properties"]["name"],
                "expected_crossings": _feature["properties"][
                    "expected_crossings"
                ],
                **dict(
                    zip(
                        ["min_lon", "min_lat", "max_lon", "max_lat"],
                        shapely.geometry.shape(_feature["geometry"]).bounds,
                    )
                ),
            }
            for _feature in _features
        ]
    )
    cases
    return (
        MEDALLION_ROOT,
        cases,
        duckdb,
        lonboard,
        lookout_medallion,
        math,
        mo,
        pa,
        pl,
        shapely,
    )


@app.cell
def _(MEDALLION_ROOT, cases, lookout_medallion, pa, pl):
    _newest_extracts = pl.from_arrow(
        pa.table(
            lookout_medallion.query_bronze(
                """
                WITH ranked AS (
                    SELECT country, extract_id, min_lon, min_lat, max_lon, max_lat,
                           row_number() OVER (PARTITION BY country ORDER BY extracted_at DESC)
                               AS newest
                    FROM extract_manifest_v3
                )
                SELECT country, extract_id,
                       min_lon AS extract_min_lon, min_lat AS extract_min_lat,
                       max_lon AS extract_max_lon, max_lat AS extract_max_lat
                FROM ranked WHERE newest = 1
                """,
                root=MEDALLION_ROOT,
            )
        )
    )

    case_extracts = cases.join_where(
        _newest_extracts,
        pl.col("min_lon") >= pl.col("extract_min_lon"),
        pl.col("max_lon") <= pl.col("extract_max_lon"),
        pl.col("min_lat") >= pl.col("extract_min_lat"),
        pl.col("max_lat") <= pl.col("extract_max_lat"),
    ).select("name", "country", "extract_id")
    case_extracts
    return (case_extracts,)


@app.cell
def _(MEDALLION_ROOT, case_extracts, cases, lookout_medallion, mo, pa, pl):
    def features_overlapping_cases(theme: str, type_: str) -> pl.DataFrame:
        return pl.concat(
            [
                pl.from_arrow(
                    pa.table(
                        lookout_medallion.query_bronze(
                            """
                            SELECT *, ST_GeometryType(geometry) AS geometry_type
                            FROM (
                                SELECT id, subtype, class,
                                       ST_SetSRID(ST_GeomFromWKB(geometry), 4326) AS geometry,
                                       bbox['xmin'] AS min_lon, bbox['xmax'] AS max_lon,
                                       bbox['ymin'] AS min_lat, bbox['ymax'] AS max_lat
                                FROM feature
                                WHERE extract_id = $extract_id
                                  AND bbox['xmin'] <= $max_lon AND bbox['xmax'] >= $min_lon
                                  AND bbox['ymin'] <= $max_lat AND bbox['ymax'] >= $min_lat
                            )
                            """,
                            root=MEDALLION_ROOT,
                            tables={
                                "feature": {"theme": theme, "type": type_}
                            },
                            params={
                                "extract_id": _case["extract_id"],
                                "min_lon": _case["min_lon"],
                                "max_lon": _case["max_lon"],
                                "min_lat": _case["min_lat"],
                                "max_lat": _case["max_lat"],
                            },
                        )
                    )
                ).with_columns(name=pl.lit(_case["name"]))
                for _case in cases.join(case_extracts, on="name").iter_rows(
                    named=True
                )
            ]
        )

    case_rail = features_overlapping_cases("transportation", "segment")
    case_water = features_overlapping_cases("base", "water")

    mo.hstack(
        [
            case_rail.group_by("name", maintain_order=True).len(
                name="rail segments"
            ),
            case_water.pivot(
                "geometry_type",
                index="name",
                values="id",
                aggregate_function="len",
            ).fill_null(0),
        ]
    )
    return case_rail, case_water


@app.cell
def _(
    case_crossings,
    case_intersections,
    case_rail,
    case_water,
    cases,
    lonboard,
    math,
    mo,
    pl,
    shapely,
):
    MAP_SIZE_PX = (1000, 560)

    def view_of(case: dict) -> dict:
        _lon = (case["min_lon"] + case["max_lon"]) / 2
        _lat = (case["min_lat"] + case["max_lat"]) / 2
        _width_px, _height_px = MAP_SIZE_PX
        _padding = 1.3
        _zoom_to_fit_lon = math.log2(
            360
            * _width_px
            / (512 * (case["max_lon"] - case["min_lon"]) * _padding)
        )
        _zoom_to_fit_lat = math.log2(
            360
            * _height_px
            * math.cos(math.radians(_lat))
            / (512 * (case["max_lat"] - case["min_lat"]) * _padding)
        )
        return {
            "longitude": _lon,
            "latitude": _lat,
            "zoom": min(_zoom_to_fit_lon, _zoom_to_fit_lat),
        }

    def box_outline(case: dict) -> lonboard.PathLayer:
        _boundary = shapely.box(
            case["min_lon"], case["min_lat"], case["max_lon"], case["max_lat"]
        ).boundary
        return lonboard.PathLayer(
            table=pl.DataFrame(
                {"geometry": pl.Series(shapely.to_wkb([_boundary]))}
            )
            .with_columns(
                pl.col("geometry").cast(case_water.schema["geometry"])
            )
            .to_arrow(),
            get_color=[255, 140, 0],
            width_min_pixels=2,
        )

    def draw_case(name: str, step: str, layers: list) -> mo.Html:
        _case = cases.filter(pl.col("name") == name).row(0, named=True)
        return mo.vstack(
            [
                mo.md(f"**{name}**: {step}"),
                lonboard.Map(
                    [*layers, box_outline(_case)],
                    view_state=view_of(_case),
                    height=MAP_SIZE_PX[1],
                ),
            ]
        )

    def layers_of(layer_class, frame: pl.DataFrame, **style) -> list:
        return (
            [layer_class(table=frame.to_arrow(), **style)]
            if frame.height
            else []
        )

    def water_and_rail(name: str, opacity: int = 255) -> list:
        return [
            *layers_of(
                lonboard.PolygonLayer,
                case_water.filter(
                    pl.col("name") == name,
                    pl.col("geometry_type") == "ST_Polygon",
                ),
                get_fill_color=[66, 135, 245, opacity // 2],
                get_line_color=[30, 90, 200, opacity],
                line_width_min_pixels=1,
            ),
            *layers_of(
                lonboard.PathLayer,
                case_rail.filter(pl.col("name") == name),
                get_color=[60, 60, 60, opacity],
                width_min_pixels=2,
            ),
        ]

    def intersections(name: str) -> list:
        _of_case = case_intersections.filter(pl.col("name") == name)
        return [
            *water_and_rail(name, opacity=80),
            *layers_of(
                lonboard.PathLayer,
                _of_case.filter(pl.col("overlap_kind") == "line"),
                get_color=[220, 30, 30],
                width_min_pixels=5,
            ),
            *layers_of(
                lonboard.ScatterplotLayer,
                _of_case.filter(pl.col("overlap_kind") == "point"),
                get_fill_color=[220, 30, 30],
                radius_units="pixels",
                get_radius=4,
            ),
        ]

    def crossings(name: str) -> list:
        return [
            *water_and_rail(name, opacity=80),
            *layers_of(
                lonboard.ScatterplotLayer,
                case_crossings.filter(pl.col("name") == name),
                get_fill_color=[220, 30, 30],
                get_line_color=[255, 255, 255],
                stroked=True,
                line_width_min_pixels=2,
                radius_units="pixels",
                get_radius=9,
            ),
        ]

    return crossings, draw_case, intersections, water_and_rail


@app.cell
def _(case_rail, case_water, duckdb):
    con = duckdb.connect()
    con.execute("INSTALL spatial; LOAD spatial;")

    con.register("case_rail", case_rail.to_arrow())
    con.register("case_water", case_water.to_arrow())
    con.execute("""
        CREATE OR REPLACE TABLE rail AS
        SELECT name, id, class, geometry, min_lon, max_lon, min_lat, max_lat
        FROM case_rail
        WHERE subtype = 'rail'
          AND (class IS NULL OR class NOT IN ('tram'))
    """)
    con.execute("""
        CREATE OR REPLACE TABLE water AS
        SELECT name, id, subtype, class, geometry, min_lon, max_lon, min_lat, max_lat
        FROM case_water
    """)
    con.execute("""
        SELECT name, 'rail' AS feature, count(*) AS n FROM rail GROUP BY name
        UNION ALL
        SELECT name, 'water', count(*) FROM water GROUP BY name
        ORDER BY name, feature
    """).pl()
    return (con,)


@app.cell
def _(case_water, con, pl):
    con.execute("""
        CREATE OR REPLACE TABLE crossings AS
        SELECT r.name, r.id AS rail_id, r.class AS rail_class,
               w.id AS water_id, w.subtype AS water_subtype, w.class AS water_class,
               ST_Intersection(r.geometry, w.geometry) AS geom
        FROM rail r JOIN water w
          ON r.name = w.name
         AND r.min_lon <= w.max_lon AND r.max_lon >= w.min_lon
         AND r.min_lat <= w.max_lat AND r.max_lat >= w.min_lat
         AND ST_Intersects(r.geometry, w.geometry)
    """)
    case_intersections = (
        con.execute("""
        SELECT name, rail_id, water_id, water_class,
               CASE WHEN CAST(ST_GeometryType(part) AS VARCHAR) LIKE '%LINESTRING%'
                    THEN 'line' ELSE 'point' END AS overlap_kind,
               ST_AsWKB(part) AS geometry
        FROM (
            SELECT name, rail_id, water_id, water_class,
                   (UNNEST(ST_Dump(geom))).geom AS part
            FROM crossings
            WHERE NOT ST_IsEmpty(geom)
        )
        WHERE NOT ST_IsEmpty(part)
    """)
        .pl()
        .with_columns(pl.col("geometry").cast(case_water.schema["geometry"]))
    )

    case_intersections.pivot(
        "overlap_kind",
        index="name",
        values="rail_id",
        aggregate_function="len",
    ).fill_null(0)
    return (case_intersections,)


@app.cell
def _(MEDALLION_ROOT, case_extracts, cases, lookout_medallion, pa, pl):
    case_crossings = pl.concat(
        [
            pl.from_arrow(
                pa.table(
                    lookout_medallion.query_silver(
                        """
                        SELECT crossing_id, overture_water_class, overlap_kind, geometry
                        FROM water_crossing_v2
                        WHERE ST_X(geometry) BETWEEN $min_lon AND $max_lon
                          AND ST_Y(geometry) BETWEEN $min_lat AND $max_lat
                        """,
                        country=_case["country"],
                        root=MEDALLION_ROOT,
                        params={
                            "min_lon": _case["min_lon"],
                            "max_lon": _case["max_lon"],
                            "min_lat": _case["min_lat"],
                            "max_lat": _case["max_lat"],
                        },
                    )
                )
            ).with_columns(name=pl.lit(_case["name"]))
            for _case in cases.join(case_extracts, on="name").iter_rows(
                named=True
            )
        ]
    )

    cases.select("name", "expected_crossings").join(
        case_crossings.group_by("name").len(name="crossings"),
        on="name",
        how="left",
    ).fill_null(0)
    return (case_crossings,)


@app.cell(expand_output=True)
def _(cases, crossings, draw_case, intersections, mo, water_and_rail):
    mo.vstack(
        [
            _step
            for _name in cases["name"]
            for _step in (
                draw_case(_name, "1. water and rail", water_and_rail(_name)),
                draw_case(_name, "2. intersections", intersections(_name)),
                draw_case(_name, "3. water crossings", crossings(_name)),
            )
        ]
    )
    return


if __name__ == "__main__":
    app.run()
