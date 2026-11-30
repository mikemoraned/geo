# Current Slice: the security upgrades that need no SedonaDB move

### Target

`just audit` reports advisories that some upgrades clear without moving SedonaDB, so they can land
before the next arrow generation:

- **duckdb from 1.10501 to 1.20001.** libduckdb-sys 1.10501 builds with zip 6.0.0, which carries
  seven advisories, among them RUSTSEC-2026-0367 and RUSTSEC-2026-0368. libduckdb-sys 1.20001
  builds without zip.
- **nmea from 0.7 to 0.8 in `crates/predictor`, and rstar from 0.13 to 0.14 in the workspace.**
  Both resolve heapless 0.9.4, which clears the nine unsound advisories against heapless 0.8.

### Decisions

- **heapless 0.8 stays in the lock until geo moves.** rstar 0.12 reaches the lock through geo
  0.31 and 0.32, and `sedona-geo` 0.4.1 resolves geo 0.31. The upgrade removes heapless 0.8 from
  the crates the repo pins, not from the lock.
- **The nmea move needs a device build.** The device shares `crates/predictor`, and its own lock
  in `crates/platform/m5/m5plus` holds nmea 0.7. heapless 0.8 also reaches the device through
  embassy-sync and mipidsi, which the move leaves in place. `just audit` reads only the
  workspace lock.

#### Rejected / deferred

- **pyo3 0.28.3**, with RUSTSEC-2026-0176 and RUSTSEC-2026-0177, waits for arrow 59. pyo3-arrow
  0.19 is the first release on pyo3 0.29, and it builds on arrow 59, which SedonaDB 0.6.0 is the
  first to use.
- **quick-xml 0.38.4**, with RUSTSEC-2026-0194 and RUSTSEC-2026-0195, waits for object_store
  0.14, the first release that resolves quick-xml 0.41. object_store moves with the arrow
  generation.
- **The unmaintained crates** have no fixed release to move to: chrono, chrono-tz, humantime,
  paste, pin-utils, generational-arena, bincode, proc-macro-error, unsafe-libyaml, and
  astral-tokio-tar. They wait for an upgrades slice.

#### Open questions

- **Whether DuckDB 2.0 changes what the store relies on.** duckdb 1.20001 is DuckDB 2.0.1, and
  [2026-11-15-duckdb-types.md](2026-11-15-duckdb-types.md) records how DuckDB 2.0.0 reads the
  store's types through the Python package. The workspace's Rust crate is on DuckDB 1.5.1.
- **Where rkyv 0.7.46, atomic-polyfill, and heapless 0.6.1 and 0.7.17 come from.** All four are in
  the workspace lock, and `cargo tree` finds no path to any of them. The answer decides whether
  this slice can clear the rkyv advisory, RUSTSEC-2026-0235.
