# Working with Claude on geo

Corrections and confirmed working practices that hold only in geo, beyond what CLAUDE.md and
[working-with-claude.md](../shared/memory/working-with-claude.md) state.

## Flashing the M5 device

Claude cannot open the serial port: every `/dev/cu.*` open returns `EPERM` from its process
tree, including with the Bash sandbox disabled, so it is a session-level restriction with no
workaround. Build and verify in-session, then hand over `! cd <spike-dir> && just flash` and
read the boot log pasted back. Plan device work around that: put anything checkable into the
startup log, so one flash round-trip answers the question.

## Building the firmware

A firmware build runs outside the sandbox, so Claude cannot run it. When a change touches the
device shell, ask the user to run `! cd apps/lookout && just m5plus-build` and read the result
pasted back. Never leave the build undone with a note that it could not run: an unbuilt change
fails later, far from its cause.

## Migrating the store

A one-off migration of the store, such as a backfill binary, follows the
[spike rule](../shared/memory/working-with-claude.md#spikes): commit it with the data it rewrote, then remove it in
a later commit.

Write the migration at the level of the row types. Map each old row type to the new one in Rust.
Read the old version through medallion's `Query`, and write the new version through its writers.
Reading parquet files directly, or parsing the store's file and partition names, repeats layout
rules that medallion holds. Copy only what those interfaces show. A file's write instant does
not show through them, so the copy's files carry the instant of the copy.

Pause before deleting the old version's files or the migration binary, so the user can inspect
what the migration did.

## Notebooks

See [`.claude/rules/lookout-notebooks.md`](../rules/lookout-notebooks.md).

## External services

Claude sends no request to an external service such as Transitous, not even one within its usage
policy. The user runs every capture or check against one. When a change needs measuring against a
live service, apply it to the real code in small steps, and hand over the command for each.

## Tests

See [testing-limits.md](testing-limits.md) for what a passing run in the sandbox proves.

## Builds and disk

A test build of the whole workspace in the dev profile fills tens of gigabytes. With full debug
info it took `target/debug` to 43 GB. With `CARGO_PROFILE_DEV_DEBUG=line-tables-only` it took
17 GB, 16 GB of it the workspace's own test binaries, each of which links DataFusion. During those
builds swap reached 17 GB, and swap files take space on the same disk.

When a build would relink the workspace:

1. Ask the user whether a build or test run of theirs is using the target directory. `cargo clean`
   does not wait for a running build, and the sandbox shows no other process.
2. Clear the workspace crates' dev artefacts. `cargo clean --profile dev`, with a `-p` for each
   package `cargo metadata --no-deps` lists, keeps the third-party builds.
3. If less than 25 GB is free, build with `CARGO_PROFILE_DEV_DEBUG=line-tables-only`,
   `CARGO_INCREMENTAL=0`, and two build jobs. The first build after the switch recompiles every
   third-party crate.
4. Watch free disk until the build ends. The capture's poller writes to the same disk, and a full
   disk loses its polls.

Clearing can free far less than it removes, because a Time Machine local snapshot keeps every file
that existed when it was taken. On 2 November 2026, about 195 GiB deleted after one snapshot freed
under 3 GiB. Free disk rose from 11 GiB to 185 GiB once `tmutil deletelocalsnapshots <date>` ran.
The command printed a failure all the same, so judge it by free disk. The sandbox hides all this:
`tmutil listlocalsnapshots /` lists nothing there, and `diskutil` cannot reach its daemon, so the
user runs both `tmutil` commands. Check free disk after clearing, and keep the third-party builds
unless the space is needed.

Any other build of a python extension's crates slows the next uv build of that extension. On
6 November 2026, uv rebuilt `evaluation-py` in 36 s with nothing run between. It took 9 minutes
after `cargo clippy` ran on the extension's crate, and 7 minutes after a marimo sandbox installed
the extension. Run cargo on an extension's crate after its python tests, not between two of their
builds, and expect the first test build after a notebook session to take minutes.
