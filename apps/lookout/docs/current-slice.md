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

Decisions taken before starting, as each changes what gets built. Confirmed 2026-11-30.

- **heapless 0.8 stays in the lock until geo and SedonaDB move.** rstar 0.12 reaches the lock
  through geo 0.31 and 0.32, and `sedona-geo` 0.4.1 resolves geo 0.31. `sedona-geo-generic-alg`
  0.4.1 also pins rstar 0.13. The upgrade removes heapless 0.8 from the crates the repo pins, not
  from the lock.
- **heapless 0.6.1 and 0.7.17, and atomic-polyfill, stay in the lock and are never built.** geo-types
  0.7.19 lists rstar 0.8 to 0.11 as optional dependencies, and the lock records them although no
  feature turns them on. Their advisories are warnings, so they leave `just audit`'s exit code
  alone.
- **rkyv 0.7.46 is in the lock only through a weak feature.** duckdb 1.10501 pulls rust_decimal,
  and rust_decimal's `std` feature names `rkyv?/std`. Cargo locks a weak dependency without
  building it. duckdb 1.20001 lists rust_decimal as optional, so the move can drop rkyv from the
  lock.
- **If rkyv stays, `.cargo/audit.toml` ignores RUSTSEC-2026-0235.** The ignore cites the weak
  feature, so `just audit` fails only on a crate the build compiles. The alternative, leaving it
  flagged, keeps the audit failing until rust_decimal or duckdb drops the feature.
- **The duckdb move swaps arrow 58 for arrow 60, and adds no arrow generation.** duckdb 1.20001
  builds on arrow 60, and duckdb 1.10501 is the only crate on arrow 58. The multi-engine test reads
  rows through duckdb's SQL API and never passes an arrow array between generations.
- **The engine is already DuckDB 2.0.** The workspace links Homebrew's libduckdb, which is 2.0.0, so
  the Rust bindings move from 1.5.1 to 2.0.1 without the engine changing.
- **Homebrew's DuckDB moves to 2.0.1 before the bindings do.** Homebrew carries 2.0.1, so the
  bindings, the engine they link, and the Python package all land on one release.
- **medallion-py's dev `duckdb` moves to 2.0.1 too.** The Python tests then read the store with the
  engine the Rust test links. Leaving it waits for an upgrades slice and keeps two engines in the
  tests.
- **Each upgrade is a commit of its own.** duckdb, the Python duckdb, rstar, and nmea each land
  separately, so a regression bisects to one move.
- **The nmea move needs a device build and a flash.** The device shares `crates/predictor`, and its
  own lock in `crates/platform/m5/m5plus` holds nmea 0.7. heapless 0.8 also reaches the device
  through embassy-sync and mipidsi, which the move leaves in place. `just audit` reads only the
  workspace lock. The flash checks the parser on live sentences from the receiver.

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

### Tasks

#### duckdb 1.20001

- [x] Run `brew upgrade duckdb` to reach 2.0.1 — yours, outside the sandbox
- [x] Move `duckdb` in the workspace `Cargo.toml` to `1.20001`
- [x] Run `cargo test -p medallion --test multi_engine`
- [x] Confirm that zip 6.0.0 and arrow 58 have left `Cargo.lock`, and check whether rkyv has
- [-] If rkyv stays, add `.cargo/audit.toml` ignoring RUSTSEC-2026-0235, with the weak feature as
  its reason — moot: duckdb 1.20001 drops rust_decimal, and rkyv with it

#### duckdb 2.0.1 in medallion-py

- [x] Move the dev `duckdb` pin in `crates/medallion-py/pyproject.toml` to `2.0.1`
- [x] Run `just test-python`, which covers `tests/test_write_silver.py` — ran medallion-py's
  tests alone, as no other project pins duckdb

#### rstar 0.14

- [x] Move `rstar` in the workspace `Cargo.toml` to `0.14`
- [x] Run `cargo test -p session_crossings`, which builds the `RTree` in `src/matching.rs` — ran
  through `cargo nextest run --profile no-docker`, since the `geo` test target needs a filled
  store and only `just test-geo` runs it

#### nmea 0.8

- [x] Move `nmea` in `crates/predictor/Cargo.toml` to `0.8`, and fix `src/parser.rs` for any API
  change
- [x] Run `cargo test -p predictor`
- [x] Run `cargo update -p nmea` in `crates/platform/m5/m5plus`, then `just m5plus-build`
- [-] Flash with `just m5plus-flash`, and paste back the boot log with fixes parsed — yours. Moot:
  the device was out of reach, so the move rests on the predictor's tests, whose fixes are all
  synthetic

#### Wrap-up

- [x] Check free disk before the workspace test build, as `working-with-claude.md` sets out
- [ ] Run `just test-no-docker`, then `just test` for the Docker tests — yours
- [x] Run `just audit`, and confirm that only the pyo3 and quick-xml vulnerabilities remain

### Pending refactors

- [x] Give `session_rows` the `store` fixture's root in `crates/evaluation-py/tests/test_bootstrap.py`.
  Its `summary` fixture passes no `root`, so it reads the store in the repo, and fails with
  `dataset train_session_crossing_v1 in silver does not exist` in a checkout without one. Done
  through a module-scoped store instead, since `summary` is module-scoped and `store` is not. It
  holds one pass for a session outside the test, as an empty table writes no dataset
