# m5

The M5StickC PLUS2 as a shell: `core` is what this board makes of
[`platform-core`](../../platform-core/README.md) — the crossings it carries and the panel it draws
— and `m5plus` is the pins and peripherals. Every board fact either of them rests on is
[device.md](../../../docs/device.md), established by running code on this hardware.

They are separate crates because a crate depending on `esp-idf-*` does not compile for the host at
all, and so cannot be tested. Everything the board decides therefore sits in `core`, where a
laptop runs it; `m5plus` is left with wiring.

## What fits on the panel

`FONT_10X20` is ten pixels wide, so a 135-pixel line holds thirteen characters:

```
              ┌─────────────┐
      y  20   │20:43:29[== ]│  the clock, then the battery in what is left
      y  42   │51.04030     │  where the fix put us
      y  64   │13.73220     │
      y  86   │6sat h4.4    │  satellites and HDOP, so a jittering distance
              │             │  can be told from a jittering fix
      y 108   │20 in 5km    │  how many crossings, and how far out it looked
              │             │
      y 130   │ 2.3km 1:24  │  each crossing: its state, how far, then how long
      y 152   │ 2.3km 1:24  │
      y 174   │ 2.3km 1:24  │
      y 196   │ 2.3km 1:24  │
      y 218   │ 2.4km 1:24  │  the last one, clear of a 240-pixel screen
              └─────────────┘
```

Those are real values: Dresden Hauptbahnhof at 100 km/h, where the five nearest crossings are the
Elbe ones a train north out of the station passes, clustered within twenty metres of each other.

A crossing's line opens with one character for its state: a space while it is only within reach,
`!` once the core alerts on it, and `*` while it is being passed. The character takes no space
after it, so the widest line, `!>999km 59:59`, is thirteen characters.

A crossing the core alerts on, and one being passed, read:

```
│!800m 0:29   │  alerted on: 800 m away, reached in 29 s
│*90m 0:04    │  being passed: 90 m away
```

A crossing's line also takes its state's colour for as long as the state holds: green while
alerted, grey while passed, and the orange of the other text otherwise. The colour stays a
projection of the view model. A brief highlight instead needs a timer per line and a notice matched
to its line by position.

Nothing wraps, so a longer line runs off the side. A crossing's id will not fit beside the two
numbers and is the one to drop: it names a row in a dataset, where the distance and the countdown
are the prediction. A countdown of an hour or more shows as `>1h`: hours would not fit, and
nothing within the 5 km radius is an hour off at any speed worth predicting for. The font is
ASCII, so the battery is bars in brackets rather than a glyph.

Every line is drawn padded to the full width, and every line the crossings can occupy is drawn on
each redraw, blank where there is nothing: the display erases nothing by itself, and the list
shortens as well as changes — five crossings to none when a fix is lost.

Only what changed is redrawn. A view model that has not moved costs no SPI traffic, and holding
the bus to redraw an unchanged screen takes long enough to lose incoming sentences.

The console log carries the raw voltage beside the bars, and the stack and heap figures beside
those — [the first because the bars cannot check a calibration](../../../docs/device.md#battery),
the others because a leak tells itself apart from a level only as a number over a run.

## A notice sweeps a pulse across the panel

Each `Notify` sweeps a band 24 rows tall across the panel in 0.8 s, as long as the web's
animations take. An alert sweeps a green band up, a pass sweeps it down, and a miss sweeps a red
band down. The notices of one round draw one sweep, of the kind that ranks highest: a miss, then
an alert, then a pass.

The sweep is drawn whole, a frame every 20 ms, before the loop turns again. A loop turn that scans
takes up to about 260 ms, so a frame per turn shows the band once or twice, mid-panel. The receiver
sends about 530 bytes a second into a 4 KB buffer, so one sweep loses no sentence. Sweeps that
follow one another do overflow it, losing up to a fifth of a minute's bytes on the board. Each
frame blackens the rows the band has left and redraws the text lines that cross them.

## Kiosk mode replays the map's journeys

The front button steps the board from live data through each journey the map carries, then back
to live data. Left alone, each journey plays in two minutes, as on the web's kiosk, and the last
one hands back to live data. Each journey starts with `Event::Reset`, and so does the return to
live data. During a replay the quality line reads `replay i/N`, since a replayed fix has no
satellites or HDOP to show. The loop still drains the receiver, but its sentences reach the core
only on live data.

At each loop turn the replay sends the latest sample due, so a slow turn skips the samples it had
no time for. A thread of its own reads the button every 10 ms, and a level must hold for 20 ms to
count. A press during a slow turn then waits in a channel rather than going unseen.

## What it carries, and how it is pointed at a version

`include_bytes!` needs a literal path and a sized array, and both change with the version of what
the board carries. The build script writes a declaration for the crossings' point set and another
for the replays. Each takes its path from `crossings.version` or `map.version`, and its length from
the file named there. Repointing the board is then a one-line edit rather than a path and a number
that can disagree.

## Reading the receiver

Both candidate pins are opened and whichever carries NMEA wins, rather than trusting a source that
documents which one it is: choosing wrong is indistinguishable from a dead receiver, and the pins
are electrically independent, so listening on the idle one costs nothing. A probe waits a few
seconds — sentences arrive about once a second — and looks for the `$` that starts one, since any
bytes at all would pass on the noise an idle pin picks up.

Reads are short and blocking, so the loop keeps turning while the receiver is quiet, and a burst
arrives over several of them; the UART's own ring buffer has to hold a whole one. A line not
shaped like a sentence is dropped here, since a poor aerial produces those by the second.
