# Proposed Title

"Lookout: your partner in exploring the world via train"

# Abstract

I travel a lot on trains, partly because of what you can see out of the window. However, interesting things can often go by in seconds; one blink and you'll miss it.

["Lookout"](https://geo.houseofmoran.io/posts/2026-11-21/) is designed to be like a partner sitting next to you, who can say what's coming up *slightly further ahead*.

This was achieved by combining:
* [Open geospatial data](https://overturemaps.org) about water bodies and train lines
* [SedonaDB](https://sedona.apache.org/sedonadb/latest/)/[DataFusion](https://datafusion.apache.org/index.html) processing as part of a [medallion architecture](https://motherduck.com/glossary/medallion-architecture/) to derive water crossings and distil data down for deployment on devices
* A shared Rust [Crux core](https://redbadger.github.io/crux/overview.html) running both in a website via WASM as a web component, and natively on an embedded [M5Stack](https://m5stack.com) device with an attached GPS sensor.

A bias was always towards performing well in a hostile environment of inaccurate GPS and intermittent connectivity.

This talk will cover how this architecture was implemented but also how different geo-specific offline evaluation methods were used to measure precision/recall, grounded in real GPS samples recorded live by the author and also via [MOTIS](https://github.com/motis-project/motis)-sourced data for United Kingdom and Germany.

# Submission notes

The abstract was designed for a 35-minute session, but this could also be subsetted to a smaller 10 minute lightning talk covering one of the areas. For example, on the live architecture, or on offline evaluation, or some further subset, whichever looks most interesting.
