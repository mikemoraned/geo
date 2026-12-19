TARGET := "macos-arm64"
VERSION := "v2.11.4"
MOTIS_ARCHIVE := "motis-" + VERSION + "-" + TARGET + ".tar.bz2"

# Install yq, which the recipes use.
prerequisites:
    brew install yq
