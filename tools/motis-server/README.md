# motis-server

Runs a [MOTIS](https://github.com/motis-project/motis) server for each country. Germany (`de`)
listens on port 10000 and Great Britain (`gb`) on 10001, so both run at once.

## Usage

Run from this directory:

```sh
just prerequisites
just shared_motis_setup  # download what the countries share, once
just gb setup            # download and import
just gb motis_server  # serve http://localhost:10001
just clean            # delete every download and import
```

## Layout

- `geo_data/` holds every country's downloads, and OSM's
  [land polygons](https://osmdata.openstreetmap.de/data/land-polygons.html). MOTIS draws the sea
  as what the land polygons leave uncovered.
- The MOTIS release archive is downloaded once, here, and unpacked into each country's
  `motis_server/`. `motis.just` pins its version, from MOTIS's
  [releases](https://github.com/motis-project/motis/releases).
- `<country>/motis_server/data/` holds the country's import.

`motis import` writes `data/config.yml`, which the server reads. The import does not carry the port
or Germany's realtime feed, so `setup` sets them in that file afterwards.

## Germany

The timetable is DELFI's nationwide GTFS, from [opendata-oepnv.de](https://www.opendata-oepnv.de),
under CC-BY-4.0. It carries train numbers in `trip_short_name`, and route types 101 and 102, so
long-distance trains classify as `HIGHSPEED_RAIL` and `LONG_DISTANCE`. gtfs.de's free feed carries
neither. [Transitous](https://github.com/public-transport/transitous)'s import script names trains
such as `ICE 123`.

Realtime comes from DELFI's GTFS-RT feed, which carries trip updates and service alerts. gtfs.de's
realtime feed uses other trip and stop ids, so about 99.9% of its trip updates fail to match DELFI's
timetable.

## Great Britain

The timetable is [gb-transit](https://github.com/planarnetwork/gb-transit)'s National Rail feed,
without its shapes. `gb/scripts/gb-rail.lua` keeps only rail, with Transitous's route types. The
import's log leaves out the error MOTIS logs for each trip of a route that script drops.
