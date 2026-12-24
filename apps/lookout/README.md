# lookout

Tells you what is coming up as you travel: which water crossings you are about to pass, how far
off they are, and when you reach them at the speed you are going. It runs on [an M5StickC
PLUS2](docs/device.md) and [in a browser](docs/web.md), over the same core.

What is here, and where to read about it:

- [architecture.md](docs/architecture.md) — how an observation reaches the store, and what is
  derived from it.
- [medallion.md](docs/medallion.md) — the store the pipeline fills.
- [telemetry.md](docs/telemetry.md), [overture.md](docs/overture.md),
  [motis.md](docs/motis.md) — the wire a device sends, and the two upstream sources.
- [device.md](docs/device.md), [web.md](docs/web.md) — what each platform is like.
- `crates/*/README.md` — what each crate decides.

## Running the recipes

`just` recipes run from this directory, and `just --list` is the index. Setting up a machine is
`just prerequisites`: `rerun`, `wasm-pack`, `cargo-insta`, `cargo-mutants`, and `cargo-audit` from
cargo, and [`mlt`](https://github.com/maplibre/maplibre-tile-spec) from its repository. Then DuckDB
for the multi-engine test, PROJ and jq for `crs-definitions`,
[tippecanoe](https://github.com/felt/tippecanoe) for the map's tiles,
[Deno](https://deno.com) for the snapshot tests of the browser's picture, and the wasm target.
`mlt` converts tippecanoe's tiles to MapLibre Tile.
`cargo-insta` reviews a changed snapshot, `cargo-mutants` runs the mutation tests, and
`cargo-audit` checks the crates for advisories.

A fresh worktree carries bronze and derives the rest: `just init` fills in the Overture extract
and re-derives every silver dataset. The extract comes from a local mirror of the Overture bucket
when its drive is mounted, and from the public bucket otherwise; no live source is touched either
way. [`tools/overture-mirror`](../../tools/overture-mirror/README.md) makes the mirror and states
where it is.

Gold is packed when it is needed rather than by `init`, and each packing adopts what it wrote:
`crossings.version` and `map.version` name the versions in play. The device's build script
reads the first to decide what to embed, and `just deploy` passes both to the image build, so a
board and a page are built against the same crossings.

## What is generated

The wasm module, and the crossings and sessions a page fetches, are copied into the directory
`server` serves them from. All three are gitignored: the Docker builder stage runs the same
commands for a deploy, so what is served is built rather than committed.

The browser libraries in `crates/server/static/vendor` are generated too, but committed. `just
vendor` replaces them with each package at the version the Justfile pins. A package that ships
modules a page can import, such as MapLibre GL JS, comes as its own files, through
[jsDelivr](https://www.jsdelivr.com). Any other comes as [esm.sh](https://esm.sh)'s bundle of it:
one module a page imports without a bundler. Each file is named for its package and version, such
as `d3-geo-3.1.1.js`, and a page imports it by that name. Run `just vendor` after changing a
version or adding a library, and update the imports to match.

MapLibre GL JS looks for its worker beside itself under the worker's unversioned name, so a page
that uses it names the worker's versioned file through `setWorkerUrl`.

## The python extensions

Four crates are pyo3 extension modules: [medallion-py](crates/medallion-py/README.md) for the
store, [rerun-py](crates/platform/rerun-py/README.md) for replaying a session through the
predictor, [session-crossings-py](crates/session-crossings-py/README.md) for the session crossings
matching's steps, and [evaluation-py](crates/evaluation-py/README.md) for the evaluation's steps. Each one's API reference is its docstrings, which pyo3 publishes from
the doc comments in its `src/lib.rs`, so `help(…)` in a notebook or a REPL is the documentation.

A notebook takes an extension through its own inline script metadata, since marimo notebooks here
run `--sandbox`. The path resolves relative to the notebook:

```python
# /// script
# dependencies = ["lookout-medallion", ...]
#
# [tool.uv.sources]
# lookout-medallion = { path = "../../crates/medallion-py" }
# ///
```

Run such a notebook with `uv run --no-project <notebook>.py`. Nothing needs installing first, since
uv builds the extension with maturin.

uv rebuilds an extension when a file named under `cache-keys` in its `pyproject.toml` changes. The
list names the crate's sources, those of the workspace crates it builds on, and the workspace's
`Cargo.toml` and `Cargo.lock`. When an extension comes to depend on another workspace crate, add
that crate's `Cargo.toml` and sources to its list. A change to an unlisted crate leaves the old
extension in place. To force a rebuild, pass `--reinstall-package <package>` to `uv run`.

[The notebooks' README](notebooks/README.md) holds advice for writing a notebook, such as how to
draw a grid's cells on a map.

## Testing

`just test` runs everything, `just test-no-docker` everything a sandbox can. Both run the doctests
separately from nextest, which does not support them. Both also run `just test-doc-links`, which
checks with [doclinks](https://github.com/mikemoraned/doclinks) that the links between these docs,
and between the shared Claude Code files in `.claude/shared/`, still resolve.

`just mutants-on-diff` runs [cargo-mutants](https://mutants.rs/) over the Rust a branch changes
from `origin/main`, and `just mutants-on-diff-no-docker` does the same without the Docker tests.
Arguments after the recipe's name go to cargo-mutants, so `-f <glob>` narrows the run to some
files, and `--in-place` mutates this checkout rather than a copy. If a glob holds `*`, quote it
twice, as `-f "'crates/server/**'"`, since the recipe passes it to the shell unquoted. Each mutant runs under nextest,
which [stops at the first failing test](https://mutants.rs/nextest.html). `.cargo/mutants.toml`
leaves out binaries and build scripts. Mutants that survive mark code that the tests never check.

The recipes diff with `git diff --relative`, run from this directory. cargo-mutants matches a
diff's paths against the workspace's own, and a plain `git diff` names each file from the
repository root, so none of its paths match. The base is `origin/main`, since a local `main`
matches it only while it is pulled.

`just audit` runs [cargo-audit](https://docs.rs/cargo-audit/) over `Cargo.lock`, and reports each
crate that has an advisory in the [RustSec database](https://rustsec.org/). `just audit-update`
runs [`cargo update`](https://doc.rust-lang.org/cargo/commands/cargo-update.html) on each flagged
crate, which moves it to the newest release its dependents' version requirements allow. If the
audit flags nothing, it updates nothing. It then audits again. A crate the second audit still
flags needs a release outside those requirements, so a dependent's requirement in a `Cargo.toml`
has to change first.
