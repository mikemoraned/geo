# Current Slice: Show Water bodies in the App

### Target

To give context on crossing points and ground them in reality, it's time to start actually showing water! As author of the App I've always understood what the crossing points mean, but as a real App it needs to be more obvious.

Ideally we'd show all water bodies in the local area. However, the minimum requirement is to show the water bodies that correspond to the crossing points i.e. those which intersect.

### Straw Man

#### Derivation

This should be do-able by adding extra layers to the existing protomap. There should be a layer which is derived from crossing ids; the id contains an embedded pointer to the GERS id from which the crossing was derived. This makes it possible to join back to the OvertureMaps extract to get the water body geometry.

Some normalisation is perhaps required e.g. apply a union of all water bodies found so that we don't end up with wasted info in the map. This is where it *may* make sense to derive a normalised dataset in silver which is this normalisation applied to all water bodies in OvertureMaps for each country. It'd have to retain the one-to-many relationship to GERs id so that it could be joined to.

If such a normalisation was present then it'd make it easier to have a map of all water bodies, regardless of whether they mapped to a crossing. However the priority, if there is any difficulty, is to bias towards ensuring crossing-related bodies are retained and displayed.

#### Live fetching and display

All display should go through the Crux Actions and View as we do now with train lines i.e. we ask for water bodies in current area and then display them view the View.

The visual display should be simple e.g. a filled cross-hatched area. We shoudl probably color it blue for obvious reasons, and also now take the opportunity to the color train lines differently as well. This is needed now that we are putting more visual complexity in the display.

Priority of processing and display should still be given to deriving / showing position, and making predictions.


### Decisions

Decisions taken before starting, as each changes what gets built (confirmed 2026-12-22):

- **The picture draws the water the crossings name, from the map's existing `water` layer.** The
  map already packs each Overture water feature a crossing names, whole, at zoom levels 7–12. That
  meets the Target's minimum with no new derivation. It beats a silver dataset of every country's
  water, unioned and keyed back to GERS ids, which is a large derivation before anything is drawn.
- **No union of the water features.** An opaque fill with no outline hides where features or tile
  pieces overlap, so a union adds nothing the picture shows.
  - Overturned 2026-12-22. The hatch is no opaque fill, and `/kiosk` showed it doubled where
    pieces overlap. The water is now unioned twice, as "Handling display anomalies" sets out.
- **Water reaches the core through a second request, `GetWater`, answered by `Event::Water`.** Rail
  and water then fetch and cancel independently. It beats one request answered with tagged rail and
  water, which shares one id and one cancellation rule but couples the two fetches.
- **Water is asked for by the same rule as the rail, but tracked apart.** A second `Nearby` asks for
  water whenever the fix nears the edge of the last box asked for, and keeps its own request id and
  latest answer.
- **The core asks for water only from a shell whose `draws_lines()` is true.** The board's shell
  draws neither. It beats a `draws_water()` of its own, which no shell yet sets differently.
- **The view hands water over in a field of its own, `water`, as WKB.** The picture draws areas
  differently from lines: filled, closed, and under the rail. It beats a `water` category in
  `lines`, which would leave the page sorting areas from lines.
- **Water is read at zoom level 12**, as the rail is.
- **A water area is a blue cross-hatched SVG pattern, with no outline.** `tippecanoe` cuts a polygon
  at each tile's edge and repeats it in the neighbouring tile's buffer, so an outline would draw
  the seams. A water feature packed as a line is a blue stroke. A pattern in user space lines up
  across overlapping pieces. It beats a translucent fill, which darkens where pieces overlap.
- **The rail becomes neutral grey dashes**, as the kiosk's MapLibre map draws it, so the green
  stays with the crossings and us.

#### Consequences elsewhere

- `m5plus.rs` matches `Effect` exhaustively, so it gains a `Water` arm that does nothing.
- The map's README stops saying the predictor element reads the `rail` layer alone.

#### Rejected / deferred

- **All water near us**, through a normalised silver dataset. A crossing-named body that leaves
  out the water around it, seen on `/kiosk`, brings it back.
- **One request for rail and water together**, tagged by category. A cost in requests, seen in
  the measurement below, brings it back.

#### Open questions

- How much water a request box holds, in features and bytes, decides whether the map needs the
  water simplified, or capped in size, before the element can answer at pace. The first task
  measures it.
- A long polygon edge is placed by its two ends alone, so it stays straight where the scale bends
  it. Whether that shows on a large lake waits on seeing one on `/kiosk`.

### Tasks

#### What the water layer holds

- [x] Count the `water` layer's features by geometry type at zoom level 12 in `static/map.pmtiles`
- [x] Measure the features and WKB bytes a request box holds along each kiosk journey, and record
  the largest under Observations
- [x] Decide with the user whether the water needs simplifying or capping in `crates/map`, from
  those numbers. A simplification lands in `base.rs` before the element reads the layer
  - Neither (2026-12-22). The water stays as packed. A stall on `/kiosk` when a box arrives
    brings simplification back.

#### Refactors / extensions

- [x] Rename `layerLines` in `static/tiles.js` to name geometries rather than lines, and decode
  `POLYGON` and `MULTIPOLYGON` as GeoJSON polygons, checking the ring order `@maplibre/mlt` gives
  - `@maplibre/mlt` returns a `MULTIPOLYGON` as one flat list of rings, as MVT does, so
    `tiles.js` regroups them. An outer ring starts a polygon, and each hole joins the polygon
    before it. In tile space, outer rings wind one way and holes the other. `d3-polygon`'s
    `polygonArea`, now vendored, tells them apart by its sign: negative for an outer ring. Across
    the water at zoom level 12, every geometry starts with an outer ring and every ring is closed.
    In lon/lat the outer rings run clockwise, the winding d3-geo expects, and no polygon decodes
    inside out.
- [x] Hold the rail's `Nearby` under a name of its own in `Model` (`platform-core/src/app.rs`), so
  a second one fits beside it

#### Water in the core (`platform-core`)

- [x] Stub `Effect::Water(GetWater)` and `Event::Water { id, water }`, with a water `Nearby` that
  asks for nothing
  - The stub holds no water `Nearby`, since a field nothing reads fails `dead_code`. Instead,
    `water_to_ask_for` returns `None`, `Model::water()` returns nothing, and `Event::Water` changes
    nothing. The field arrives when the core asks for water.
- [x] Test that a moved fix asks for water by the rail's box rule, that the latest answer is kept
  and any other dropped, and that a shell that draws no lines is never asked
- [x] Ask for water from the second `Nearby`, and expose what it holds through `Model::water()`
- [x] Add a do-nothing `Effect::Water` arm in `m5plus.rs`, and ask the user to run
  `just m5plus-build`, since a firmware build runs outside the sandbox

#### Water in the view and the bridge (`platform/web`)

- [x] Add a `water: Vec<Wkb>` field to `ViewModel` in `web/core/src/view.rs`
- [x] Assert the exact JSON of a `Water` request and a `Water` event in the bridge's ordered test
  - A request's id is a random UUID, so the test pins the `Water` request by its keys, its
    corners, and an id apart from the rail's. The event is dispatched as an exact string.

#### Water in the picture (`static/`)

- [x] Answer `Water` requests in `lookout-predictor.js` from the `water` layer at zoom level 12,
  with an `AbortController` of their own
- [x] Draw water areas in `picture.js` in a group under the rail, clipped at the outer ring, filled
  with a blue cross-hatch pattern and `fill-rule: evenodd`, with no stroke
- [x] Draw a water feature packed as a line as a blue stroke
- [x] Turn `.rail` to grey dashes in `lookout-predictor.js`
  - `#999` rather than the kiosk map's `#555`, which barely shows on the screen's dark green. The
    width and dashes match the kiosk's.
- [x] Snapshot a view with a water area and a water line in `tests-js/picture_test.js`, and update
  the snapshot
- [x] Watch `/kiosk` with the user over water near crossings, judging the hatch, the grey, and
  long polygon edges

#### Handling display anomalies

Two kinds of overlap double the hatch, as Observations records. Overture holds water features that
overlap, and each tile repeats its neighbour's pieces in its buffer. The map unions the first kind
away before tiling, and the core unions the second away after fetching.

Within the core, a polygon winds as [RFC 7946](https://datatracker.ietf.org/doc/html/rfc7946#section-3.1.6)
and [GeoParquet](https://geoparquet.org/releases/v1.1.0/) set out: exteriors anticlockwise, holes
clockwise. The core sits nearer the data than the display. Tiles wind the other way, as the
[MVT](https://github.com/mapbox/vector-tile-spec/blob/master/2.1/README.md#4344-polygon-geometry-type)
and [MLT](https://maplibre.org/maplibre-tile-spec/specification/v1/) specifications require. Water
reaches the core as `Event::WaterFromTileSource`, wound as its tiles wind it. The event names where
the water came from, and so what it needs. The core rewinds each polygon by the right-hand rule,
then unions the polygons, into a `Water` that holds decoded geometry rather than bytes.

`Nearby` decides when to ask and for which box, mints request ids, and keeps the latest answer, all
in one struct. It splits into a `Reach` and a `Requests<T>` before water gets a type of its own.

A third anomaly is a long edge. The picture places only its two ends, so it stays straight where
the scale bends the ground around it. The core densifies each water geometry after the union,
and each rail line as it arrives, adding points along every edge longer than a maximum length, so
the picture bends the edge too.

- [x] Union the water polygons in `crates/map` with `geo`'s `unary_union` before `tippecanoe`
  tiles them, dropping `subtype` and `class`, which nothing reads. Water lines pass as they are
  - The union runs once across every country's water, since neighbouring extracts can share
    features. `unary_union` reads a ring's role from its winding. Overture's water arrives wound
    as GeoParquet recommends: all 3,149,379 exteriors in the five extracts run anticlockwise, and
    all 213,579 holes clockwise. The union adds noise of about 10⁻¹⁰ degrees to each coordinate,
    so the base map test compares coordinates to 6 decimal places.
- [x] Repack with `just gold-pack-map`, copy with `just kiosk-map`, and update the map README's
  size table and layer table
- [x] Reverse each ring in `tiles.js` as it decodes a polygon, so the water it hands the core
  winds exteriors anticlockwise and holes clockwise. The grouping of a `MULTIPOLYGON`'s rings
  still reads the winding in tile coordinates, before the reversal
  - Undone 2026-12-22: the core rewinds water from a tile source itself, as the tasks that
    normalise water in the core set out.
- [x] Stub a check in `platform-core` that a water polygon winds as the core expects, accepting
  every polygon
  - The check sits in `Wkb::new`, where the core already refuses unreadable WKB, so it covers
    every polygon a shell sends, not only water. A refusal is a `RefusedWkb::LeftHanded`.
- [x] Test that the core refuses an `Event::Water` holding a polygon with a clockwise exterior or
  an anticlockwise hole, and accepts one wound as RFC 7946 sets out
- [x] Refuse such an event, as the core refuses unreadable WKB
  - A ring that encloses no area has no winding, and the core accepts it. The MLT specification
    lets such a ring wind either way, and a tile's clipping can leave one.
  - Undone 2026-12-22: `Wkb` returns to plain transport, and a `TileWkb` refuses water wound
    otherwise than its tiles wind it.
- [x] Describe the winding the core expects in "Lines around the fix" in the `platform-core`
  README, citing RFC 7946 and GeoParquet. Add a "Ring winding" section to the `map` README, citing
  the MVT and MLT specifications, and stating that `tiles.js` reverses each ring for the core
  - Both READMEs are rewritten once the core normalises water from a tile source.
- [x] Split `Nearby` in `platform-core/src/lines.rs` into a `Reach`, which decides when to ask and
  for which box, and a `Requests<T>`, which mints request ids and keeps the latest answer. The
  tests stay as they are
- [x] Make `Nearby` generic over what it shows, holding the rail as it does now
- [x] Rename `Event::Water` to `Event::WaterFromTileSource`, carrying a `TileWkb` that accepts any
  WKB it can read
  - `lookout-predictor.js` dispatches the new name here, so the page keeps working. Until `Water`
    exists, the core turns each `TileWkb` into a `Wkb` past its winding check. The test that
    refused left-handed water as an event goes, since water from a tile source winds that way.
- [x] Test that a `TileWkb` refuses a polygon wound by the right-hand rule, and takes one wound as
  the MVT specification sets out
- [x] Refuse such a polygon in `TileWkb`
- [x] Drop the winding check from `Wkb::new`, with `RefusedWkb::LeftHanded` and its tests
- [x] Stop reversing rings in `tiles.js`, and dispatch `WaterFromTileSource` from
  `lookout-predictor.js`
  - Done beside the refusal, since the core refuses the reversed rings, and the page would
    otherwise lose its water. All 13,068 exteriors decoded from the map run clockwise, and all
    11,197 holes anticlockwise.
- [x] Rename `Event::Lines` to `Event::LinesFromTileSource`, carrying `TileWkb` as the water
  does, and dispatch it from `lookout-predictor.js`
- [x] Stub a `Water` in `platform-core/src/water.rs`, holding areas and lines, which
  `Water::from_tiles` builds from `TileWkb` as they came. The water `Nearby` holds it,
  `Model::water()` returns it, and the web view writes it as WKB
  - A `TileWkb` keeps the geometry it decodes for its winding check, and `from_tiles` takes it
    from there. The view writes each area with a new `Wkb::of_polygon`, and reports a failure to
    write in `water_unwritten`, beside `trace_unwritten`. A `Requests` holds its answer as an
    `Option`, so `Model::lines()` and `Model::water()` return `None` before any answer arrives.
- [x] Test that `Water::from_tiles` winds each area by the right-hand rule, shows two overlapping
  areas as one, keeps a hole, and keeps a water line unchanged
- [x] Rewind each polygon with `geo`'s `Orient` in `Water::from_tiles`, then union the polygons
  with `unary_union`
  - The web view and bridge tests no longer compare the water's bytes with what was sent, which
    the union rewrites. They check that one area reaches the view's own field, and the core's
    tests pin the geometry.
- [x] Rewrite the winding in the `platform-core` README, for water normalised from a tile source,
  and in the `map` README's "Ring winding", which no longer has the tile reader reverse rings
- [-] Measure the wasm bundle's size before and after, and record both under Observations
  - Moot: no decision rests on the size, as there is no budget and no other place for the union.
    A slow first load of `/live` brings it back.
- [x] Decide the maximum segment length with the user, from the picture's scale and from how much
  densifying grows the largest box's water and rail WKB, measured along the kiosk journeys
  - 200 m (2026-12-22), from the measurement under Observations. Its worst error stays below half
    a pixel, for a fifth more points.
- [x] Stub densifying the unioned water and the rail in `platform-core`, returning each as it came
  - The rail first became a `Rail` of decoded lines, as the water is a `Water`, so the core can
    densify it. Writing WKB became infallible on the way, and the view dropped `trace_unwritten`
    and `water_unwritten`. Water densifies after the union, so the union never sees the points.
- [x] Test that a long edge of a water area, of a water line, and of a rail line gains points no
  further apart than the maximum, and that its ends stay where they were
- [x] Densify with `geo`'s `Densify` trait, as `Haversine.densify(&geometry, max_segment_length)`
  - The tests that follow lines through to the view used lines longer than 200 m, which now gain
    points. They use lines under 200 m instead, since densifying has tests of its own.
- [x] Watch `/kiosk` with the user over the Firth of Forth, across a tile edge, beside a large
  lake, and along a long straight rail line
  - The hatch no longer doubles, over the Firth of Forth or across tile edges. No large lake or
    long straight rail line came up on the journeys, so densifying rests on its tests and on the
    measurement under Observations.

#### Wrap-up

- [x] Add water and the grey rail to "What the picture means" in `docs/web.md`, legend included
- [x] Describe `GetWater` beside the lines in "Lines around the fix" in the `platform-core` README
- [x] Add the `water` field to "Lines are WKB, named by category" in the `platform/web` README
  - The section is now "Lines and water are WKB", since water is no line and has no category.
- [ ] Replace "reads the `rail` layer alone" in the `map` README
- [ ] Run `just test-no-docker` and clippy, and check `/kiosk` and `/live` under `just serve`

### Observations

- The `water` layer at zoom level 12 in `static/map.pmtiles` holds water in 9,765 of the file's
  11,684 tiles. Counted per tile, as `tippecanoe` cuts a feature at each tile's edge:

  | Geometry | Pieces |
  | --- | --- |
  | `POLYGON` | 9,255 |
  | `MULTIPOLYGON` | 993 |
  | `LINESTRING` | 4,402 |
  | `MULTILINESTRING` | 299 |

  About 70% are areas and 30% are lines, so the picture draws both. The `rail` layer holds 16,056
  `LINESTRING` and 370 `MULTILINESTRING` pieces at the same zoom level.
- Replaying each kiosk journey's samples through the rail's box rule, with the default 5 km
  watching radius, gives a box 30 km across. Each box takes 30 to 49 tiles at zoom level 12. Per
  request box, for the water layer and the rail layer:

  | Session | Requests | Most water features | Most water WKB | Most rail features | Most rail WKB |
  | --- | --- | --- | --- | --- | --- |
  | `caa827e6` | 10 | 74 | 122 KB | 135 | 50 KB |
  | `d8aa0b31` | 7 | 82 | 141 KB | 91 | 38 KB |
  | `533c9d61` | 21 | 38 | 39 KB | 73 | 21 KB |
  | `a489b094` | 35 | 43 | 67 KB | 122 | 37 KB |
  | `28d92db9` | 21 | 33 | 41 KB | 85 | 24 KB |

  The largest box holds 141 KB of water WKB, in 73 pieces, 55 of them areas. That is nearly
  three times the most rail any box holds, from fewer pieces. The WKB counts each ring of a
  `MULTIPOLYGON` as a polygon of its own, as the decoder returns the rings ungrouped. That adds 13
  bytes per extra ring.
- Watching `/kiosk` on 2026-12-22, the hatch reads as water, and the grey rail shows clearly
  enough. No long polygon edge looked out of place. The hatch doubles in two kinds of place:
  - along tile edges, where a tile's buffer repeats its neighbour's pieces
  - where Overture's water features overlap, as across the Firth of Forth
- A straight segment strays from the curve the picture's scale draws it as. The largest gap
  between the drawn chord and that curve, anywhere within the 5 km watching radius, falls 100 m to
  600 m from the fix, where the scale bends most. Along the kiosk journeys, the largest request box
  holds 8,827 points of water and rail at zoom level 12. Densifying adds points to it as follows:

  | Maximum segment | Worst gap | Points added to the largest box |
  | --- | --- | --- |
  | 100 m | 0.12 px | 4,414 (50%) |
  | 200 m | 0.40 px | 1,637 (19%) |
  | 500 m | 1.78 px | 496 (6%) |
  | 1,000 m | 4.76 px | not counted |
- Watching `/kiosk` on 2026-12-22, after the union and densifying, the hatch shows once where
  Overture's water features overlap, as across the Firth of Forth, and once across tile edges.
