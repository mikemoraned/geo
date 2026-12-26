# geo

See [README.md](README.md) for what geo is. This file covers how to work on it.

geo is an umbrella monorepo for geo-related projects, containing different areas:
* `apps/`: individual apps, e.g. `linzer`
* `web`: a top-level blog, at https://geo.houseofmoran.io
* `questions/`: data explorations, typically in notebooks, uv-managed
* `spikes/`: throwaway code from experiments, kept as a record of what was done; don't use it directly
* `tools/`: shared tools e.g. a motis-server

## Memory (read before starting)

**Every memory belongs in this repo, in `.claude/memory/`, or in claude-dev's `memory/` when it
holds in any project — never in Claude Code's external memory store.** The Memory section of
[`working-with-claude.md`](.claude/shared/memory/working-with-claude.md#memory) gives the reasons.

Read the relevant note before working on that area, and add or update one when you learn
something a future session shouldn't have to re-derive. Index new notes here.

**Notes hold how we work; `docs/` holds what we have discovered.** A fact about the system
itself — the hardware, an upstream API, a data format, the shape of the pipeline — belongs in
an app's `docs/`, written for anyone working on the code rather than for Claude. Notes are
for working practice and for the limits of this environment. Current notes:

- [`.claude/shared/memory/python-conventions.md`](.claude/shared/memory/python-conventions.md) —
  keep Python minimal, in a uv project dir, no low-level fiddliness, and polars rather than pandas
- [`.claude/shared/memory/docs-style.md`](.claude/shared/memory/docs-style.md) — reference docs
  are written abstractly (no component names in rules) and in dry language, a README change cites
  the sources behind it, another project is linked at its first mention, and an interface is a
  trait, not a port
- [`.claude/shared/memory/test-expectations.md`](.claude/shared/memory/test-expectations.md) — a
  test writes its expected values as literals, never through the code's own constants or helpers,
  so a mutated constant or a renamed key fails it, and names a literal that stands for something,
  such as a box corner, in a test-local `const`, and writes a geometry from named coordinates
  rather than embedding its bytes
- [`.claude/shared/memory/open-source-dependencies.md`](.claude/shared/memory/open-source-dependencies.md)
  — prefer community-governed open-source libraries and formats, such as MapLibre's, over a
  vendor's
- [`.claude/memory/testing-limits.md`](.claude/memory/testing-limits.md) — Docker tests
  don't run in the sandbox, so binaries need running directly
- [`.claude/memory/illustrating-notebooks.md`](.claude/memory/illustrating-notebooks.md) — a
  notebook for a post only reads what the store holds, never runs or derives anything new, and
  its text names what each figure draws without stating findings
- [`.claude/shared/memory/working-with-claude.md`](.claude/shared/memory/working-with-claude.md) —
  committing only on explicit instruction, staging only the files the work changed, recording each
  step as a tree until it is committed, keeping a slice's decomposition to a plan the user can
  check, keeping formatting out of feature commits, tracing a repeat to its source before
  memoising it, keeping an optimisation only once a measurement justifies it, committing a spike
  before removing it, keeping every memory and setting in a repo, verifying a change with an
  integration test, keeping shell plain, clearing prose that states a rejected design, and writing
  a changed design as though the code had always had it
- [`.claude/memory/working-on-geo.md`](.claude/memory/working-on-geo.md) — why Claude cannot
  flash the device and asks the user to build it, writing a store migration through the row types
  and medallion's interfaces, sending no request to an external service, and fitting a workspace
  build into the free disk

Lookout's own facts are in [`apps/lookout/docs/`](apps/lookout/docs/): `medallion.md` (the
store), `architecture.md` (the pipeline), `telemetry.md` (the wire a device sends),
`device.md` (the M5 board and its GNSS receiver), `evaluation.md` (how a predictor is measured), `motis.md` (the Motis API and the German
timetable feed), `overture.md` (the reference source and what an extract takes), `access.md` (who
can record, and the risks the passkey gate accepts).

## Running Claude

Launch Claude from the repo root with `just claude`, which runs it under the safehouse sandbox.
The sandbox grants read/write inside the repo. `~/.espressif` is granted read-only, so a device
build uses the one shared ESP-IDF install rather than several gigabytes under every worktree. Two
kinds of device build write there, so each runs outside the sandbox. One is the first, which
installs ESP-IDF. The other is the first to run the `esp-idf-sys` build script after a new pip
release, since that script upgrades pip in ESP-IDF's Python environment.

Deno's cache, `~/Library/Caches/deno`, is granted read/write, so every worktree shares one copy
of the packages the JS tests import. Deno writes there whenever it compiles a module or fetches a
package the cache lacks.

marimo's state, `~/.local/state/marimo`, is granted read-only, so `marimo pair list` finds the
notebook the user runs. A marimo server records itself there, and the list reads those records.

## Prose: invoke the two writing skills before drafting

Any turn that will write or edit prose a human reads starts by invoking both skills with the Skill
tool. Prose covers `docs/`, READMEs, slice docs, commit messages, and comments. It also covers every
string in code that a person reads: an `allow`'s `reason`, an `expect` or `panic!` message, an
error's `#[error]` text, a log line, a CLI argument's help, and an assertion's message. The skills:

- `softaworks-agent-toolkit-writing-clearly-and-concisely`
- `technical-writing`

Invoke them before the first draft, not after. Drafting from memory of the rules and then
reviewing against them fails: the sentences are already written, and the review reads as
proofreading rather than rewriting, so the reader ends up copyediting word by word. Applying the
rules without invoking the skills does not count — if neither appears in the turn, the prose task
is unstarted, however finished the text looks.

A Stop hook enforces this. When a session changed prose without invoking both skills, the hook
blocks the stop and names the missing one. [prose-gate](https://github.com/mikemoraned/prose-gate)
is the gate, `.claude/settings.json` wires it, and `just prerequisites` installs it, once per
machine. It reads the transcript for the invocation rather than for the skill's name, so quoting a
rule satisfies nothing.

[Conventions / Style](#conventions--style) states what each skill covers and the three
departures this repo takes from them.

## Methodology

Slices are tracked **per app**, in that app's own `docs/` dir (e.g.
`apps/lookout/docs/`). Run the slice commands from within the app you're working on —
they operate on the `docs/` relative to your current directory:

- `/choose-slice` — pick the next slice from `docs/next-slices.md` and promote it to
  `docs/current-slice.md`
- `/decompose-slice` — break the current slice into decisions and tasks, before building any
  of it
- `/complete-slice` — archive the finished current slice into its milestone's
  `docs/completed-slices-<milestone>.md`

Each app's slice docs:

- `docs/current-slice.md` — currently active slice, its milestone, and remaining tasks
- `docs/next-slices.md` — upcoming slices, grouped by milestone
- `docs/completed-slices-<milestone>.md` — append-only history of each milestone's completed
  slices

The three slice skills and the `.claude/shared/rules/slices.md` rule are shared at the repo root
and reused across apps.

### Test-Driven Development

When doing TDD, always keep the code compiling at every step:
1. Write a stub that compiles but returns a wrong/trivial value (e.g. `0`, `false`, `""`)
2. Write tests asserting the correct behaviour — they should **fail** (wrong value, not compile error)
3. Implement correctly — tests should now pass

## Committing

- **Never `git commit` (or `git push`) without explicit approval.** Make the changes, then stop.
- At a natural commit point (or when asked to stop), propose a **pithy** commit message —
  minimal, capturing intent plus any significant changes — and show it for review. Do not commit yet.
- Commit only after the user says to. "Give me a commit message" / "what's the commit" means
  **show** the message, not run the commit.

## Conventions / Style

- **Write all prose through the two writing skills**, invoked as
  [Prose](#prose-invoke-the-two-writing-skills-before-drafting) requires. They apply to edits of
  existing prose as much as to new prose: documentation, READMEs, commit messages, comments, and
  each string in code that [Prose](#prose-invoke-the-two-writing-skills-before-drafting) lists.
  - `softaworks-agent-toolkit-writing-clearly-and-concisely` carries the general principles —
    active voice, positive form, concrete language, no needless words, and none of the puffery
    it lists.
  - `technical-writing` carries what technical text additionally needs — one term per concept,
    sentence-length caps, condition before command, procedural and descriptive passages kept
    apart, and no hedging (`should`, `may`, `simply`, `just`).
  - Reference docs additionally follow
    [`.claude/shared/memory/docs-style.md`](.claude/shared/memory/docs-style.md).
  - Three deliberate departures. **British spelling** throughout (`visualise`, `colour`,
    `metres`) and **`data` as a singular mass noun** ("data is stored") override the 1918
    source. **Permission-sense `may`** ("a projected column may additionally be
    pre-computed") stays, against the hedging rule, since it states what the rules allow
    rather than softening a claim; possibility-sense `may` still becomes `can`. Everything
    else in both skills applies, including the serial comma.
- **Write no comment by default** — see
  [`.claude/shared/rules/does-it-bring-joy.md`](.claude/shared/rules/does-it-bring-joy.md), which
  covers Rust, Python, JavaScript and `Justfile`s. Naming and structure carry what a comment would
  have said; a convention goes in a README, and a durable fact about the system goes in the app's
  `docs/`. A comment survives only where you can justify that one.
- **Prefer existing libraries; don't hand-roll — especially in notebook cells.** Reach for a
  well-known library (numpy, scipy, scikit-learn, networkx, shapely/geopandas, matplotlib,
  lonboard's `colormap` helpers, …) instead of writing a bespoke algorithm: graph
  traversal / union-find, clustering, colour mapping, distance/geometry maths, hashing to
  values, etc. A cell should read as thin glue over library calls, not a mini-implementation.
  If nothing fits, say so and get agreement before hand-rolling.
