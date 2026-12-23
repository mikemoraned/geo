import json

import geopandas
import pyarrow.parquet as pq
import pytest
import shapely

import lookout_medallion
from conftest import BERLIN, FRANKFURT, train_segment_table


def declare_spherical(path):
    metadata = {
        key: value
        for key, value in pq.ParquetFile(path).metadata.metadata.items()
        if key != b"ARROW:schema"
    }
    geo = json.loads(metadata[b"geo"])
    geo["columns"]["geometry"]["edges"] = "spherical"
    table = pq.read_table(path).replace_schema_metadata(
        {**metadata, b"geo": json.dumps(geo).encode()}
    )
    pq.write_table(table, path)


class TestASphericalColumn:
    def test_geopandas_reads_it_as_planar_and_warns(self, store):
        table = train_segment_table(["a"], ["2026-07-21"], ["DE"])
        lookout_medallion.write_silver("train_segment_v4", table, root=str(store))
        path = (
            store
            / "silver/train_segment_v4/country=DE/departure_date=2026-07-21/part-0.parquet"
        )
        declare_spherical(path)

        with pytest.warns(UserWarning, match="spherical edges"):
            frame = geopandas.read_parquet(path)

        assert frame.crs.to_string() == "OGC:CRS84"
        assert frame.geometry.iloc[0] == shapely.LineString([BERLIN, FRANKFURT])
