# Proposed Title

"Lookout: your partner in exploring the world via Train"

# Abstract

I travel a lot on trains, partly because of what you can see out of the window. However, interesting things can often go by in seconds; one blink and you'll miss it.

["Lookout"](https://geo.houseofmoran.io/posts/2026-11-21/) is designed to be like a partner sitting next to you, who can say what's coming up *slightly further ahead*.

This was achieved by combining:
* [Open GeoSpatial data](https://overturemaps.org) about Water bodies and Train lines
* [SedonaDB](https://sedona.apache.org/sedonadb/latest/)/[Datafusion](https://datafusion.apache.org/index.html) processing as part of a [Medallion Architecture](https://motherduck.com/glossary/medallion-architecture/) to derive Water Crossings and distill data down for deployment on Device
* A shared Rust [Crux core](https://redbadger.github.io/crux/overview.html) running both in a website via WASM as a Web Component, and natively on an embedded [M5Stack](https://m5stack.com) device with an attached GPS sensor.

A bias was always towards performing well in a hostile environment of innaccurate GPS and intermittent connectivity.

This talk will cover how this architecture was implemented but also how different Geo-specific Offline Evaluation methods were used to measure precision/recall, grounded in real GPS samples recorded live by the author and also via [MOTIS](https://github.com/motis-project/motis)-sourced data for United Kingdom and Germany.

# Submission notes

The Abstract was designed for a 35-minute session, but this could also be subsetted to a smaller 10 minute Lightning Talk covering one of the areas. For example, on the live architecure, or on offline evaluation, or some further subset, whichever looks most interesting.
