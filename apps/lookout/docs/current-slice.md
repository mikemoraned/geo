# Current Slice: Simple notifications in the App

### Target

Whilst we still have a precision hovering around 0.6 or 0.7 we probably don't want to be doing very pro-active notifications e.g. like a pop-up or similar. However, we do probably want to have something which more strongly indicates something is coming-up.

So, we should have something that is tied to when a crossing becomes predicted and/or changes prediction

### Straw Man

The picture in my head is something like an 80's style side-scrolling game e.g.
* transition from predicted:
  * -> to actual crossing: an "explosion" where the circle quick grows from current size to fill the frame, and fades to zero opacity before totally disappearing
  * -> to failed crossing: same, but is colored with a red tinge
* transition to -> predicted: an "inverse explosion" effect which is basically the opposite of "transition from predicted -> to actual crossing"

I'm not totally set on whether the View layer in Crux should calculate the transitions or if we switch to use something like D3 which can handle applying animations like this natively, as a hook on top of the insert/update/deleted state diffs. If we choose to use D3, we could perhaps switch the current display to use this.

It may also be worth considering switching display to use SVG rather than Canvas as this will probably make applying animations easier.


### What a notice is

A notice is the core telling the shell that a crossing has just changed state in a way worth
showing. It carries the crossing's position and one of three kinds:

- **Alerted** — the crossing has entered the alerted state, from candidate, out of reach, or passed.
- **Passed** — an alerted crossing has been passed.
- **Missed** — an alerted crossing has been withdrawn to candidate, or has gone out of reach.

Every other transition has no notice. A candidate appearing or vanishing is not one, and neither is
a passed crossing being released.

### Decisions

Decisions taken before starting, as each changes what gets built (confirmed 2026-12-21):

- **The core sends notices as a Crux effect, `Notify`.** `Tracker::track` already returns each
  round's transitions, and `Tracking::observe` drops them. An effect hands them to the shell once,
  so the model holds no "since the last view" state. It beats a `ViewModel` field, which would keep
  the last round's transitions in the model, and a D3 data join over successive views, which would
  repeat the tracker's rules in JavaScript.
- **The core classifies, and the element only plays.** A notice names its kind rather than its
  from-state and to-state, because the element has only I/O.
- **A notice carries the crossing's position.** A missed crossing that goes out of reach leaves
  `ViewModel.predicted`, so the shell has no position for it otherwise. The page draws no
  animation there, but the position stays part of what a notice says.
- **Every animation is centred on us, not on its crossing** (decided 2026-12-21, after watching
  `/kiosk`). A crossing moves across the picture while its animation plays, so an animation
  anchored to it looks detached by the end. A pass or a miss explodes from the centre, and an alert
  closes in from beyond the frame onto the half-way ring.
- **Deno runs the snapshot tests of the picture, through linkedom and pretty-format** (decided
  2026-12-22). Deno maps the page's `/vendor/` imports through an import map, and imports npm
  packages with no `node_modules`. pretty-format prints the markup as quarterly-clock's Vitest
  snapshots are printed, and `deno test -- --update` rewrites a snapshot. It beats Vitest, which
  needs `npm install` before any test run. The survey's lasting findings are in
  [web.md](web.md#the-picture-is-tested-by-its-markup) and the server's README.
- **`just test-no-docker` runs the snapshot tests of the picture** (decided 2026-12-22). Their
  runner then becomes a prerequisite of every test run. It beats a recipe of their own, which a
  run of the tests would skip.
- **Switching the kiosk's speed carries on from the current sample** (decided 2026-12-21). It keeps
  the watcher's place in the journey. It beats beginning the journey again, which is simpler.
- **One notice per crossing per round, the last.** A crossing alerted and passed in the same round
  records two transitions, and the shell plays only the pass.
- **Only a shell that draws notices gets them**, through a `Shell::draws_notices()` beside
  `draws_lines()`. The m5 core then never scans its flash set for the positions.
- **The element draws in SVG, and animates with d3-transition.** d3-geo and d3-scale are already
  vendored, and a transition handles timing, easing, and interruption. It beats a canvas with a
  hand-written `requestAnimationFrame` loop. SVG patterns also give the Water bodies slice its
  cross-hatching.
- **An animation runs in wall-clock time**, not in the replayed time of `/kiosk`, since a person is
  watching it.
- **Animations may overlap.** Each one fades in or out, which softens the overlap. It beats
  shortening the animations to fit the gaps between notices on `/kiosk`.

#### Consequences elsewhere

- `m5plus.rs` matches `Effect` exhaustively, so it gains a `Notify` arm that does nothing.
- The Water bodies slice draws its areas into the SVG rather than onto a canvas.

#### Rejected / deferred

- **A notice for a candidate.** A candidate is a low-confidence prediction, and the precision does
  not yet justify drawing attention to it. A better precision brings it back.
- **A canvas with a `requestAnimationFrame` loop.** SVG failing the first group's checks brings it
  back.
- **Notices on the m5 panel.** The slice is the browser's. A slice of its own would decide what a
  13-character panel does with one.

#### Open questions

- The Target also names a crossing that "changes prediction". A state transition covers alerting,
  passing, and missing. An arrival time that moves a lot without changing state has no notice yet.

### Tasks

#### The SVG picture, first since everything visible rests on it

- [x] Pin d3-selection and d3-transition in the `Justfile`, add their `_vendor-bundle` lines, and
  run `just vendor`
- [x] Port `#draw` in `static/lookout-predictor.js` to SVG with the same picture, and drop the
  `devicePixelRatio` sizing
- [x] Compare the SVG picture with the canvas one on `/kiosk`, and check it keeps pace with the
  replay
- [x] Give animations a layer of their own in the SVG, which a paint leaves alone
- [x] Play a throwaway d3-transition on every paint, and check on `/kiosk` that repaints neither cut
  it short nor stack it up, then delete it
- [-] If SVG fails either check, return to the canvas and a `requestAnimationFrame` loop, and
  revise the decisions before going on. Moot: SVG passed both checks.

#### Refactors / extensions

- [x] Keep the `Vec<Transition>` that `Tracker::track` returns in `Tracking::observe`
  (`platform-core/src/app.rs`)
- [x] Add `Shell::draws_notices()`, true for `Browser` and false for the m5 shell

#### The `Notify` effect (`platform-core`)

- [x] Stub `Effect::Notify` holding `Notice { position, kind }` and a `NoticeKind` of `Alerted`,
  `Passed`, `Missed`, emitted empty
- [x] Test each case in [What a notice is](#what-a-notice-is), the transitions with no notice, the
  one-per-crossing rule, and a shell that does not draw notices
- [x] Classify the round's transitions, and look up the positions in one pass over the set
- [x] Test through `Core` that a round with notices emits `Render` and `Notify`, and one without
  emits no `Notify`
- [x] Add a do-nothing `Effect::Notify` arm in `m5plus.rs`. Not yet built, since a firmware
  build runs outside the sandbox.

#### The JSON contract (`platform/web/bridge`)

- [x] Assert the exact JSON of a `Notify` request in the bridge's ordered test

#### The animations (`static/lookout-predictor.js`)

- [x] Play each notice of a `Notify` request after the paint, at its position. Played at the
  centre instead, as the decisions say.
- [x] Draw `Passed` as a circle that grows from the dot to fill the frame while fading to nothing,
  then is removed. It grows from the centre dot.
- [x] Draw `Missed` as `Passed` with a red tinge
- [x] Draw `Alerted` as `Passed` reversed. It is a filled annulus instead, whose inner edge stays on
  the half-way ring while its outer edge closes in from beyond the frame.
- [x] Interrupt every running animation when the page dispatches `Reset`
- [x] Turn the dashes of an alerted crossing's ring, one dash and gap every 0.5 s, to show it is
  live
- [x] Check in with the user on how jarring overlapping animations look on `/kiosk`

#### A kiosk that is easier to watch (`static/kiosk/kiosk.js`)

- [x] Let `replay` begin any journey on demand, not only when the last one's span ends
- [x] Add previous and next buttons to `kiosk.html`, which begin the journey before or after the
  current one, wrapping round at either end
- [x] Add a switch between sped up and real time, sped up by default. In real time a journey
  takes as long as it took to record
- [x] In real time, send each sample once the time since the journey began reaches the sample's
  offset from the first one
- [x] In real time, send a `Tick` each second of replay, dated by the replayed clock, so countdowns
  shorten between fixes
- [x] Carry on from the current sample when the speed switches
- [x] Make `#intro` describe the speed chosen
- [x] Describe the buttons and the two speeds under "The pages differ only in what they feed it" in
  `docs/web.md`, replacing "Each journey is watched in a fixed span" and "sends no time at all"
- [x] Try both buttons and both speeds on `/kiosk` with the user

#### Snapshot tests of the picture

- [x] Survey what renders the element's SVG outside a browser: a DOM library under Node, such as
  linkedom, happy-dom, or jsdom, or a headless browser such as Playwright. Note what each adds to a
  page with no build step, and whether it runs in the sandbox. The survey was folded into the docs
  and deleted, as Wrap-up asks.
- [x] Decide with the user whether to adopt snapshots, where they live, and how one is updated.
  They live in `crates/server/tests-js/`, with their snapshots in its `__snapshots__/`, where the
  server serves nothing and cargo looks for nothing
- [x] If adopted, move the drawing out of `LookoutPredictor` into a module that turns a view into
  SVG with no wasm loaded
- [x] If adopted, snapshot the picture for fixed views: no fix yet, and a fix with rail, trace, and
  a crossing in each state
- [x] If adopted, add a recipe that runs the snapshots, and include it in `just test-no-docker`

- [x] Add the packages in `tests-js/deno.json` to `just outdated` through `deno outdated`, and to
  `just audit` through `deno audit`, and name them in `.claude/rules/lookout-upgrades.md`

#### Wrap-up

- [x] Describe the three animations in "What the picture means" in `docs/web.md`, and replace its
  canvas sentences with SVG. The canvas sentence went with the SVG port.
- [x] Replace "The transitions between states stay in the core" in the `platform-core` README with
  how a shell receives notices
- [x] Replace "the canvas draws a position" in the `platform/web` README
- [x] Fold what still holds of `2026-12-21-svg-snapshots.md` into
  `docs/web.md` and the server's README, then delete it. Its link is now plain text, since
  doclinks fails a link to a deleted file.
- [ ] Run `just test-no-docker` and clippy, and check `/kiosk` and `/live` under `just serve`
