# web

The browser as a shell: `core` is what a browser makes of
[`platform-core`](../../platform-core/README.md), and `bridge` is that core as two functions over
JSON. What a page does with them is [the browser](../../../docs/web.md).

What only a browser has is here — a set arriving over the network rather than sitting in flash,
and positions rather than pixels for whatever draws them.

## The set is read once, as the view is projected

A prediction names a crossing by its compact id, and the set it was predicted against is the only
place that id means anything. So the view reads the set once as it projects, rather than once per
prediction, and drops a crossing the set no longer holds: the picture draws a position, and there
is none for it.

## Lines are WKB, named by category

The browser draws lines, so its core asks for the rail around a fix and keeps a trace. The view
hands each line over as WKB in base64, with its category: `rail` for the lines the page answered
with, and `trace` for the recent fixes. A page decodes the WKB and picks a style per category,
and never learns how the core chose them.

The rail comes first and the trace last, so a page drawing them in order lays the trace over the
rail. The trace is one line, oldest fix first, and needs two fixes before there is a line to draw.

## A paint draws what it can

A part of the view that fails to write leaves the rest intact. The view hands over every part it
wrote, and names the failure in a field of its own: `trace_unwritten` for a trace that fails to
write as WKB. A page paints what it received and logs the failure with `console.error`, so one
failed part never blanks the picture.

## The tests are the JSON contract

Nothing checks the shapes across the bridge, so the tests do. They assert the exact JSON of an
event, a request and a view, so a change to any of the three fails here rather than in a browser.

Each exported function wraps one answering a plain `Result<String, String>`, since a `JsError` can
only be built on wasm. The whole process shares one core, so a page's sequence is one ordered test
rather than several sharing state.
