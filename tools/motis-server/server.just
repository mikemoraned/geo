MOTIS_DIR := "motis_server"
GEO_DATA_DIR := "../geo_data"

create_dirs:
    mkdir -p {{ MOTIS_DIR }}
    mkdir -p {{ GEO_DATA_DIR }}

# Download Motis's release into the directory the countries share, unless an earlier run has, and unpack it into this country's server.
download_motis: create_dirs
    if [ ! -f ../{{ MOTIS_ARCHIVE }} ]; then time wget https://github.com/motis-project/motis/releases/download/{{VERSION}}/motis-{{TARGET}}.tar.bz2 -O ../{{ MOTIS_ARCHIVE }}.part && mv ../{{ MOTIS_ARCHIVE }}.part ../{{ MOTIS_ARCHIVE }}; fi
    cd {{ MOTIS_DIR }} && tar xf ../../{{ MOTIS_ARCHIVE }}

# Have the import route high-speed, long-distance, night, and regional rail along OSM track, in place of the timetable's shapes. Every other class keeps the timetable's.
[working-directory: 'motis_server']
route_shapes: prerequisites
    yq -i '.timetable.route_shapes = {"mode": "all", "clasz": {"BUS": false, "COACH": false, "RIDESHARING": false, "ODM": false, "TRAM": false, "SUBWAY": false, "SUBURBAN": false, "FUNICULAR": false, "SHIP": false}}' config.yml

[working-directory: 'motis_server']
motis_server:
    ./motis server

# Have the imported server listen on this country's port, so the countries' servers run side by side. Restart the server to pick it up.
[working-directory: 'motis_server']
server_port: prerequisites
    yq -i '.server.port = "{{ PORT }}"' data/config.yml
