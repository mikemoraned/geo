import { assertSnapshot } from "@std/testing/snapshot";
import { parseHTML } from "linkedom";
import { format, plugins } from "pretty-format";
import { picture } from "/picture.js";
import { WKBWriter } from "/vendor/loaders-gl-wkt-4.5.4.js";

const RAIL_BY_THE_STATION = [[13.73, 51.04], [13.74, 51.05]];
const TRACE_UP_TO_THE_STATION = [[13.7322, 51.0353], [13.7322, 51.0403]];
const ANTICLOCKWISE_SQUARE = [
  [13.73, 51.04],
  [13.74, 51.04],
  [13.74, 51.05],
  [13.73, 51.05],
  [13.73, 51.04],
];
const CLOCKWISE_HOLE = [
  [13.734, 51.044],
  [13.734, 51.046],
  [13.736, 51.046],
  [13.736, 51.044],
  [13.734, 51.044],
];
const STREAM_WEST_OF_THE_STATION = [[13.72, 51.035], [13.725, 51.042], [13.722, 51.05]];

function wkb(geometry) {
  const bytes = new Uint8Array(WKBWriter.encodeSync(geometry));
  return btoa(Array.from(bytes, (byte) => String.fromCharCode(byte)).join(""));
}

const RAIL = wkb({ type: "LineString", coordinates: RAIL_BY_THE_STATION });
const TRACE = wkb({ type: "LineString", coordinates: TRACE_UP_TO_THE_STATION });
const WATER_AREA_WITH_A_HOLE = wkb({
  type: "Polygon",
  coordinates: [ANTICLOCKWISE_SQUARE, CLOCKWISE_HOLE],
});
const WATER_LINE = wkb({ type: "LineString", coordinates: STREAM_WEST_OF_THE_STATION });

function drawn(view) {
  const { document } = parseHTML("<!doctype html><html><body><svg></svg></body></html>");
  const svg = document.querySelector("svg");
  picture(svg).draw(view);
  return svg;
}

const serializer = (svg) => format(svg, { plugins: [plugins.DOMElement], escapeString: false });

Deno.test("before a fix, only the rings are drawn", async (t) => {
  await assertSnapshot(
    t,
    drawn({ here: null, predicted: [], lines: [], water: [], radius_metres: 0, pass_radius_metres: 0 }),
    { serializer },
  );
});

Deno.test("at a fix, the rail, the trace, and a crossing in each state are drawn", async (t) => {
  await assertSnapshot(
    t,
    drawn({
      here: { position: { x: 13.7322, y: 51.0403 }, speed_mps: 27.8 },
      predicted: [
        { position: { x: 13.7322, y: 51.0403 }, metres: 0, state: "actual_pass" },
        { position: { x: 13.7322, y: 51.0453 }, metres: 556, state: "alerted_pass" },
        { position: { x: 13.7522, y: 51.0603 }, metres: 2_640, state: "candidate_pass" },
      ],
      lines: [{ category: "rail", wkb: RAIL }, { category: "trace", wkb: TRACE }],
      water: [],
      radius_metres: 5_000,
      pass_radius_metres: 250,
    }),
    { serializer },
  );
});

Deno.test("at a fix, a water area and a water line are drawn under the rail", async (t) => {
  await assertSnapshot(
    t,
    drawn({
      here: { position: { x: 13.7322, y: 51.0403 }, speed_mps: 27.8 },
      predicted: [],
      lines: [{ category: "rail", wkb: RAIL }],
      water: [WATER_AREA_WITH_A_HOLE, WATER_LINE],
      radius_metres: 5_000,
      pass_radius_metres: 250,
    }),
    { serializer },
  );
});
