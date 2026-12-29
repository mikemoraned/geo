# platform-core

What is where, and what is about to be crossed, as a Crux core. [The Crux
book](https://redbadger.github.io/crux/) explains the core-and-shell division, and [managed
effects](https://redbadger.github.io/crux/part-2/effects.html) how an effect is requested rather
than performed.

A shell reads a receiver, a browser's geolocation, a battery pin or a clock. Deciding what any of
that means happens here, where a laptop can test it: the same test on the board costs a cold start
under open sky, or an hour and a half of discharge. The prediction itself is
[`predictor`](../predictor/README.md)'s, and this crate holds the state a shell drives it with —
the parser, the predictor, the pass detector, the tracker of each crossing's state, and the
battery.

## One core, a view each

A shell brings two answers to "which shell is this": where its crossings come from, and what it
shows. The device carries its set in flash and draws a 13-character panel; the browser fetches a
set and draws an SVG picture. Everything between — the parsing, the scan, the clock — is the same code
either way, with no second copy of the state to drift from this one.

The model's fields are private, so a projection reads it through methods and cannot reach past
what the core says it knows. The clock and the fix come from the predictor rather than being held
beside it, so no view can report a position the scan never ran from.

Everything is measured in `f32`: one core means one float, and [the board is the one with no
choice](../../docs/device.md#the-gnss-receiver).

## Nothing is drawn unless something moved

An event that moved nothing is answered with no effect at all. That matters because the receiver
bursts [a second's worth of NMEA sentences at a time](../../docs/device.md#the-gnss-receiver):
otherwise one position would scan the whole set and redraw the screen once per sentence.

A sentence that completes no fix changes nothing: one emitted before the receiver has a fix, one
whose checksum fails, one repeating what is known. Nor does a voltage landing in the charge step
already showing, a set arriving for a predictor that already has one, or an event the predictor
refuses as out of order.

## Each crossing has a state

The core predicts with LightCone over CrowFlies, at the predictor's defaults, and detects passes
online, within the default pass radius of the latest fix. Every event the predictor accepts also
reaches the pass detector and a tracker. The tracker turns the predictions and the passes into
each crossing's state: out of reach, a candidate, alerted on, or passed.
[The predictor's README](../predictor/README.md#each-crossing-has-a-state) sets out each state and
how a crossing moves between them.

A view reads a crossing's state and the pass radius through the model. It shows only where each
crossing is now, so a change of state reaches a shell as a notice instead.

## A change of state worth showing is a notice

After a round in which a crossing changes state in a way worth showing, the core sends a `Notify`
effect beside `Render`. `Notify` holds one notice per crossing that changed: its position and one of
three kinds.

- **`Alerted`**: the crossing entered the alerted state, from any other.
- **`Passed`**: an alerted crossing was passed.
- **`Missed`**: an alerted crossing went back to a candidate, or out of reach.

No other transition makes a notice, so a candidate appearing or vanishing sends none. If a crossing
changes state twice in one round, its notice names the last change. A round with no notice sends no
`Notify`.

A notice carries the position because a missed crossing can leave the view, and the shell then has
no other record of where it was. Only a shell whose `draws_notices()` is true gets notices. Its
core scans the crossings for each notice's position, and only in a round in which a crossing
changes state. On the board, that set lies in flash.

## A core with no crossings has no predictor

A predictor is built from its crossings and keeps them for as long as it lives. A core with
nothing to scan therefore holds no predictor, rather than one scanning an empty set. Everything
measured against the set — the clock, the fix, the predictions — arrives with it. Anything a shell
sends before then has nowhere to be measured, and is refused.

`Reset` is the one event that can ask for crossings. It puts the model back to what it was built
as, which also decides whether there are crossings to ask for: a shell carrying its own is
asked for nothing, and one that fetches them fetches again. A shell sends it on coming up, and
again whenever what follows has nothing to do with what came before — the kiosk, where the next
journey happened before the last one, so every fix in it would otherwise be refused as stale.

The request carries nothing, since which set to send is the shell's business and a shell reading
flash has nothing to look up. Its answer comes back as an ordinary event rather than as that
request's response, so fetching a set need not hold the request open.

## What the events mean

A tick is the time as the shell reads it, so a countdown shortens between fixes. One behind what
the receiver has already reported is refused. The device has neither NTP nor an RTC, so its clock
is the receiver's: it can send ticks or not, and the panel reads the same either way.

A sentence arrives as text. A position arrives parsed, and carries its own instant, since a fix is
dated by whatever produced it rather than by the shell. A position off the globe is refused
exactly as a corrupt sentence is: the last fix and its predictions stay where they were.

A battery event is the terminal voltage in millivolts. What it means is decided here, not in the
shell, and a shell with no battery to read never sends one.

## Lines around the fix

A shell says whether it draws lines. Only a shell that does is asked for the rail and the water
around the fix, or keeps a trace. The device's panel is text, so its core asks for nothing and
keeps no trace.

Once a fix moves, the core asks for the rail and the water within a box reaching three radii from
the fix, in two requests: `GetLines` for the rail, and `GetWater` for the water. It asks again
once the area two radii around the fix leaves that box. A radius then still separates
what the predictor reaches from the box's edge while the shell answers. The core places the box's
edges with [`geo`'s haversine
`Destination`](https://docs.rs/geo/0.32.0/geo/algorithm/line_measures/trait.Destination.html). An
area that is no single box, across the antimeridian or over a pole, is not asked for, in the same
way that a fix off the globe is refused.

A request carries an id, and the shell answers with that id and the rail or the water. The core
tracks the rail and the water apart, each with ids of its own. It keeps the answer to the latest
request of each kind and drops any other answer. A shell answers at its own pace,
and a moving fix can outrun it. The core draws a random
[UUIDv4](https://www.rfc-editor.org/rfc/rfc9562#section-5.4) when it starts and on each `Reset`.
A request's id is the [UUIDv5](https://www.rfc-editor.org/rfc/rfc9562#section-5.5) of its count,
with that UUIDv4 as the namespace. An answer to a request made before a `Reset` therefore matches
nothing after it.

Lines and water arrive from a tile source as [WKB](https://www.ogc.org/standards/sfa/), in
[base64](https://www.rfc-editor.org/rfc/rfc4648#section-4) inside the JSON, each in an event of
its own. The core refuses an event holding bytes that [`wkb`](https://docs.rs/wkb/0.9.2/wkb/)
cannot read. It keeps lines as they came, and hands them to the view unread.

A tile source winds a polygon as the [MVT
specification](https://github.com/mapbox/vector-tile-spec/blob/master/2.1/README.md#4344-polygon-geometry-type)
requires: its exterior runs clockwise on the ground and each hole anticlockwise. The core refuses
water wound the other way, judged by [`geo`'s
`Winding`](https://docs.rs/geo/0.32.0/geo/algorithm/winding_order/trait.Winding.html). A ring
that encloses no area has no winding, and the core accepts it.

The core holds water as decoded areas and lines rather than bytes, and normalises it as it
arrives. It rewinds each area with [`geo`'s
`Orient`](https://docs.rs/geo/0.32.0/geo/algorithm/orient/trait.Orient.html) to the right-hand
rule of [RFC 7946](https://datatracker.ietf.org/doc/html/rfc7946#section-3.1.6): exterior
anticlockwise, holes clockwise. [GeoParquet's
`orientation`](https://geoparquet.org/releases/v1.1.0/) names the same rule, so water in the core
winds as the data it came from does, rather than as a display format does. It then merges the
areas with [`geo`'s
`unary_union`](https://docs.rs/geo/0.32.0/geo/algorithm/bool_ops/fn.unary_union.html). A tile
repeats its neighbour's pieces in its buffer, so the areas answering one request overlap, and a
fill drawn over them would draw twice where they do. The view writes the areas and lines as WKB
again.

The trace is the fixes of the last two minutes, oldest first. A fix the predictor refuses never
joins it. A span of time, rather than a count of fixes, covers the same stretch of track at any
fix rate.

## How full the battery is

The curve comes from `battery-estimator` rather than being fitted here, and
[device.md](../../docs/device.md#battery) has the cell's behaviour, what that crate does with an
implausible voltage, and why a voltage is judged here at all.

What this crate decides is the reporting. Charge is three bars and no finer, since the curve is
flat through the middle of a discharge and more steps would report noise as information. A step
holds its place until the reading moves clear of its boundary, or one sitting on the line would
flicker between two steps every time it is taken — and the panel redraws on every change. A
voltage outside what could plausibly be a battery here is dropped before it reaches the curve, so
the panel says nothing rather than something confident.

## Reading the point set in place

The device holds the whole set in flash and scans it against every fix, so nothing here copies or
allocates: the columns are the file's own bytes, cast where they lie. `include_bytes!` yields a
buffer aligned to 1, so packed bytes go behind a type forcing the four-byte alignment the columns
are cast at, and an unaligned buffer is refused rather than faulting on Xtensa. A coordinate off
the globe is found once, here, rather than measured against every fix for the rest of the run.

A set built into a binary faces the same three questions at compile time — the magic, the version,
and whether the length matches the count claimed — so one this reader cannot make sense of stops
the build rather than reaching a device.

This is the second implementation of that format. [`crossings`](../crossings/README.md) packs the
file and defines the layout, but it reads GeoParquet through arrow and could never build for this
target, so the constants are repeated rather than shared. What makes that safe is
`tests/four-crossings.pointset` — a real file from the packer — and the test that reads it.
