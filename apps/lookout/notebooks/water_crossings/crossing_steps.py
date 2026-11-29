# /// script
# dependencies = [
#     "duckdb==1.5.5",
#     "folium==0.20.0",
#     "lookout-medallion",
#     "marimo>=0.25.2",
#     "matplotlib==3.11.2",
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

    import folium
    import matplotlib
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
        folium,
        lookout_medallion,
        math,
        matplotlib,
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
    folium,
    math,
    matplotlib,
    mo,
    pl,
    shapely,
):
    MAP_SIZE_PX = (1000, 560)
    RED = "#dc1e1e"

    def feature_collection(frame: pl.DataFrame, keep: tuple) -> dict:
        return {
            "type": "FeatureCollection",
            "features": [
                {
                    "type": "Feature",
                    "geometry": shapely.geometry.mapping(
                        shapely.from_wkb(_row["geometry"])
                    ),
                    "properties": {_key: _row[_key] for _key in keep},
                }
                for _row in frame.iter_rows(named=True)
            ],
        }

    def geojson(
        frame: pl.DataFrame, style: dict, keep: tuple = (), marker=None
    ) -> folium.GeoJson:
        return folium.GeoJson(
            feature_collection(frame, keep),
            style_function=lambda _feature: {
                **style,
                **{_key: _feature["properties"][_key] for _key in keep},
            },
            marker=marker,
        )

    def water_and_rail(name: str, opacity: float = 1.0) -> list:
        return [
            geojson(
                case_water.filter(
                    pl.col("name") == name,
                    pl.col("geometry_type") == "ST_Polygon",
                ),
                {
                    "color": "#1e5ac8",
                    "weight": 1,
                    "opacity": opacity,
                    "fillColor": "#4287f5",
                    "fillOpacity": opacity / 2,
                },
            ),
            geojson(
                case_rail.filter(pl.col("name") == name),
                {"color": "#3c3c3c", "weight": 2, "opacity": opacity},
            ),
        ]

    def rail_segments(name: str) -> list:
        _palette = matplotlib.colormaps["tab20"].colors
        _segments = case_rail.filter(pl.col("name") == name)
        _segments = _segments.with_columns(
            color=pl.Series(
                [
                    matplotlib.colors.to_hex(_palette[_i % len(_palette)])
                    for _i in range(_segments.height)
                ]
            )
        )
        return [
            *water_and_rail(name, opacity=0.3),
            geojson(_segments, {"weight": 4, "opacity": 1.0}, keep=("color",)),
        ]

    def intersections(name: str) -> list:
        _of_case = case_intersections.filter(pl.col("name") == name)
        return [
            *water_and_rail(name, opacity=0.3),
            geojson(
                _of_case.filter(pl.col("overlap_kind") == "line"),
                {"color": RED, "weight": 5, "opacity": 1.0},
            ),
            geojson(
                _of_case.filter(pl.col("overlap_kind") == "point"),
                {
                    "color": RED,
                    "fill": True,
                    "fillColor": RED,
                    "fillOpacity": 1.0,
                    "weight": 0,
                },
                marker=folium.CircleMarker(radius=4),
            ),
        ]

    def crossings(name: str) -> list:
        return [
            *water_and_rail(name, opacity=0.3),
            geojson(
                case_crossings.filter(pl.col("name") == name),
                {
                    "color": "white",
                    "weight": 2,
                    "fill": True,
                    "fillColor": RED,
                    "fillOpacity": 1.0,
                },
                marker=folium.CircleMarker(radius=9),
            ),
        ]

    def draw_case(case_index: int, layers_for) -> mo.Html:
        _case = cases.row(case_index, named=True)
        _bounds = [
            [_case["min_lat"], _case["min_lon"]],
            [_case["max_lat"], _case["max_lon"]],
        ]
        _map = folium.Map(
            width=MAP_SIZE_PX[0],
            height=MAP_SIZE_PX[1],
            tiles="Esri.WorldGrayCanvas",
            zoom_control=False,
        )
        for _layer in layers_for(_case["name"]):
            _layer.add_to(_map)
        folium.Rectangle(
            _bounds, color="#ff8c00", weight=2, fill=False
        ).add_to(_map)
        _map.fit_bounds(_bounds, padding=(40, 40))
        return mo.iframe(
            _map.get_root().render(), height=f"{MAP_SIZE_PX[1]}px"
        )

    def zoom_to_fit(case: dict) -> float:
        _width_px, _height_px = MAP_SIZE_PX
        _padding = 1.3
        _lat = (case["min_lat"] + case["max_lat"]) / 2
        return min(
            math.log2(
                360
                * _width_px
                / (512 * (case["max_lon"] - case["min_lon"]) * _padding)
            ),
            math.log2(
                360
                * _height_px
                * math.cos(math.radians(_lat))
                / (512 * (case["max_lat"] - case["min_lat"]) * _padding)
            ),
        )

    def case_heading(case_index: int) -> mo.Html:
        _case = cases.row(case_index, named=True)
        _lon = (_case["min_lon"] + _case["max_lon"]) / 2
        _lat = (_case["min_lat"] + _case["max_lat"]) / 2
        _url = (
            "https://explore.overturemaps.org/?mode=explore"
            f"#{zoom_to_fit(_case):.1f}/{_lat:.5f}/{_lon:.5f}"
        )
        return mo.md(
            f"### {_case['name']}\n\n[Open this area in the Overture Maps Explorer]({_url})"
        )

    return (
        MAP_SIZE_PX,
        RED,
        case_heading,
        crossings,
        draw_case,
        geojson,
        intersections,
        rail_segments,
        water_and_rail,
    )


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


@app.cell
def _(case_heading):
    case_heading(0)
    return


@app.cell
def _(draw_case, water_and_rail):
    draw_case(0, water_and_rail)
    return


@app.cell
def _(draw_case, rail_segments):
    draw_case(0, rail_segments)
    return


@app.cell
def _(draw_case, intersections):
    draw_case(0, intersections)
    return


@app.cell
def _(crossings, draw_case):
    draw_case(0, crossings)
    return


@app.cell
def _(case_heading):
    case_heading(1)
    return


@app.cell
def _(draw_case, water_and_rail):
    draw_case(1, water_and_rail)
    return


@app.cell
def _(draw_case, rail_segments):
    draw_case(1, rail_segments)
    return


@app.cell
def _(draw_case, intersections):
    draw_case(1, intersections)
    return


@app.cell
def _(crossings, draw_case):
    draw_case(1, crossings)
    return


@app.cell
def _(case_heading):
    case_heading(2)
    return


@app.cell
def _(draw_case, water_and_rail):
    draw_case(2, water_and_rail)
    return


@app.cell
def _(draw_case, rail_segments):
    draw_case(2, rail_segments)
    return


@app.cell
def _(draw_case, intersections):
    draw_case(2, intersections)
    return


@app.cell
def _(crossings, draw_case):
    draw_case(2, crossings)
    return


@app.cell
def _(case_heading):
    case_heading(3)
    return


@app.cell
def _(draw_case, water_and_rail):
    draw_case(3, water_and_rail)
    return


@app.cell
def _(draw_case, rail_segments):
    draw_case(3, rail_segments)
    return


@app.cell
def _(draw_case, intersections):
    draw_case(3, intersections)
    return


@app.cell
def _(crossings, draw_case):
    draw_case(3, crossings)
    return


@app.cell
def _(MEDALLION_ROOT, lookout_medallion, pa, pl):
    country_crossings = pl.concat(
        [
            pl.from_arrow(
                pa.table(
                    lookout_medallion.query_silver(
                        "SELECT crossing_id, geometry FROM water_crossing_v2",
                        country=_country,
                        root=MEDALLION_ROOT,
                    )
                )
            ).with_columns(country=pl.lit(_country))
            for _country in ["DE", "GB"]
        ]
    )
    country_crossings.group_by("country", maintain_order=True).len(
        name="crossings"
    )
    return (country_crossings,)


@app.cell(expand_output=True)
def _(MAP_SIZE_PX, RED, country_crossings, folium, geojson, mo, pl, shapely):
    def country_map(country: str) -> mo.Html:
        _of_country = country_crossings.filter(pl.col("country") == country)
        _points = shapely.from_wkb(_of_country["geometry"].to_list())
        _map = folium.Map(
            width=MAP_SIZE_PX[0],
            height=MAP_SIZE_PX[1],
            tiles="Esri.WorldGrayCanvas",
            zoom_control=False,
            prefer_canvas=True,
        )
        geojson(
            _of_country,
            {
                "color": RED,
                "fill": True,
                "fillColor": RED,
                "fillOpacity": 1.0,
                "weight": 0,
            },
            marker=folium.CircleMarker(radius=2),
        ).add_to(_map)
        _min_lon, _min_lat, _max_lon, _max_lat = shapely.total_bounds(_points)
        _map.fit_bounds([[_min_lat, _min_lon], [_max_lat, _max_lon]])
        return mo.iframe(
            _map.get_root().render(), height=f"{MAP_SIZE_PX[1]}px"
        )

    return (country_map,)


@app.cell
def _(country_map):
    country_map("DE")
    return


@app.cell
def _(country_map):
    country_map("GB")
    return


if __name__ == "__main__":
    app.run()
