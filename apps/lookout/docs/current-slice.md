# Current Slice: share Claude instructions through `claude-dev`, and `prose-gate` as its own repo

Milestone: V1 MVP

### Target

Three new repos, each brought over from [geo](https://github.com/mikemoraned/geo) with its history:

- [claude-dev](https://github.com/mikemoraned/claude-dev): the rules and skills that hold in any
  project.
- [prose-gate](https://github.com/mikemoraned/prose-gate): the prose Stop hook, installed with
  `cargo install`.
- [doclinks](https://github.com/mikemoraned/doclinks): the check that links between docs resolve,
  installed with `cargo install`.

geo, prose-gate, [bobby](https://github.com/mikemoraned/bobby) and
[fosdem](https://github.com/mikemoraned/fosdem) each commit a copy of claude-dev at
`.claude/shared/`, kept in step with `git subtree`. Every clone and worktree works as checked out.
Claude improves a shared file by editing the project's copy and pushing it to claude-dev; other
projects get it on their next pull. Project-specific guidance stays in the project's own
`.claude/`.

At the end:

- No project keeps its own copy of what moved.
- geo, prose-gate, bobby and fosdem all run `prose-gate`.
- geo, prose-gate, bobby, fosdem and doclinks all run `doclinks` over their own docs. The four with
  a copy of claude-dev also run it over `.claude/shared/`.
- bobby's slice docs use milestones, and fosdem's plans move from `todos/` into slice docs.
- prose-gate's code follows every shared rule, and bobby and fosdem each hold that work in their
  own slice docs.
- Claude Code keeps no memory or configuration of its own outside the repos, beyond what a
  machine needs to run it.

Claude Code comes first; other agents are secondary.

### Straw Man

1. Create new `claude-dev` and `prose-gate` repos in my personal https://github.com/mikemoraned/
   account
2. Extract (copy, including history) tools/prose-gate from https://github.com/mikemoraned/geo into
   https://github.com/mikemoraned/prose-gate as a top-level project of its own, and set it up to
   be installed globally via `cargo install`
3. Update https://github.com/mikemoraned/geo to use it that way
4. Extract (copy, including history) .claude etc as discussed here into
   https://github.com/mikemoraned/claude-dev and then switch around .claude/shared in geo to be
   based on https://github.com/mikemoraned/claude-dev via `git subtree`
5. Update `bobby` to use these also via subtree. This will also involve doing a pass across bobby
   where all rules are applied to the existing codebase.
6. Also bring this in to https://github.com/mikemoraned/fosdem which will require more substantive
   changes to migrate to this setup.

### Decisions

Decisions taken before starting, as each changes what gets built. Confirmed on 23 December 2026.

- **Projects take claude-dev through `git subtree`, as committed files**, so every clone and
  worktree has them with no setup.
- **`prose-gate` is installed once per machine with `cargo install`.**
- **bobby moves to milestones**, so geo's slice skills and rule are shared unchanged.
- **The shared Rust rule is geo's**, so an infallible `unwrap()` carries
  `#[expect(clippy::unwrap_used, reason = "...")]` in bobby and fosdem too.
- **fosdem keeps its TODO history**: each year's `todos/TODO_<year>*.md` files become a
  completed-slices doc for that year.
- **Shared notes go in a `memory/` dir in claude-dev**, beside `rules/` and `skills/`. Each
  project's `CLAUDE.md` indexes them as geo indexes its own notes today. Turning each note into a
  rule would also load it without an index, but it would mix guidance on working practice with
  rules for code.
- **`working-with-claude.md` splits by section.** Committing, Decomposing a slice, Memos and
  caches, Optimisations, Spikes, Reference docs, Tests, Shell, and Rejected designs move to
  claude-dev. Flashing the M5 device, Building the firmware, Migrating the store, Notebooks,
  External services, and Builds and disk stay in geo, as `working-on-geo.md`.
- **claude-dev vendors the `technical-writing` skill**, with its MIT licence, as geo already
  vendors the softaworks skill. Projects then need no plugin. The cost is that claude-dev tracks
  [rnorth/technical-writing](https://github.com/rnorth/technical-writing) by hand. Its skill name
  changes from `technical-writing:technical-writing` to `technical-writing` everywhere the gate
  names it.
- **`prose-gate` installs from its Git URL**, with
  `cargo install --git https://github.com/mikemoraned/prose-gate`. Publishing to crates.io would
  add a version bump and a publish to every change.
- **geo's shared files move under `.claude/shared/` before the extraction**, so the one
  `git filter-repo` pass reads their final layout. The pass follows each file back through its
  earlier paths.
- **Every project takes claude-dev with `git subtree --squash`**, confirmed on 24 December 2026.
  Each add or pull lands as one squashed commit and a merge. Full history would put each shared
  file's history into geo twice, its own and the copy `git filter-repo` rewrote, and would bring
  geo's history into every other project. `git subtree push` works either way.
- **fosdem's unfinished items become slices**, confirmed on 24 December 2026. Each year's
  completed-slices doc takes only its finished items. The unticked items, the deferred upgrades and
  the ideas go to `docs/next-slices.md`, and the 2027 pre-conference work becomes
  `docs/current-slice.md`.

#### Consequences elsewhere

- geo's sandbox cannot read bobby or fosdem. A `just claude-dev-migrate` session started from geo
  got read/write access to each checkout the slice changed, so the whole slice ran from geo. Each
  checkout left the recipe once no open task needed it. The recipe went once the memory outside
  the repos had moved into them, which last needed bobby's checkout and `~/.claude/projects/`.
  claude-dev is reached through its GitHub URL alone.
- geo's Stop hook in `.claude/settings.json`, `just prerequisites`, and `CLAUDE.md` name the
  binary's path under `tools/prose-gate`, and change once it leaves.

### How a project uses claude-dev

- Claude Code finds the shared files through committed links inside the repo:
  `.claude/rules/shared` points to `.claude/shared/rules/`, and each skill gets a link in
  `.claude/skills/`.
- claude-dev carries two skills for syncing itself, so every project gets them with it:
  - `/claude-dev-pull` brings in claude-dev's changes, and links any new shared skill into
    `.claude/skills/`.
  - `/claude-dev-push` sends the project's changes to claude-dev, then pulls straight away. A trial
    on 23 December 2026 showed that skipping that pull causes a false conflict later.
- Both run only when invoked. A project's first `git subtree add` is done by hand, since the skills
  arrive with it.
- Changes to shared files get commits of their own, since a push copies each commit message into
  claude-dev.
- claude-dev holds only a README, `memory/`, `rules/`, `skills/` and `doclinks.toml`, since every
  project copies all of it.
- A project's `CLAUDE.md` links each shared note at `.claude/shared/memory/`. Claude finds a note
  only through its index entry, so notes need no committed link.

### Open questions

- Whether `CLAUDE.md`'s general sections move to a shared note. Prose, Test-Driven Development,
  Committing, and Conventions / Style hold in any project, but each would then reach Claude through
  an index link rather than `CLAUDE.md` itself.
- Which milestones bobby's eight slices fall under. The user chooses them in bobby's session.

### Starting points

- **prose-gate's history:** in geo, `git subtree split --prefix=tools/prose-gate -b main`, then push
  that branch to the new repo.
- **claude-dev's history:** run `git filter-repo` on a copy of geo to keep the shared files and move
  them to `rules/` and `skills/`.
- **From geo:** `rust.md` (minus its lookout-specific parts), `slices.md`, `does-it-bring-joy.md`,
  the three slice skills, the softaworks writing skill, and the general notes on tests, docs,
  Python and working practice. The lookout rules, `choose-predictor`, `testing-limits.md` and
  `settings.json` stay.
- **bobby:** its Rust and slice files are older versions of geo's. `next-slices.md` has 8 slices and
  no milestones.
- **fosdem:** no `.claude/`, `CLAUDE.md` or slice docs yet. Plans live in six `todos/` files,
  covering 2024 to 2027.

### Observations

- On 23 December 2026, headless Claude Code in a scratch repo read every file through the links. A
  rule with no `paths:` loaded at the start. A rule with `paths: "**/*.txt"` loaded once a `.txt`
  file was read, and not before. A skill linked into `.claude/skills/` ran when invoked.
- On 23 December 2026, `just claude-dev-migrate` failed to start. safehouse refuses a path that
  does not exist, and `git -C` fails on a missing worktree. The recipe starts once claude-dev is
  cloned and both worktrees exist.
- On 23 December 2026, prose-gate's block message named `CLAUDE.md` as the file requiring the
  skills, which is false in a project that keeps its rules elsewhere. It now says "The project
  requires each of them".
- On 23 December 2026, `cargo install --git` warned that `Cargo.lock` held `serde`, `serde_core`
  and `serde_derive` 1.0.229, all yanked. `just audit` also flagged three `serde_json` advisories,
  among them RUSTSEC-2026-0659. `just audit-update` moved serde to 1.0.230 and serde_json to
  1.0.157, and the second audit passed.
- On 24 December 2026, `git filter-repo --paths-from-file` kept all of geo when the file held
  `.claude/shared/==>`, a rename to the root with an empty target. Passing a `--path` and a
  `--path-rename` flag for each path filtered as intended.
- On 24 December 2026, the first `git subtree split` after the add made a merge whose first parent
  was geo's own commit removing `.claude/shared/`. A push would have sent all of geo's history to
  claude-dev. `git subtree split` passes through unchanged a commit with no subtree whose parents
  had one, and geo held `.claude/shared/` before the add. Amending the add's merge fixed it. The
  merge now carries `git-subtree-dir`, `git-subtree-mainline` and `git-subtree-split` trailers,
  the join that `split --rejoin` writes, and the walk stops there. The split then equalled
  claude-dev's `main`, and a trial change split to one commit on top of it. A project that never
  held the directory needs no trailers.
- On 24 December 2026, a `git subtree split` in a fresh clone of geo failed: the clone lacked the
  claude-dev commit the squash names. `git subtree push` fetches that commit from the repository it
  is given.
- On 24 December 2026, Claude Code dropped the softaworks skill while `.claude/shared/` was
  removed. It stayed unlisted for the rest of the session, though the subtree restored its files.
  Restarting the session listed it again. `/claude-dev-pull` never removes the directory, so only a
  first add from an existing copy causes this.
- On 24 December 2026, `/claude-dev-push` looked for the last `Squashed '.claude/shared/' changes`
  commit, a message only a pull writes. A first add writes `Squashed '.claude/shared/' content`, so
  the push after an add found no starting point. The skill now matches both.
- On 24 December 2026, the next `/claude-dev-push` showed that matching on the squash message
  could not work. `git log -- .claude/shared` omits a pull's squash, because history
  simplification drops a merge that leaves `.claude/shared/` unchanged. Counting from the squash
  would also list commits that claude-dev already holds. The skill now lists the commits that a
  split holds and claude-dev's `main` lacks.

### Tasks

#### A session that can write to every repo

- [x] Add a `claude-dev-migrate` recipe to geo's `Justfile`, like `claude`, passing `--add-dirs`
  for the four checkouts and for the `.git` dir each worktree's commits write to

#### Check the layout Claude Code reads

- [x] In a scratch repo, check that Claude Code loads a `paths:` rule through a
  `.claude/rules/shared` link to `.claude/shared/rules/`
- [x] In the same repo, check that a skill linked into `.claude/skills/` appears and runs

#### prose-gate as its own repo

- [x] Create `mikemoraned/prose-gate` on GitHub, after the user confirms
- [x] In geo, run `git subtree split --prefix=tools/prose-gate -b prose-gate-split` and push the
  branch as prose-gate's `main`
- [x] In prose-gate, rewrite the README's "Running it" for a standalone repo and a
  `cargo install --git` install
- [x] Check that `cargo install --git https://github.com/mikemoraned/prose-gate` puts `prose-gate`
  on `PATH`, outside the sandbox
- [x] Port lookout's `outdated`, `audit` and `audit-update` recipes, and its `global-min-publish-age`,
  to prose-gate, and run them
- [x] In geo, point the Stop hook in `.claude/settings.json` at `prose-gate` on `PATH`
- [x] In geo, change `just prerequisites` to run the `cargo install --git` line
- [x] In geo, delete `tools/prose-gate`, and point `CLAUDE.md`'s Prose section at the new repo

#### Refactors / extensions: geo's shared files under `.claude/shared/`

- [x] Move `rust.md`'s `Age` rule and its lookout examples into `.claude/rules/lookout-rust.md`,
  with `paths: apps/lookout/**/*.rs`
- [x] Split `.claude/memory/working-with-claude.md` by section, keeping geo's sections in
  `.claude/memory/working-on-geo.md`
- [x] Replace the lookout examples in `test-expectations.md`, `docs-style.md` and
  `python-conventions.md` with neutral ones
- [x] Copy `SKILL.md` and `LICENSE` from rnorth/technical-writing into
  `.claude/shared/skills/technical-writing/`, and link it into `.claude/skills/`
- [x] Drop `enabledPlugins` from `.claude/settings.json`, and change the hook's
  `--require technical-writing:technical-writing` to `--require technical-writing`, only after the
  copy and its link land
- [x] `git mv` `rust.md`, `slices.md` and `does-it-bring-joy.md` into `.claude/shared/rules/`
- [x] `git mv` the three slice skills and the softaworks skill into `.claude/shared/skills/`
- [x] `git mv` `docs-style.md`, `test-expectations.md`, `python-conventions.md`,
  `open-source-dependencies.md` and the shared `working-with-claude.md` into
  `.claude/shared/memory/`
- [x] Commit the `.claude/rules/shared` link, and a link in `.claude/skills/` for each shared skill
- [x] Fix the relative links inside moved files: `slices.md` to `decompose-slice`,
  `decompose-slice` to `docs-style.md`, and `rust.md` to `does-it-bring-joy.md`. Those moved
  together and still resolve. The broken links were into the moved files: `working-on-geo.md` and
  `testing-limits.md` to `working-with-claude.md`, and `lookout-rust.md` to `rust.md`
- [x] Point `CLAUDE.md`'s note index and its `does-it-bring-joy.md` link at the new paths, and
  rename `technical-writing:technical-writing` there. The rename landed with the plugin's removal,
  along with `does-it-bring-joy.md`'s, so the instructions never named a missing skill
- [x] Write the `claude-dev-pull` and `claude-dev-push` skills in `.claude/shared/skills/`
- [x] Write `.claude/shared/README.md`: what claude-dev holds, the links a project commits, and the
  first `git subtree add` by hand

#### claude-dev as its own repo

- [x] Create `mikemoraned/claude-dev` on GitHub, after the user confirms
- [x] On a copy of geo, run `git filter-repo` keeping `.claude/shared/` and each moved file's
  earlier paths, renamed to the repo root, and push it as claude-dev's `main`
- [x] Check that `git log --follow rules/rust.md` in claude-dev reaches geo's first commit of it
- [x] In geo, replace `.claude/shared/` with a `git subtree add` from claude-dev, in one commit,
  with `--squash`
- [x] Push a one-line change with `/claude-dev-push`, and bring it into another geo worktree with
  `/claude-dev-pull`. No other geo worktree holds the subtree before this branch merges, so the
  pull straight back from `/claude-dev-push` stood in for it

#### prose-gate on claude-dev

Run from a `just claude-dev-migrate` session, in `~/Code/mine/prose-gate`.

- [x] Run `git subtree add --prefix=.claude/shared` from claude-dev by hand, and commit the links
- [x] Write prose-gate's `CLAUDE.md`, indexing the shared notes
- [x] Wire the `prose-gate` Stop hook into a new `.claude/settings.json`
- [x] Add `cargo install --path .` to prose-gate's `just prerequisites`, so its hook runs the
  checkout's own build. Both installs would write the one `~/.cargo/bin/prose-gate`, so every
  project would run this checkout's build. The hook runs `target/release/prose-gate` instead, and
  `just prerequisites` builds it
- [x] Survey prose-gate's code against each shared rule, and list the changes as subtasks here
- [x] Make the surveyed changes, only after the survey lands
  - [x] Move `src/main.rs` to `src/bin/prose-gate.rs`, as `rust.md`'s binary layout requires
  - [x] Add a `rust-toolchain.toml` pinning Rust 1.100.0, with rustfmt and clippy. It pins 1.100.1,
    the latest stable, as `rust.md` asks
  - [x] Add lookout's `[lints.clippy]` to `Cargo.toml`, and a `clippy.toml` allowing `unwrap` and
    `expect` in tests
  - [x] Run `cargo nextest run` in `just test`, and install cargo-nextest in `just prerequisites`
  - [x] Derive `Clone`, `PartialEq`, `Eq` and `Default` on `StopPayload`
  - [x] Hold `StopPayload`'s `cwd` and `transcript_path` as `PathBuf`, and a required skill as a
    `Skill` newtype
  - [x] Drop the doc comment on `invocation` in `tests/transcript.rs`, carrying it in the name
  - [x] Change the `TECHNICAL` fixture in `tests/transcript.rs` to `technical-writing`, the vendored
    skill's name. Low-priority: do it while already in the file
- [x] Run prose-gate's `just test` and `cargo clippy`

#### doclinks as its own repo

Run from a `just claude-dev-migrate` session. doclinks then runs from a `just test-doc-links`
recipe in each project, rather than as a test inside lookout's workspace.

- [x] Move `apps/lookout/crates/doclinks` to a crate of its own at `tools/doclinks`, as a binary
  that checks every `.md` under a doc root it is given. It takes several roots, and refuses a root
  that holds no markdown file
  - [x] Add a `test-doc-links` recipe to lookout's `Justfile`, running the binary against
    `apps/lookout`, and run it from `just test` and `just test-no-docker`
  - [x] Repoint lookout's README and the crate's own README at the new path and recipe
- [x] Create `mikemoraned/doclinks` on GitHub, after the user confirms
  - [x] Clone it to `~/Code/mine/doclinks`, and add that path to `claude-dev-migrate`'s
    `--add-dirs`
  - [x] On a copy of geo, run `git filter-repo` keeping `tools/doclinks` and
    `apps/lookout/crates/doclinks`, renamed to the repo root, and push it as doclinks' `main`.
    `git subtree split` would drop the history from before the move
  - [x] In doclinks, rewrite the README's "Running it" for a `cargo install --git` install, and port
    prose-gate's `test`, `outdated`, `audit` and `audit-update` recipes
  - [x] Check that `cargo install --git https://github.com/mikemoraned/doclinks` puts `doclinks` on
    `PATH`, outside the sandbox
  - [x] Add the `cargo install --git` line to geo's `just prerequisites`, and change
    `test-doc-links` to run `doclinks` on `PATH`
  - [x] In geo, delete `tools/doclinks`
- [x] Make doclinks report each checked file as a test of its own, which passes or fails alone.
  [libtest-mimic](https://github.com/LukasKalbertodt/libtest-mimic) is one candidate. It is the
  harness. The roots stay positional, and arguments after `--` go to it, such as a filter
- [x] Run doclinks in each other project, as geo does: the `cargo install --git` line in
  `just prerequisites`, and a `test-doc-links` recipe that `just test` runs
  - [x] bobby
  - [x] fosdem. It had no `test` recipe, so a new one runs `test-doc-links` and then the Rust
    tests. Its blog posts link to site routes such as `/bookmarks`, so doclinks now leaves a path
    starting with `/` alone, as it does a URL
  - [x] prose-gate
  - [x] doclinks itself, against its own docs. It runs the checkout's own build, so it needs no
    install
- [x] Check claude-dev's links in every project that copies it: the `test-doc-links` of geo,
  prose-gate, bobby and fosdem also checks `.claude/shared/`. claude-dev itself gets no `Justfile`,
  since every project copies all of it. doclinks skips dotted directories, so the recipe passes
  `.claude/shared/` as a doc root of its own. Two links in the vendored softaworks skill's
  `signs-of-ai-writing.md` fail the check: they quote ChatGPT's `attributableIndex` artefact as
  link targets. doclinks now reads a `doclinks.toml` at each root, naming links to ignore with a
  reason each, and claude-dev's own `doclinks.toml` ignores those two
  - [x] geo
  - [x] prose-gate, after a `/claude-dev-pull` brings in `doclinks.toml`
  - [x] fosdem, after a `/claude-dev-pull` brings in `doclinks.toml`
  - [x] bobby, after its `git subtree add`

#### fosdem on claude-dev

Run from a `just claude-dev-migrate` session, in `~/Code/mine/fosdem_worktrees/fosdem-2027-pre/`.

- [x] Run `git subtree add --prefix=.claude/shared` from claude-dev by hand, and commit the links
- [x] Write fosdem's `CLAUDE.md`, indexing the shared notes
- [x] Wire the `prose-gate` Stop hook into a new `.claude/settings.json`. fosdem had no
  `prerequisites` recipe, so one now installs `prose-gate`, as geo's does
- [x] Turn each year's `todos/TODO_<year>*.md` files into `docs/completed-slices-<year>.md`. The
  2027 doc takes only the minimal update, since the pre-conference list becomes the current slice.
  Each year is a milestone, and every project now keeps a completed-slices doc per milestone,
  which `/complete-slice` appends to. lookout's history became `completed-slices-v1-mvp.md`
- [x] Start `docs/current-slice.md` and `docs/next-slices.md`. The 2024 clustering items moved
  to neither, since the connections view they served was removed in 2026
- [x] Find each mention of `todos/` and repoint it at the slice docs, then delete `todos/`, only
  after its content sits in the slice docs. The site's front page links to `todos/` on GitHub,
  from `webapp/templates/index.html`
- [-] Survey fosdem's code against each shared rule, and list the changes as subtasks here. Moved
  to fosdem's current slice, for a session in fosdem to carry out
- [-] Make the surveyed changes, only after the survey lands. Moved to fosdem's current slice
- [-] Run fosdem's tests and `cargo clippy`. Moved to fosdem's current slice
- [x] Add the survey, its changes, and the test and clippy run to fosdem's current slice, as a task
  group of their own
- [x] Check that fosdem's `.claude/` holds no file that claude-dev also holds

#### bobby on claude-dev

Run from a `just claude-dev-migrate` session, in `~/Code/mine/bobby_worktrees/claude-dev-migrate/`.

- [x] Run `git subtree add --prefix=.claude/shared` from claude-dev by hand, and commit the links
- [x] Delete bobby's `.claude/rules/rust.md` and `slices.md`, and its `choose-slice` and
  `complete-slice` skills
- [x] Compare bobby's `.claude/rules/python.md` with the shared `python-conventions.md`, and keep
  only bobby's own rules in it. Its one rule, to manage Python with `uv`, is in the shared note, so
  the file went
- [x] Wire the `prose-gate` Stop hook into bobby's `.claude/settings.json`
- [x] Index the shared notes in bobby's `CLAUDE.md`, and drop what they now cover
- [x] Group the nine slices in `docs/next-slices.md` under milestones the user chooses. Five went
  under V2, a better feed, and four wait in Unassigned. The slice finished after 1.0 went into
  `completed-slices-v2.md`
- [-] Survey bobby's code against each shared rule, and list the changes as subtasks here. Moved
  to a slice of its own in bobby, for a session in bobby to decompose and carry out
- [-] Make the surveyed changes, only after the survey lands. Moved to bobby's new slice
- [-] Run bobby's `just test` and `cargo clippy`. Moved to bobby's new slice
- [x] Add a slice to bobby's `docs/next-slices.md` whose Target covers the survey, its changes, and
  the test and clippy run
- [x] Check that bobby's `.claude/` holds no file that claude-dev also holds

#### Nothing of Claude's outside the repos

Every memory, rule and skill that Claude Code uses lives in a source repo, where it is reviewed in a
diff and shared with every clone.

- [x] List what Claude Code keeps under `~/.claude/` for geo, prose-gate, doclinks, claude-dev,
  bobby and fosdem: each worktree's memory under `~/.claude/projects/`, and the user-level
  `settings.json` and `skills/`. bobby's external memory holds two notes, `ghcr-pat-rotation.md`
  and `no-slice-phase-refs-in-code-comments.md`. The memory for `~/Code/mine` itself holds a third,
  on verifying a change with an integration test. geo's holds only a pointer into the repo
- [x] Move each external note that still holds into its project's `.claude/memory/`, or into
  claude-dev's `memory/` if it holds in any project, and index it in that project's `CLAUDE.md`.
  Then delete the external copy. The GHCR token rotation went into bobby's `docs/remote-setup.md`,
  since it describes bobby's system. The note on integration tests went into claude-dev's
  `working-with-claude.md`, and the note on slice references in comments went nowhere, since the
  shared Rust rule states it
- [x] Delete bobby's committed `.claude/projects/`, a copy of external memory, once what holds of
  it sits in `.claude/memory/`. Its notes on `just` and `uv` were covered already, and its burn
  pins went into the comment above them in `face-detection`'s `Cargo.toml`
- [x] Move the rule that every memory lives in the repo into claude-dev, so every project carries
  it. Only geo's `CLAUDE.md` states it today
- [x] Drop the `technical-writing` marketplace from the user-level `~/.claude/settings.json`, since
  claude-dev vendors the skill. Decide whether its two enabled plugins, `rust-analyzer-lsp` and
  `marimo-pair`, move into the settings of the projects that use them. Both stay user-level
- [x] Add a step to `/claude-dev-pull`: when a pull changes a note in `memory/`, compare the note
  with its index line in the project's `CLAUDE.md`, and propose an updated line. A pull leaves
  `CLAUDE.md` alone, so an index line otherwise goes on describing a note's old content, and
  Claude finds a note only through that line
- [x] Remove the `claude-dev-migrate` recipe, once this phase needs neither bobby's checkout nor
  `~/.claude/projects/`

#### Wrap-up

- [x] Check that neither geo's nor prose-gate's `.claude/` holds a file that claude-dev also holds
  - [x] geo
  - [x] prose-gate
- [x] In each of geo and prose-gate, change a doc, stop without the writing skills, and check that
  `prose-gate` blocks the stop
  - [x] geo. Checked as prose-gate was, and the hook also ran on every stop of the session
  - [x] prose-gate. Checked by running the hook's command with a Stop payload, against a changed
    README and a transcript that invokes neither skill

