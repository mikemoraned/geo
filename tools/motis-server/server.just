MOTIS_DIR := "motis_server"
GEO_DATA_DIR := "../geo_data"

create_dirs:
    mkdir -p {{ MOTIS_DIR }}
    mkdir -p {{ GEO_DATA_DIR }}

# Unpack the shared Motis release into this country's server.
unpack_motis: create_dirs
    cd {{ MOTIS_DIR }} && tar xf ../../{{ MOTIS_ARCHIVE }}

# Have the import draw the sea from OSM's land polygons.
[working-directory: 'motis_server']
coastline: prerequisites
    yq -i '.tiles.coastline = "../{{ GEO_DATA_DIR }}/{{ LAND_POLYGONS }}"' config.yml

# Have the import route rail along OSM track, in place of the timetable's shapes.
[working-directory: 'motis_server']
route_shapes: prerequisites
    yq -i '.timetable.route_shapes = {"mode": "all", "clasz": {"BUS": false, "COACH": false, "RIDESHARING": false, "ODM": false, "TRAM": false, "SUBWAY": false, "SUBURBAN": false, "FUNICULAR": false, "SHIP": false}}' config.yml

# Serve this country's import.
[working-directory: 'motis_server']
motis_server:
    ./motis server

# Set this country's port in the imported config. Restart the server to pick it up.
[working-directory: 'motis_server']
server_port: prerequisites
    yq -i '.server.port = "{{ PORT }}"' data/config.yml
