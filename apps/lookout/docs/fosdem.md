# Proposed Title

"Lookout: your partner in exploring the world via train"

# Abstract

I travel a lot on trains, partly because of what you can see out of the window. However, interesting things can often go by in seconds; one blink and you'll miss it.

["Lookout"](https://geo.houseofmoran.io/posts/2026-11-21/) is designed to be like a partner sitting next to you, who can say what's coming up *slightly further ahead*.

Lookout combines:
* Open geospatial data from [Overture Maps](https://overturemaps.org) about water bodies and train lines
* [SedonaDB](https://sedona.apache.org/sedonadb/latest/)/[DataFusion](https://datafusion.apache.org/index.html) processing as part of a [medallion architecture](https://motherduck.com/glossary/medallion-architecture/) to derive water crossings and distil data down for deployment on devices
* A shared Rust [Crux core](https://redbadger.github.io/crux/overview.html) running both in a website via WASM as a web component, and natively on an embedded [M5Stack](https://m5stack.com) device with an attached GPS sensor.

It is built to cope with inaccurate GPS and intermittent connectivity.

This talk covers how the architecture was built. It also covers the geo-specific offline evaluation methods used to measure precision/recall. These are grounded in real GPS samples I recorded live, and in [MOTIS](https://github.com/motis-project/motis)-sourced data for the United Kingdom and Germany.

# Submission notes

The abstract is for a 35-minute talk. A 10-minute lightning talk could cover one part of it instead: the live architecture or the offline evaluation.
