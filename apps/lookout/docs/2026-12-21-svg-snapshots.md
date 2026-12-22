# Snapshot tests of the predictor's picture

*Investigation of 2026-12-21, written after the predictor's picture moved from a canvas to SVG. It
records what could render the picture outside a browser, and what a snapshot of it would hold. What
holds after a choice belongs in `docs/web.md` and the server's README. The rest goes stale.*

This doc covers how the browser's picture of the predictor could be tested by snapshot, and which
tools could run such a test. It is for whoever decides whether to adopt those tests, or builds them.

The findings hold for Deno 2.9.9, linkedom 0.18.12, `@std/testing` 1.0.21, pretty-format 30.2.0,
Node 20.16.0, and the vendored d3-selection 3.0.1.

## Prior use in quarterly-clock

[quarterly-clock](https://github.com/mikemoraned/quarterly-clock) draws a clock face in SVG with
d3-scale and d3-shape, and tests it by snapshot
([`intervals.test.tsx`](https://github.com/mikemoraned/quarterly-clock/blob/next2025/next2025/quarterly-clock/src/intervals.test.tsx)).
Each test renders a component for a fixed input, then calls Vitest's `toMatchSnapshot` on the
container. Vitest runs under jsdom, and the snapshots sit in `src/__snapshots__/`, one file per test
file.

Three of its choices carry over:

- **One element per line, one attribute per line.** Vitest prints the DOM through pretty-format's
  `DOMElement` plugin ([pretty-format](https://github.com/jestjs/jest/tree/main/packages/pretty-format)).
  A changed coordinate shows as a one-line diff.
- **Numbers of fixed precision.** d3-shape writes each path's coordinates to three decimal places,
  so the snapshots hold no engine-dependent digits.
- **A fixed time zone.** The test script sets `TZ=UTC`, so a date renders the same on every machine.

## What a snapshot would cover

The picture is an SVG element, which the page builds through d3-selection data joins. Each repaint
reads the core's view and sets the elements' attributes. The SVG markup after a repaint is therefore
a text description of the picture: its rings, lines, dots, and their classes and positions.

A snapshot of that markup catches a change to a shape, a class, or a position. It does not catch a
mistake in the element's CSS, such as a wrong colour or a dash pattern that does not render. Only a
rendered image catches those.

## What renders the markup outside a browser

A test that builds the markup needs a DOM, and the page's modules need their imports resolved.

- **The DOM.** d3-selection needs a `document` to create elements in, and nothing more. It uses no
  layout, so a DOM with no rendering engine is enough.
- **The imports.** The page's modules import their libraries by absolute URL, such as
  `/vendor/d3-selection-3.0.1.js`. A test runner has to map those URLs to files in the
  server's `static` directory.
- **The element.** `LookoutPredictor` is a custom element that loads the core's wasm on import.
  The drawing has to live in a module of its own, which takes a view and draws into a given SVG
  element, before a test can run it without the wasm.

## The candidates

| Runner and DOM | A snapshot holds | What the repo gains |
|---|---|---|
| Deno with linkedom | SVG markup | Deno as a prerequisite, and a `deno.json` import map. No `package.json` and no `node_modules`. |
| Node with linkedom, happy-dom, or jsdom | SVG markup | A `package.json`, `node_modules`, and a resolve hook that maps `/vendor/` to files. |
| Vitest with jsdom, as quarterly-clock uses | SVG markup | A `package.json`, `node_modules`, and Vite's config, with an alias that maps `/vendor/` to files. |
| Playwright with a headless browser | A rendered image | A `package.json`, and a browser build that Playwright downloads. |

**Deno with linkedom.** Deno reads an import map from `deno.json`, so two lines map `/vendor/` to the
vendored files ([Deno modules](https://docs.deno.com/runtime/fundamentals/modules/)). It imports an
npm package by specifier, such as `npm:linkedom@0.18.12`, with no install step. Its standard library
asserts snapshots ([`@std/testing/snapshot`](https://jsr.io/@std/testing@1.0.21/doc/snapshot)). A
snapshot is written to `__snapshots__/<test>.snap` beside the test, and `deno test -- --update`
rewrites it. That workflow matches `cargo insta`, which the Rust tests already use.

A spike under Deno 2.9.9 drew two circles through the vendored d3-selection into a linkedom
document, wrote a snapshot, and passed against it on a second run. The snapshot held:

```
<svg viewBox="0 0 320 320"><circle r="10" cy="160" cx="160" /><circle r="20" cy="160" cx="160" /></svg>
```

linkedom serialises attributes in the reverse of the order d3 set them. The order is the same on
every run, so a snapshot stays stable.

pretty-format also runs under Deno, imported as `npm:pretty-format`. Passed to `assertSnapshot` as
its `serializer`, its `DOMElement` plugin formats a linkedom node as Vitest does. It sorts each
element's attributes by name, so linkedom's order no longer shows. The spike's snapshot became:

```
<svg
  viewBox="0 0 320 320"
>
  <circle
    cx="160"
    cy="160"
    r="10"
  />
  <circle
    cx="160"
    cy="160"
    r="20"
  />
</svg>
```

**Node with a DOM library.** [linkedom](https://github.com/WebReflection/linkedom),
[happy-dom](https://github.com/capricorn86/happy-dom), and [jsdom](https://github.com/jsdom/jsdom)
each give Node a `document`, and the markup they produce is equivalent. Node resolves `/vendor/…` as
a path from the filesystem root, so a test needs a
[module resolve hook](https://nodejs.org/api/module.html#customization-hooks) to reach the vendored
files. Node 20 has no snapshot assertion in its test runner. The runner gained one in a later
release ([Node snapshot testing](https://nodejs.org/api/test.html#snapshot-testing)).

**Vitest with jsdom.** Vitest is the runner quarterly-clock uses, and `toMatchSnapshot` formats the
DOM with no further setup ([Vitest snapshots](https://vitest.dev/guide/snapshot.html)). Vite
resolves `/vendor/…` through an alias in its config. It brings Vite and its dependency tree into a
repo whose pages have no build step, for the sake of the test runner alone.

**Playwright.** [Playwright](https://playwright.dev/docs/test-snapshots) loads the real page in a
headless browser and compares screenshots. It is the only candidate that catches a CSS mistake. A
screenshot depends on the operating system's fonts and anti-aliasing, so a snapshot taken on one
machine can fail on another. It also needs the server running with the wasm, the crossings, and the
map, which makes it an end-to-end test rather than a unit test.

## Stability of the numbers

The picture places each point through `Math.sin`, `Math.cos`, and d3-geo's projection. The
ECMAScript specification leaves those functions' precision to the implementation
([ECMAScript `Math.sin`](https://tc39.es/ecma262/#sec-math.sin)). A coordinate's last digits can
therefore differ between engine versions, and a snapshot written on one would fail on another.
Rounding each coordinate, to two or three decimal places, keeps the snapshots stable, as
quarterly-clock's three places do. It also shortens the markup, and moves no point by more than a
hundredth of a pixel.

## Options

1. **Deno with linkedom.** Move the drawing into its own module, and snapshot its markup for fixed
   views, printed by pretty-format as quarterly-clock's are. It adds one prerequisite and two small
   files, and leaves the pages without a build step.
2. **Vitest with jsdom.** The same tests, written as quarterly-clock's are. It adds a
   `package.json`, `node_modules`, and Vite for the same snapshots as option 1.
3. **Node with a DOM library.** The same tests again, with a resolve hook in place of Vite. It needs
   a newer Node than 20 for the snapshot assertion.
4. **Playwright.** Screenshots of the running page. It catches what markup cannot, at the cost of a
   browser download, a running server, and snapshots that vary by machine.
5. **No snapshots.** The picture stays checked by eye on `/kiosk`.

Options 1, 2, and 3 give the same snapshots. Option 1 does so at the least cost to the repo. Option
4 is the only one that tests the CSS, and suits a later end-to-end check rather than a unit test.

## Open questions

- Which fixed views to snapshot. A view with no fix and one with a crossing in each state cover the
  drawing's branches.
- Where the tests and their snapshots live. A directory outside `static` keeps the server from
  serving them.
