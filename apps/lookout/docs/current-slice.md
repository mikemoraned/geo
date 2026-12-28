# Current Slice: extend the M5 UI to show notifications + kiosk mode

Milestone: V1 MVP

### Target

It'd be good to bring the M5 UI up to the minimum bar of being able to show notifications visually e.g. pulsing the screen whenever an Alert is received. Some minimal usage of color + direction could suffice e.g.
* a bottom to top pulse goes through the screen whenever a new crossing is alerted, and then maybe the new crossing briefly shows in bold?
* a top to bottom pulse shows when the crossing is passed, and perhaps briefly the crossing shows in gray before it disappears. A failed crossing could perhaps show as red pulse or show in color when it happens.

To be able to see this easily, M5 probably also needs extended to have a kiosk mode that it can be put into by pressing the main button. We should download the same example sessions shown on website, as they should be small enough. 


### Straw Man

The kiosk mode might work something like:
* initial load shows default UI with real data
* pressing the main button once goes to first replay.
  * left alone, it will cycle through all replays and then go back to the real data
* pressing the button again cycles to next replay or back to real data if the replay is the last one


### Decisions

Decisions taken before starting, as each changes what gets built. Confirmed 2026-12-27.

- **`pack_map` writes the device's replays beside `map.pmtiles`, in the same version.** The
  device then replays the journeys the web kiosk replays, chosen once. The build includes the file
  as it includes `crossings.pointset`, through `map.version`. This beats a build script decoding
  the `samples` layer, which would bring a PMTiles and MLT decoder into the device's workspace.
- **The replay file is packed columns, read in place from flash.** A sample is its instant as
  milliseconds from its journey's start, then latitude, longitude, speed, heading, and accuracy as
  `f32`, with NaN for a missing reading. Decoding a journey into the heap instead costs RAM in
  proportion to its length.
- **One definition of the replay layout, in `platform-core`.** `map` depends on it to write the
  file, and the board reads it there. This beats repeating the constants as the point set does,
  because `platform-core` already builds for both the host and the board.
- **A journey plays in two minutes, as on the web kiosk.** The clock picks the latest sample due,
  so the board skips the samples it has no time to scan. A fix costs up to ~260 ms on the board
  today. Real time takes hours a journey.
- **Each journey begins with `Event::Reset`, and so does the return to live data.** During a
  replay the shell still drains the receiver but sends its sentences nowhere.
- **A crossing's line is coloured by its state for as long as it holds.** It is green while
  alerted, grey while passed, and orange otherwise. The view stays a projection of the model. A
  brief highlight instead needs a timer per line and a notice matched to a line by position.
- **The pulse marks the moment of change.** An alert sweeps a green band up the panel, a pass
  sweeps it down, and a miss sweeps a red band down. Each lasts 0.8 s, as the web's animations do.
- **A notice draws its whole sweep at once, a frame every 20 ms.** A loop turn that scans takes
  up to ~260 ms, too slow to move a band smoothly. The receiver sends about 530 bytes a second
  into a 4 KB buffer, so the 0.8 s sweep loses no sentence, and a press waits in its channel. A
  frame redraws the band's rows and the text lines it left.
- **What the board decides sits in `m5_core`, where the host tests it.** That covers the pulse's
  rows at an instant, the button's debounced presses, and which replay plays which sample.
  `m5plus` reads the pin and draws.
- **In a replay the quality line reads `replay i/N`**, where N is the number of replays the map
  holds. A replayed fix has no satellites or HDOP to show.

#### Consequences elsewhere

- `Device::draws_notices()` becomes true, so the board's core scans the carried set for a notice's
  positions. That scan happens only in a round in which a crossing changes state.
- `ViewModel::nearest` carries each line's state beside its text, so the panel can colour it.

#### Rejected / deferred

- **Fetching the replays over Wi-Fi.** The board has no Wi-Fi, credentials, or HTTP client today.
  A replay set too large for flash would bring it back.
- **A bold face for a new crossing.** `FONT_10X20` has no bold variant, so colour does that work.

#### Open questions

- Does the default 1 MB app partition hold the firmware and the replays? The firmware is already
  850,832 bytes. The measurement in the first group decides whether the slice adds a partition
  table.
- Is the main button G37, active-low, as M5's board table gives? The button group verifies it on
  the board first.

### Observations

- **2026-12-28, the first replay on the board, indoors:** each of the four alerts was followed
  0.9 s later by a miss. A miss is an alerted crossing that falls back without being passed. A
  suspected cause is the replay rather than the predictor: the kiosk sends only the latest sample
  due, so after a slow loop turn the train can jump past a crossing with no sample inside the pass
  radius. Replaying the same journey in the web kiosk, which skips fewer samples, would tell the
  two apart.

### Tasks

#### Measure the replays

- [x] Count the samples of each session `just gold-pack-map` chooses, and the bytes they pack to
  - Packed from the silver of 2026-12-28, the map holds six sessions, not three: the cap of
    three applies per country, and Germany and Scotland have three each. They hold 967, 300,
    252, 461, 358, and 294 samples, 2,632 in all. At 24 bytes a sample they pack to 63,168
    bytes before any header.
- [-] If the firmware and replays exceed 1 MB, choose a partition table in `m5plus/sdkconfig.defaults`
  - Moot: the app partition is 4,128,768 bytes, not 1 MB. `espflash` writes its own default
    partition table when given none. `espflash save-image` measures the release app image at
    1,059,728 bytes, so the replays bring it to about 1,123,000, 27% of the partition. The
    850,832 bytes in `device.md` is stale.

#### The replay file

- [x] Define the replay layout and its in-place reader in `platform-core`, beside `pointset`
- [x] Write the replay file from `pack_map` into the map's version dir
- [x] Add a packed fixture to `platform-core/tests` and a test that reads it
  - `four-fixes.replays` holds the first four fixes of the first journey `pack_map` wrote from
    the silver of 2026-12-28, cut column by column from the file under a one-journey header.
- [x] Re-run `just gold-pack-map` to write a map version that holds the replays
- [x] Carry the replays in `m5_core::carried`, its build script reading `map.version`

#### Line colour

- [x] Carry each line's `StateKind` in `ViewModel::nearest`, beside its text
- [x] Colour each line by its state in `m5plus::panel::Panel`

#### The button and kiosk mode

- [x] Verify the main button's pin and level on the board, and record them in `device.md`
- [x] Add debounced presses to `m5_core`, from the pin level read each loop turn
- [x] Add a `Kiosk` to `m5_core`: live, then each replay in turn, then live again
- [x] Give `Kiosk` the sample due at an instant, over a two-minute span per journey
- [x] Send `Event::Reset` at each journey's start and on returning to live data
- [x] Show `replay i/N` on the quality line while a replay plays
- [x] Wire the button and `Kiosk` into the `m5plus` loop, dropping sentences during a replay
  - On the board, a press during a replay often went unseen. Most loop turns send a replayed fix,
    whose scan takes up to ~260 ms, so the loop read the pin too seldom to catch a natural press.
- [x] Read the button on a thread of its own every 10 ms, sending each press to the loop over a
  channel, so a slow loop turn delays a press rather than losing it
- [x] Ask the user to flash the board, and confirm that presses register at a natural pace during
  a replay

#### The pulse

- [x] Add a `Pulse` to `m5_core` that gives the band's rows at an instant, per notice kind
- [x] Set `Device::draws_notices()` to true, and start a pulse on each `Effect::Notify`
- [x] Draw a pulse frame per loop turn in `m5plus`, redrawing the text lines it left
  - Drawn as one sweep per notice instead: a frame per loop turn showed the band only once or
    twice, mid-panel, because a turn that scans takes up to ~260 ms.
- [ ] Measure the slowest sentence on the board with notices on, against the 262 ms logged before
- [ ] Measure the main task's peak stack with notices on, against the 55.7 KB a reset took on
  2026-12-28, and raise `CONFIG_ESP_MAIN_TASK_STACK_SIZE` if it leaves less than the margin
  `device.md` asks for

#### Refactor and generalise

- [ ] Replace the bespoke file formats with a library
  - [ ] Survey Rust crates that read a packed file in place, against what the point set and the
    replay file need: no copy out of flash, a check at build time, and builds for the host, the
    board, and WASM. Record the choice and the candidates it beat in `docs/`
  - [ ] Move the point set onto the chosen library, keeping its fixture's test passing
  - [ ] Move the replay file onto the chosen library, keeping its fixture's test passing
- [ ] Extract a `kiosk` crate that the web and the board share
  - [ ] List what the web kiosk and the board's `Kiosk` both do, such as the order of the
    journeys, the sample due at an instant, and the reset between journeys
  - [ ] Move that into a `kiosk` crate that builds for the host, the board, and WASM, and decide
    whether the replay layout moves with it
  - [ ] Have `m5_core` use `kiosk` in place of its own `Kiosk`
  - [ ] Build `kiosk` as a WASM module, and have the web kiosk use it in place of its own replay
    logic
- [ ] Replace the bespoke button handling with a library
  - [ ] Survey Rust crates that debounce a button and report its presses, against what
    `m5_core::button` needs: input from a pin level read each loop turn, tests on the host, and a
    build for the board. Record the choice and the candidates it beat in `docs/`
  - [ ] Move `m5_core::button` onto the chosen crate, keeping its tests passing
  - [ ] Ask the user to flash the board, and confirm presses still register at a natural pace

#### Wrap-up

- [ ] Update `platform-core/README.md`: the board's shell now draws notices
- [ ] Update `crates/platform/m5/README.md` with the line colours, the pulse, and kiosk mode
- [ ] Document the replay file in `crates/map/README.md`
- [ ] Correct the firmware size in `device.md`, measured as the `espflash save-image` app image
  against the 4,128,768-byte app partition
- [ ] Ask the user to flash the board, and watch a full kiosk cycle and a live session
