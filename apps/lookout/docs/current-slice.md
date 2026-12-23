# Current Slice: share Claude instructions through `claude-dev`, and `prose-gate` as its own repo
  
  ### Target
  
  Two new repos, each brought over from [geo](https://github.com/mikemoraned/geo) with its history:
  
  - [claude-dev](https://github.com/mikemoraned/claude-dev): the rules and skills that hold in any
    project.
  - [prose-gate](https://github.com/mikemoraned/prose-gate): the prose Stop hook, installed with
    `cargo install`.
  
  geo, [bobby](https://github.com/mikemoraned/bobby) and
  [fosdem](https://github.com/mikemoraned/fosdem) each commit a copy of claude-dev at
  `.claude/shared/`, kept in step with `git subtree`. Every clone and worktree works as checked out.
  Claude improves a shared file by editing the project's copy and pushing it to claude-dev; other
  projects get it on their next pull. Project-specific guidance stays in the project's own
  `.claude/`.
  
  At the end:
  
  - No project keeps its own copy of what moved.
  - geo, bobby and fosdem all run `prose-gate`.
  - bobby's slice docs use milestones, and fosdem's plans move from `todos/` into slice docs.
  - bobby's and fosdem's code follows every shared rule.
  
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
  
  Confirmed on 23 December 2026.
  
  - **Projects take claude-dev through `git subtree`, as committed files**, so every clone and
    worktree has them with no setup.
  - **`prose-gate` is installed once per machine with `cargo install`.**
  - **bobby moves to milestones**, so geo's slice skills and rule are shared unchanged.
  - **The shared Rust rule is geo's**, so an infallible `unwrap()` carries
    `#[expect(clippy::unwrap_used, reason = "...")]` in bobby and fosdem too.
  - **fosdem keeps its TODO history**: each year's `todos/TODO_<year>*.md` files become a
    completed-slices doc for that year.
  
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
  - claude-dev holds only a README, `rules/` and `skills/`, since every project copies all of it.
  
  ### Open questions
  
  - Which files move. Starting points has a proposal.
  - How projects get the `technical-writing` plugin, which geo's settings don't declare today.
  - Whether a rule with `paths:` loads through an in-repo link.
  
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

