TARGET := "macos-arm64"
VERSION := "v2.11.4"
MOTIS_ARCHIVE := "motis-" + VERSION + "-" + TARGET + ".tar.bz2"
LAND_POLYGONS := "land-polygons-complete-4326.zip"

# Install yq, which the recipes use.
prerequisites:
    brew install yq
