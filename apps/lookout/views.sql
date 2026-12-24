CREATE OR REPLACE MACRO epsg_25832() AS '{"$schema": "https://proj.org/schemas/v0.7/projjson.schema.json","type": "ProjectedCRS","name": "ETRS89 / UTM zone 32N","base_crs": {"type": "GeographicCRS","name": "ETRS89","datum_ensemble": {"name": "European Terrestrial Reference System 1989 ensemble","members": [{"name": "European Terrestrial Reference Frame 1989","id": {"authority": "EPSG","code": 1178}},{"name": "European Terrestrial Reference Frame 1990","id": {"authority": "EPSG","code": 1179}},{"name": "European Terrestrial Reference Frame 1991","id": {"authority": "EPSG","code": 1180}},{"name": "European Terrestrial Reference Frame 1992","id": {"authority": "EPSG","code": 1181}},{"name": "European Terrestrial Reference Frame 1993","id": {"authority": "EPSG","code": 1182}},{"name": "European Terrestrial Reference Frame 1994","id": {"authority": "EPSG","code": 1183}},{"name": "European Terrestrial Reference Frame 1996","id": {"authority": "EPSG","code": 1184}},{"name": "European Terrestrial Reference Frame 1997","id": {"authority": "EPSG","code": 1185}},{"name": "European Terrestrial Reference Frame 2000","id": {"authority": "EPSG","code": 1186}},{"name": "European Terrestrial Reference Frame 2005","id": {"authority": "EPSG","code": 1204}},{"name": "European Terrestrial Reference Frame 2014","id": {"authority": "EPSG","code": 1206}},{"name": "European Terrestrial Reference Frame 2020","id": {"authority": "EPSG","code": 1382}},{"name": "ETRS89-DNK","id": {"authority": "EPSG","code": 1412}},{"name": "Estonia 1997","id": {"authority": "EPSG","code": 6180}},{"name": "Albanian Geodetic Reference Frame 2008","id": {"authority": "EPSG","code": 1429}},{"name": "Albanian Geodetic Reference Frame 2014","id": {"authority": "EPSG","code": 1430}},{"name": "ETRS89-AUT [2002]","id": {"authority": "EPSG","code": 1431}},{"name": "Belgian Reference Frame 2002","id": {"authority": "EPSG","code": 1432}},{"name": "Belgian Reference Frame 2011","id": {"authority": "EPSG","code": 1447}},{"name": "BH_ETRS89","id": {"authority": "EPSG","code": 1358}},{"name": "Bulgaria Geodetic System 2005","id": {"authority": "EPSG","code": 1167}},{"name": "Croatian Terrestrial Reference System 1996","id": {"authority": "EPSG","code": 6761}},{"name": "AGRS2010 (ETRF2000)","id": {"authority": "EPSG","code": 1427}},{"name": "CROPOS","id": {"authority": "EPSG","code": 1445}},{"name": "ETRF2000 Poland","id": {"authority": "EPSG","code": 1305}},{"name": "ETRS89/DREF91 Realization 2016","id": {"authority": "EPSG","code": 1353}},{"name": "ETRS89/DREF91 Realization 2025","id": {"authority": "EPSG","code": 1446}},{"name": "ETRS89-CZE [2007]","id": {"authority": "EPSG","code": 1433}},{"name": "ETRS89-ESP [REGENTE]","id": {"authority": "EPSG","code": 1441}},{"name": "ETRS89-ESP [ERGNSS]","id": {"authority": "EPSG","code": 1442}},{"name": "ETRS89-FRO [2008]","id": {"authority": "EPSG","code": 1436}},{"name": "Hellenic Terrestrial Reference System of 2007","id": {"authority": "EPSG","code": 1437}},{"name": "ETRS89-HUN [ETRF2000]","id": {"authority": "EPSG","code": 1444}},{"name": "ETRS89-IRE [ETRF2000]","id": {"authority": "EPSG","code": 6173}},{"name": "ETRS89-MKD [EUREF-MAK2010]","id": {"authority": "EPSG","code": 1438}},{"name": "EUREF89","id": {"authority": "EPSG","code": 1407}},{"name": "ETRS89-PRT [1995]","id": {"authority": "EPSG","code": 1439}},{"name": "ETRS89-ROU [ETRF2000]","id": {"authority": "EPSG","code": 1440}},{"name": "ETRS89-SVK [SKTRF09]","id": {"authority": "EPSG","code": 1434}},{"name": "ETRS89-SVK [SKTRF2022]","id": {"authority": "EPSG","code": 1435}},{"name": "EUREF-FIN","id": {"authority": "EPSG","code": 1391}},{"name": "Istituto Geografico Militare 1995","id": {"authority": "EPSG","code": 6670}},{"name": "Kosovo Reference System 2001","id": {"authority": "EPSG","code": 1251}},{"name": "Latvian geodetic coordinate system 1992","id": {"authority": "EPSG","code": 6661}},{"name": "Latvian coordinate system 2020","id": {"authority": "EPSG","code": 1356}},{"name": "Lithuania 1994 (ETRS89)","id": {"authority": "EPSG","code": 6126}},{"name": "MOLDREF99","id": {"authority": "EPSG","code": 1032}},{"name": "OSNet v2009","id": {"authority": "EPSG","code": 1425}},{"name": "Reseau Geodesique Francais 1993 v1","id": {"authority": "EPSG","code": 6171}},{"name": "Reseau Geodesique Francais 1993 v2","id": {"authority": "EPSG","code": 1312}},{"name": "Reseau Geodesique Francais 1993 v2b","id": {"authority": "EPSG","code": 1313}},{"name": "Rete Dinamica Nazionale 2008","id": {"authority": "EPSG","code": 1132}},{"name": "Serbian Reference Network 1998","id": {"authority": "EPSG","code": 1034}},{"name": "Serbian Spatial Reference System 2000","id": {"authority": "EPSG","code": 1214}},{"name": "Slovenia Geodetic Datum 1996","id": {"authority": "EPSG","code": 6765}},{"name": "SWEREF 99","id": {"authority": "EPSG","code": 6619}},{"name": "ETRS89-LUX [2020]","id": {"authority": "EPSG","code": 1453}},{"name": "Nordic Geodetic Commission ETRF14","id": {"authority": "EPSG","code": 1403}},{"name": "ETRS89-LUX [2025]","id": {"authority": "EPSG","code": 1463}},{"name": "Swiss Terrestrial Reference System 1995","id": {"authority": "EPSG","code": 6151}}],"ellipsoid": {"name": "GRS 1980","semi_major_axis": 6378137,"inverse_flattening": 298.257222101},"accuracy": "0.1","id": {"authority": "EPSG","code": 6258}},"coordinate_system": {"subtype": "ellipsoidal","axis": [{"name": "Geodetic latitude","abbreviation": "Lat","direction": "north","unit": "degree"},{"name": "Geodetic longitude","abbreviation": "Lon","direction": "east","unit": "degree"}]},"id": {"authority": "EPSG","code": 4258},"remarks": "Has been realized through ETRF89, ETRF90, ETRF91, ETRF92, ETRF93, ETRF94, ETRF96, ETRF97, ETRF2000, ETRF2005 and ETRF2014. This ''ensemble'' covers any or all of these realizations without distinction."},"conversion": {"name": "UTM zone 32N","method": {"name": "Transverse Mercator","id": {"authority": "EPSG","code": 9807}},"parameters": [{"name": "Latitude of natural origin","value": 0,"unit": "degree","id": {"authority": "EPSG","code": 8801}},{"name": "Longitude of natural origin","value": 9,"unit": "degree","id": {"authority": "EPSG","code": 8802}},{"name": "Scale factor at natural origin","value": 0.9996,"unit": "unity","id": {"authority": "EPSG","code": 8805}},{"name": "False easting","value": 500000,"unit": "metre","id": {"authority": "EPSG","code": 8806}},{"name": "False northing","value": 0,"unit": "metre","id": {"authority": "EPSG","code": 8807}}]},"coordinate_system": {"subtype": "Cartesian","axis": [{"name": "Easting","abbreviation": "E","direction": "east","unit": "metre"},{"name": "Northing","abbreviation": "N","direction": "north","unit": "metre"}]},"usages": [{"scope": "Engineering survey, topographic mapping.","area": "Europe between 6°E and 12°E: Austria; Denmark - onshore and offshore; Germany - onshore and offshore; Italy - onshore and offshore; Norway including Svalbard - onshore and offshore; Spain - offshore.","bbox": {"south_latitude": 36.53,"west_longitude": 6,"north_latitude": 84.01,"east_longitude": 12.01}},{"scope": "Pan-European conformal mapping at scales larger than 1:500,000.","area": "Europe between 6°E and 12°E and approximately 36°30''N to 84°N.","bbox": {"south_latitude": 36.53,"west_longitude": 6,"north_latitude": 84.01,"east_longitude": 12.01}}],"id": {"authority": "EPSG","code": 25832}}';
CREATE OR REPLACE MACRO epsg_25830() AS '{"$schema": "https://proj.org/schemas/v0.7/projjson.schema.json","type": "ProjectedCRS","name": "ETRS89 / UTM zone 30N","base_crs": {"type": "GeographicCRS","name": "ETRS89","datum_ensemble": {"name": "European Terrestrial Reference System 1989 ensemble","members": [{"name": "European Terrestrial Reference Frame 1989","id": {"authority": "EPSG","code": 1178}},{"name": "European Terrestrial Reference Frame 1990","id": {"authority": "EPSG","code": 1179}},{"name": "European Terrestrial Reference Frame 1991","id": {"authority": "EPSG","code": 1180}},{"name": "European Terrestrial Reference Frame 1992","id": {"authority": "EPSG","code": 1181}},{"name": "European Terrestrial Reference Frame 1993","id": {"authority": "EPSG","code": 1182}},{"name": "European Terrestrial Reference Frame 1994","id": {"authority": "EPSG","code": 1183}},{"name": "European Terrestrial Reference Frame 1996","id": {"authority": "EPSG","code": 1184}},{"name": "European Terrestrial Reference Frame 1997","id": {"authority": "EPSG","code": 1185}},{"name": "European Terrestrial Reference Frame 2000","id": {"authority": "EPSG","code": 1186}},{"name": "European Terrestrial Reference Frame 2005","id": {"authority": "EPSG","code": 1204}},{"name": "European Terrestrial Reference Frame 2014","id": {"authority": "EPSG","code": 1206}},{"name": "European Terrestrial Reference Frame 2020","id": {"authority": "EPSG","code": 1382}},{"name": "ETRS89-DNK","id": {"authority": "EPSG","code": 1412}},{"name": "Estonia 1997","id": {"authority": "EPSG","code": 6180}},{"name": "Albanian Geodetic Reference Frame 2008","id": {"authority": "EPSG","code": 1429}},{"name": "Albanian Geodetic Reference Frame 2014","id": {"authority": "EPSG","code": 1430}},{"name": "ETRS89-AUT [2002]","id": {"authority": "EPSG","code": 1431}},{"name": "Belgian Reference Frame 2002","id": {"authority": "EPSG","code": 1432}},{"name": "Belgian Reference Frame 2011","id": {"authority": "EPSG","code": 1447}},{"name": "BH_ETRS89","id": {"authority": "EPSG","code": 1358}},{"name": "Bulgaria Geodetic System 2005","id": {"authority": "EPSG","code": 1167}},{"name": "Croatian Terrestrial Reference System 1996","id": {"authority": "EPSG","code": 6761}},{"name": "AGRS2010 (ETRF2000)","id": {"authority": "EPSG","code": 1427}},{"name": "CROPOS","id": {"authority": "EPSG","code": 1445}},{"name": "ETRF2000 Poland","id": {"authority": "EPSG","code": 1305}},{"name": "ETRS89/DREF91 Realization 2016","id": {"authority": "EPSG","code": 1353}},{"name": "ETRS89/DREF91 Realization 2025","id": {"authority": "EPSG","code": 1446}},{"name": "ETRS89-CZE [2007]","id": {"authority": "EPSG","code": 1433}},{"name": "ETRS89-ESP [REGENTE]","id": {"authority": "EPSG","code": 1441}},{"name": "ETRS89-ESP [ERGNSS]","id": {"authority": "EPSG","code": 1442}},{"name": "ETRS89-FRO [2008]","id": {"authority": "EPSG","code": 1436}},{"name": "Hellenic Terrestrial Reference System of 2007","id": {"authority": "EPSG","code": 1437}},{"name": "ETRS89-HUN [ETRF2000]","id": {"authority": "EPSG","code": 1444}},{"name": "ETRS89-IRE [ETRF2000]","id": {"authority": "EPSG","code": 6173}},{"name": "ETRS89-MKD [EUREF-MAK2010]","id": {"authority": "EPSG","code": 1438}},{"name": "EUREF89","id": {"authority": "EPSG","code": 1407}},{"name": "ETRS89-PRT [1995]","id": {"authority": "EPSG","code": 1439}},{"name": "ETRS89-ROU [ETRF2000]","id": {"authority": "EPSG","code": 1440}},{"name": "ETRS89-SVK [SKTRF09]","id": {"authority": "EPSG","code": 1434}},{"name": "ETRS89-SVK [SKTRF2022]","id": {"authority": "EPSG","code": 1435}},{"name": "EUREF-FIN","id": {"authority": "EPSG","code": 1391}},{"name": "Istituto Geografico Militare 1995","id": {"authority": "EPSG","code": 6670}},{"name": "Kosovo Reference System 2001","id": {"authority": "EPSG","code": 1251}},{"name": "Latvian geodetic coordinate system 1992","id": {"authority": "EPSG","code": 6661}},{"name": "Latvian coordinate system 2020","id": {"authority": "EPSG","code": 1356}},{"name": "Lithuania 1994 (ETRS89)","id": {"authority": "EPSG","code": 6126}},{"name": "MOLDREF99","id": {"authority": "EPSG","code": 1032}},{"name": "OSNet v2009","id": {"authority": "EPSG","code": 1425}},{"name": "Reseau Geodesique Francais 1993 v1","id": {"authority": "EPSG","code": 6171}},{"name": "Reseau Geodesique Francais 1993 v2","id": {"authority": "EPSG","code": 1312}},{"name": "Reseau Geodesique Francais 1993 v2b","id": {"authority": "EPSG","code": 1313}},{"name": "Rete Dinamica Nazionale 2008","id": {"authority": "EPSG","code": 1132}},{"name": "Serbian Reference Network 1998","id": {"authority": "EPSG","code": 1034}},{"name": "Serbian Spatial Reference System 2000","id": {"authority": "EPSG","code": 1214}},{"name": "Slovenia Geodetic Datum 1996","id": {"authority": "EPSG","code": 6765}},{"name": "SWEREF 99","id": {"authority": "EPSG","code": 6619}},{"name": "ETRS89-LUX [2020]","id": {"authority": "EPSG","code": 1453}},{"name": "Nordic Geodetic Commission ETRF14","id": {"authority": "EPSG","code": 1403}},{"name": "ETRS89-LUX [2025]","id": {"authority": "EPSG","code": 1463}},{"name": "Swiss Terrestrial Reference System 1995","id": {"authority": "EPSG","code": 6151}}],"ellipsoid": {"name": "GRS 1980","semi_major_axis": 6378137,"inverse_flattening": 298.257222101},"accuracy": "0.1","id": {"authority": "EPSG","code": 6258}},"coordinate_system": {"subtype": "ellipsoidal","axis": [{"name": "Geodetic latitude","abbreviation": "Lat","direction": "north","unit": "degree"},{"name": "Geodetic longitude","abbreviation": "Lon","direction": "east","unit": "degree"}]},"id": {"authority": "EPSG","code": 4258},"remarks": "Has been realized through ETRF89, ETRF90, ETRF91, ETRF92, ETRF93, ETRF94, ETRF96, ETRF97, ETRF2000, ETRF2005 and ETRF2014. This ''ensemble'' covers any or all of these realizations without distinction."},"conversion": {"name": "UTM zone 30N","method": {"name": "Transverse Mercator","id": {"authority": "EPSG","code": 9807}},"parameters": [{"name": "Latitude of natural origin","value": 0,"unit": "degree","id": {"authority": "EPSG","code": 8801}},{"name": "Longitude of natural origin","value": -3,"unit": "degree","id": {"authority": "EPSG","code": 8802}},{"name": "Scale factor at natural origin","value": 0.9996,"unit": "unity","id": {"authority": "EPSG","code": 8805}},{"name": "False easting","value": 500000,"unit": "metre","id": {"authority": "EPSG","code": 8806}},{"name": "False northing","value": 0,"unit": "metre","id": {"authority": "EPSG","code": 8807}}]},"coordinate_system": {"subtype": "Cartesian","axis": [{"name": "Easting","abbreviation": "E","direction": "east","unit": "metre"},{"name": "Northing","abbreviation": "N","direction": "north","unit": "metre"}]},"usages": [{"scope": "Engineering survey, topographic mapping.","area": "Europe between 6°W and 0°W: Faroe Islands offshore; Ireland - offshore; Jan Mayen - offshore; Norway including Svalbard - offshore; Spain - mainland - onshore and offshore.","bbox": {"south_latitude": 35.26,"west_longitude": -6,"north_latitude": 80.49,"east_longitude": 0.01}},{"scope": "Pan-European conformal mapping at scales larger than 1:500,000.","area": "Europe between 6°W and 0°W and approximately 35°15''N to 80°30''N.","bbox": {"south_latitude": 35.26,"west_longitude": -6.01,"north_latitude": 80.49,"east_longitude": 0}}],"id": {"authority": "EPSG","code": 25830}}';

CREATE OR REPLACE VIEW raw_sample AS
SELECT *
FROM read_parquet('data/medallion/bronze/raw_sample/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW gps_reading_v2 AS
SELECT *
FROM read_parquet('data/medallion/bronze/gps_reading_v2/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW accel_reading_v2 AS
SELECT *
FROM read_parquet('data/medallion/bronze/accel_reading_v2/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW device_session_v2 AS
SELECT *
FROM read_parquet('data/medallion/bronze/device_session_v2/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW motis_segment_v4 AS
SELECT *
FROM read_parquet('data/medallion/bronze/motis_segment_v4/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW motis_polyline_v2 AS
SELECT *
FROM read_parquet('data/medallion/bronze/motis_polyline_v2/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW motis_source_v5 AS
SELECT *
FROM read_parquet('data/medallion/bronze/motis_source_v5/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW train_segment_v4 AS
SELECT * EXCLUDE ("geometry_projected") REPLACE (ST_SetCRS("geometry", 'OGC:CRS84') AS "geometry")
FROM read_parquet('data/medallion/silver/train_segment_v4/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW train_segment_v4_de AS
SELECT * REPLACE (ST_SetCRS("geometry", 'OGC:CRS84') AS "geometry", ST_SetCRS("geometry_projected", epsg_25832()) AS "geometry_projected")
FROM read_parquet('data/medallion/silver/train_segment_v4/country=DE/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW train_segment_v4_gb AS
SELECT * REPLACE (ST_SetCRS("geometry", 'OGC:CRS84') AS "geometry", ST_SetCRS("geometry_projected", epsg_25830()) AS "geometry_projected")
FROM read_parquet('data/medallion/silver/train_segment_v4/country=GB/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW session_v3 AS
SELECT * EXCLUDE ("geometry_projected") REPLACE (ST_SetCRS("geometry", 'OGC:CRS84') AS "geometry")
FROM read_parquet('data/medallion/silver/session_v3/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW session_v3_de AS
SELECT * REPLACE (ST_SetCRS("geometry", 'OGC:CRS84') AS "geometry", ST_SetCRS("geometry_projected", epsg_25832()) AS "geometry_projected")
FROM read_parquet('data/medallion/silver/session_v3/country=DE/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW session_v3_gb AS
SELECT * REPLACE (ST_SetCRS("geometry", 'OGC:CRS84') AS "geometry", ST_SetCRS("geometry_projected", epsg_25830()) AS "geometry_projected")
FROM read_parquet('data/medallion/silver/session_v3/country=GB/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW session_sample_v3 AS
SELECT * EXCLUDE ("geometry_projected") REPLACE (ST_SetCRS("geometry", 'OGC:CRS84') AS "geometry")
FROM read_parquet('data/medallion/silver/session_sample_v3/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW session_sample_v3_de AS
SELECT * REPLACE (ST_SetCRS("geometry", 'OGC:CRS84') AS "geometry", ST_SetCRS("geometry_projected", epsg_25832()) AS "geometry_projected")
FROM read_parquet('data/medallion/silver/session_sample_v3/country=DE/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW session_sample_v3_gb AS
SELECT * REPLACE (ST_SetCRS("geometry", 'OGC:CRS84') AS "geometry", ST_SetCRS("geometry_projected", epsg_25830()) AS "geometry_projected")
FROM read_parquet('data/medallion/silver/session_sample_v3/country=GB/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW train_session_v4 AS
SELECT * EXCLUDE ("geometry_projected") REPLACE (ST_SetCRS("geometry", 'OGC:CRS84') AS "geometry")
FROM read_parquet('data/medallion/silver/train_session_v4/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW train_session_v4_de AS
SELECT * REPLACE (ST_SetCRS("geometry", 'OGC:CRS84') AS "geometry", ST_SetCRS("geometry_projected", epsg_25832()) AS "geometry_projected")
FROM read_parquet('data/medallion/silver/train_session_v4/country=DE/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW train_session_v4_gb AS
SELECT * REPLACE (ST_SetCRS("geometry", 'OGC:CRS84') AS "geometry", ST_SetCRS("geometry_projected", epsg_25830()) AS "geometry_projected")
FROM read_parquet('data/medallion/silver/train_session_v4/country=GB/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW train_session_sample_v3 AS
SELECT * EXCLUDE ("geometry_projected") REPLACE (ST_SetCRS("geometry", 'OGC:CRS84') AS "geometry")
FROM read_parquet('data/medallion/silver/train_session_sample_v3/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW train_session_sample_v3_de AS
SELECT * REPLACE (ST_SetCRS("geometry", 'OGC:CRS84') AS "geometry", ST_SetCRS("geometry_projected", epsg_25832()) AS "geometry_projected")
FROM read_parquet('data/medallion/silver/train_session_sample_v3/country=DE/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW train_session_sample_v3_gb AS
SELECT * REPLACE (ST_SetCRS("geometry", 'OGC:CRS84') AS "geometry", ST_SetCRS("geometry_projected", epsg_25830()) AS "geometry_projected")
FROM read_parquet('data/medallion/silver/train_session_sample_v3/country=GB/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW water_crossing_v2 AS
SELECT * EXCLUDE ("geometry_projected") REPLACE (ST_SetCRS("geometry", 'OGC:CRS84') AS "geometry")
FROM read_parquet('data/medallion/silver/water_crossing_v2/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW water_crossing_v2_de AS
SELECT * REPLACE (ST_SetCRS("geometry", 'OGC:CRS84') AS "geometry", ST_SetCRS("geometry_projected", epsg_25832()) AS "geometry_projected")
FROM read_parquet('data/medallion/silver/water_crossing_v2/country=DE/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW water_crossing_v2_gb AS
SELECT * REPLACE (ST_SetCRS("geometry", 'OGC:CRS84') AS "geometry", ST_SetCRS("geometry_projected", epsg_25830()) AS "geometry_projected")
FROM read_parquet('data/medallion/silver/water_crossing_v2/country=GB/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW session_crossing_v3 AS
SELECT *
FROM read_parquet('data/medallion/silver/session_crossing_v3/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW train_session_crossing_v1 AS
SELECT *
FROM read_parquet('data/medallion/silver/train_session_crossing_v1/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW extract_manifest_v3 AS
SELECT *
FROM read_parquet('data/medallion/bronze/extract_manifest_v3/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW evaluation_run_v7 AS
SELECT * REPLACE (to_milliseconds("horizon") AS "horizon", to_milliseconds("last_moment") AS "last_moment", to_milliseconds("ramp") AS "ramp", to_milliseconds("warm_up") AS "warm_up")
FROM read_parquet('data/medallion/gold/evaluation_run_v7/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW evaluation_session_v3 AS
SELECT * REPLACE (to_milliseconds("duration") AS "duration", to_milliseconds("scored_duration") AS "scored_duration")
FROM read_parquet('data/medallion/gold/evaluation_session_v3/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW evaluation_episode_v1 AS
SELECT *
FROM read_parquet('data/medallion/gold/evaluation_episode_v1/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW evaluation_outcome_v3 AS
SELECT *
FROM read_parquet('data/medallion/gold/evaluation_outcome_v3/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW evaluation_summary_v3 AS
SELECT * REPLACE (to_milliseconds("scored_duration") AS "scored_duration", to_milliseconds("lead_p10") AS "lead_p10", to_milliseconds("lead_median") AS "lead_median", to_milliseconds("lead_p90") AS "lead_p90")
FROM read_parquet('data/medallion/gold/evaluation_summary_v3/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW evaluation_skew_v2 AS
SELECT * REPLACE (to_milliseconds("offset_p10") AS "offset_p10", to_milliseconds("offset_median") AS "offset_median", to_milliseconds("offset_p90") AS "offset_p90")
FROM read_parquet('data/medallion/gold/evaluation_skew_v2/**/*.parquet', hive_partitioning = true);

CREATE OR REPLACE VIEW evaluation_split_v1 AS
SELECT *
FROM read_parquet('data/medallion/gold/evaluation_split_v1/**/*.parquet', hive_partitioning = true);
