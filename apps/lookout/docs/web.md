# The browser

The same core the board runs, compiled to WebAssembly by `wasm-pack`; the board's counterpart is
[device.md](device.md). Hand-written pages, no framework and no build step, so a page reaches the
core over JSON rather than through a generated binding.

A Web Component owns the core and draws it, repainting when the core asks. A page adds it by
writing a tag and sends it positions and time; where those come from is all that separates one
page from another.

## The element holds the core, the page holds the source

Prediction, clock discipline and formatting are all the core's, and the element has only I/O: it
loads the wasm, answers what the core asks for, and paints what it says. An event that moved
nothing comes back with no request, so the element does not repaint — which is what stops a replay
at speed redrawing per sample.

The core asks for the rail within a box around the fix, and the element answers from the map. It
reads the rail from the map's most detailed tiles covering the box, through range requests, and
hands each line back as WKB. The core never learns that the rail came from tiles. Only one
request is read at a time: a new one cancels any still loading, whose answer the core would drop.

The wasm load sits at module scope, so several elements on a page share one, and the first paint
waits on its promise: a browser cannot await `connectedCallback`.

A page sends positions and time through one method, which is what lets one element serve a live
receiver and a replay. The picture is SVG, so it stays sharp at any pixel ratio, a phone's
included.

## What the picture means

We are in the middle, and what is about to be crossed is around us.

```
                . - - - - .
             .   /    ###    .          *   a crossing the core predicts,
           .   /  . - - .      .            drawn where it really lies
          .  /  .  <*>    .     .       <*> a crossing the core alerts on,
          . /   .   (●)   .     .           ringed with a dashed circle
          ./    .  [*]:   .     .       [*] a crossing being passed, ringed
           .      . - - .      .            with a solid circle
             .  ~~      *    .          ●   us
                . - - - - .             ( ) the pass radius: a crossing
                                            inside it is being passed
                                        the outer ring is the furthest the
                                        core looks; nothing is drawn past it
                                        /   rail near us, in grey dashes, cut
                                            at the outer ring
                                        ### water the crossings name, hatched
                                            in blue, under the rail
                                        ~~  water mapped as a line, in blue
                                        :   where we have been lately
```

Water comes from the same map as the rail: the bodies of water the crossings name. An area is
cross-hatched in blue with no outline, so pieces that overlap draw as one hatch. A water feature
mapped as a line is a blue stroke. Both lie under the rail, which is grey, so the green stays with
the crossings and us.

An azimuthal equidistant projection centred on the fix places each crossing, so it is drawn in the
direction it really lies; only how far out is remapped.

How far out comes from a symmetric-log scale over the core's own distance, with the furthest the
core looks landing on the rim: a dot there is a crossing at that maximum, and nothing is drawn
beyond it. Symmetric-log rather than log, because a crossing can be directly underneath us and log
has nowhere to put nought.

The scale's constant is how far out it stays close to linear. Below it a crossing moves across the
picture about as fast as it moves over the ground; above it distances compress. So the smaller the
constant, the more of the picture goes to what is close. At a constant of 500 m and a maximum of 5
km, a crossing sits this far out from the centre:

| distance | 250 m | 500 m | 1 km | 2 km | 5 km |
| --- | --- | --- | --- | --- | --- |
| of the way to the rim | 17% | 29% | 46% | 67% | 100% |

The middle ring is drawn half way out, which under those settings is a crossing about 1.2 km away.
The innermost ring is the core's pass radius, inside which it counts a crossing as being passed.
At 250 m, it sits 17% of the way out.

The rail near us, and where we have been lately, lie under the crossings. The rail is dashed, and
where we have been is one line through the fixes of the last two minutes. Each point of either line
is placed as a crossing is, in its true direction and at its distance on the same scale. A
straight track therefore bends where the scale compresses. A line running past the outer ring is
cut there.
The map holds only the rail a water crossing lies on, so track far from water is not drawn.

Each crossing's state, as the core tracks it, decides what is drawn around its dot. A crossing
the core alerts on has a dashed ring, and a crossing being passed has a solid ring. A crossing
that is neither has its dot alone. The dashes of an alerted crossing's ring turn, one dash and gap
every half second, to show the alert is live.

Three changes of state also play an animation, each lasting 0.8 seconds of wall-clock time:

- **Alerted.** A green band closes in from beyond the frame onto the half-way ring, fading in.
- **Passed.** A green disc grows from the centre dot to fill the frame, fading out.
- **Missed.** The disc of a pass, in red. A crossing is missed when its alert is withdrawn, or when
  it goes out of reach while alerted.

Every animation is centred on us rather than on its crossing. A crossing moves across the picture
while its animation plays, so an animation anchored to it would end away from it. Animations can
overlap, and the fades soften the overlap. Beginning a new journey on `/kiosk` stops every
animation still playing.

The centre dot has one size, so the space around it goes to the crossings nearest us. The speed
is written beneath the picture. The core measures in metres a second, which is what a distance
divided by a time comes out in, and a page shows km/h, which is how a train's speed is read.

The screen shows what the core believes rather than what the browser could say for itself: the
clock is the latest instant anything reported, and the speed is the one the arrivals were worked
out at.

## The picture is tested by its markup

The drawing lives in a module of its own, which draws a view into an SVG element with no wasm
loaded. Snapshot tests draw it for fixed views and compare the resulting markup. One view has no
fix yet. The other has the rail, the trace, and a crossing in each state.

A snapshot catches a changed shape, class, or position. It does not catch a mistake in the
element's CSS, such as a wrong colour or a dash pattern that does not render. Only a rendered image
shows those.

Each coordinate is rounded to two decimal places. The ECMAScript specification leaves the precision
of `Math.sin` and `Math.cos` to the engine
([ECMAScript `Math.sin`](https://tc39.es/ecma262/#sec-math.sin)), so unrounded digits can differ
between engine versions. Rounding keeps a snapshot stable across them, and moves no point by more
than a hundredth of a pixel.

## The pages differ only in what they feed it

`/live` reads this browser's geolocation and ticks every second, since fixes arrive seconds apart
and a countdown should shorten in between. A fix is sent under its own timestamp rather than the
time it arrived: it says where we were when it was taken, so an arrival counted from it is counted
from the right instant.

`/kiosk` replays recorded journeys at one of two speeds, chosen by a switch on the page. A
replayed fix carries the instant it was recorded at, which is the clock everything in the view is
measured against.

The default is sped up, which watches each journey in a fixed span whatever it took to record. A
recording runs for hours, and nobody stands in front of a screen for that. Fixes then arrive often
enough that the page sends no time of its own.

Real time takes as long as the journey took to record. Fixes arrive seconds apart, so the page also
sends a tick each second, dated by the replayed clock: the first fix's instant plus the time since
the journey began. A tick is therefore never earlier than the fix last sent. Switching speed
carries on from that fix rather than beginning the journey again.

The clock decides which sample to send, rather than a timer counting them off. Each frame asks how
far through the journey it is at the speed chosen, and sends the latest sample due by then. A
browser that cannot keep up therefore skips samples instead of falling behind. A fix not sent costs
nothing, since the one that is sent carries its own instant and the speed between them is still
measured over the interval that really separated them.

Each journey begins by telling the core to start again knowing nothing, which is what lets a
journey from the morning follow one from that evening. The page runs them in turn for as long as
it is left open. A previous and a next button begin the journey before or after the current one,
wrapping round at either end.

The journeys come from the map, a [PMTiles](https://docs.protomaps.com/pmtiles/) file the page
reads a tile at a time through range requests. Each journey is a line in a route layer, listed from
the file's lowest zoom level, and the line carries the journey's session, its crossings count, its
bounding box, and the zoom level its samples sit at. The samples are points in a layer of their
own at that one zoom level, so reading a journey fetches only the tiles covering its bounding box
there. A sample's values travel as the point's attributes, since a tile rounds a point's position
to its grid. The tile buffer repeats a sample near a tile's edge in the next tile, so the page
keeps one sample per position in the journey.

The file's tiles are [MapLibre Tile](https://maplibre.org/maplibre-tile-spec/) v1, a vector tile
format that stores each geometry and attribute as its own column. The page decodes the tiles it
reads with [`@maplibre/mlt`](https://github.com/maplibre/maplibre-tile-spec), and MapLibre draws the
map from the same file, its source declaring `"encoding": "mlt"`. MapLibre GL JS reads that encoding
from 5.12.0.

On a screen at least 768 CSS px wide, the page also draws the map: the rail and water the
crossings name, the journey's route, and a dot at the sample last sent, with the element over the
map's top right. Each journey fits the map to its bounding box. The map can be zoomed and panned,
and the next journey fits it again. A narrower screen shows the element alone, and the page then
loads no map library.

`/record` captures and sends; [the telemetry wire](telemetry.md) describes what it sends.

Every page shows the version of the build serving it, rendered by the server, as the workspace's
version and the git hash, such as `9.8.7-alpha.6 (abcd1234)`. The version names the release, and
the hash matches what is running to the source it came from. Its footer links the
[post introducing Lookout](https://geo.houseofmoran.io/posts/2026-11-21/) as About.

Every page loads [Plausible](https://plausible.io)'s script, and reports its visits to one
Plausible site named for `lookout.houseofmoran.io`. The pages share their head and footer through
templates, which [the server](../crates/server/README.md#a-page-is-a-template) describes.

## Signing in before recording

`/record` and its websocket open only for a signed-in browser. Without a session, a request for
`/record` goes to `/signin/`, and the websocket refuses the upgrade. Who can sign in, and how a
passkey gains access, is in [access.md](access.md).

`/signin/` registers a passkey or signs in with one. A registration that waits for the admin shows
the short code to pass on. A sign-in asks the browser for the passkey it holds for the site, and
continues to `/record` once the server accepts it. The page passes the server's options through
`PublicKeyCredential.parseCreationOptionsFromJSON` or `parseRequestOptionsFromJSON`, and posts the
credential's `toJSON()` back unchanged. A browser without those functions cannot sign in, and the
page says so. Desktop Safari, desktop Chrome, and iOS Safari have them.

## When a recording signs out

A session ends when it signs out, when its passkey is revoked, or after 30 days without use. The
server checks an open socket's session every minute. Once the session has ended, it closes the
socket with code 1008, policy violation. The page reads a 1008 close as signed out. A browser hides
why it refused an upgrade, so on any other close the page asks `/auth/status` instead.

Once signed out, the page stops reconnecting, shows the status as signed out, and links to
`/signin/`. It tries once more each time the page becomes visible again. Capture continues, and
each sample waits in the outbox, which the page counts as unsent samples. The outbox keeps the
latest 5,000 samples, so a long recording while signed out loses its oldest.

Signing in leaves the page, so it ends the recording. On return, the page finds the waiting samples
in the outbox and sends them. Recording again takes another press of the start button. The sign-in
link opens in the same tab, since two tabs would share one outbox.

## What iOS Safari makes the recording page do

The recording page runs on a phone, and most of its shape is that phone's:

- **No UA client hints.** `navigator.userAgentData` is Chromium-only, so `platform` and
  `userAgent` are all a page has to classify a device by. Modern iPadOS reports `MacIntel` with a
  touch screen, which is how an iPad is told from a laptop. iOS spells its version `OS 18_5` and
  macOS `Mac OS X 10_15_7`, so the page turns underscores into dots.
- **A screen wake lock, taken again when the page returns.** Without one iOS auto-locks, which
  suspends the page and stops capture. The lock is released whenever the page hides, so the page
  takes it again on becoming visible. It cannot survive the power button, and Low Power Mode
  refuses it outright — which the page says on screen, so a failure is visible on the train.
- **Motion needs a gesture.** Safari grants `DeviceMotionEvent` permission only from an explicit
  user action, so recording starts from a button.
- **`event.acceleration` is always present**, gravity removed, so no
  `accelerationIncludingGravity` fallback is needed. Its magnitude is orientation-invariant, so
  where the phone is sitting does not matter.
- **`POSITION_UNAVAILABLE` is usually transient.** `watchPosition` keeps trying after an error, and
  Core Location reports one while it has no fix yet, so an error neither ends the watch nor
  replaces a fix already held.
- **`pagehide` is the last event.** `beforeunload` and `unload` do not fire on iOS, so the page
  persists the outbox there.
