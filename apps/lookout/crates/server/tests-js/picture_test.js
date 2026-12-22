import { assertSnapshot } from "@std/testing/snapshot";
import { parseHTML } from "linkedom";
import { format, plugins } from "pretty-format";
import { picture } from "/picture.js";

const RAIL = "AQIAAAACAAAA9ihcj8J1K0CF61G4HoVJQHsUrkfheitAZmZmZmaGSUA=";
const TRACE = "AQIAAAACAAAALUMc6+J2K0A/xty1hIRJQC1DHOviditAsAPnjCiFSUA=";
const WATER_AREA_WITH_A_HOLE =
  "AQMAAAACAAAABQAAAPYoXI/CdStAhetRuB6FSUD2KFyPwnUrQGZmZmZmhklAexSuR+F6K0BmZmZmZoZJQHsUrkfheitAhetRuB6FSUD2KFyPwnUrQIXrUbgehUlABQAAACuHFtnOdytAEoPAyqGFSUBGtvP91HgrQBKDwMqhhUlARrbz/dR4K0DZzvdT44VJQCuHFtnOdytA2c73U+OFSUArhxbZzncrQBKDwMqhhUlA";
const WATER_LINE = "AQIAAAADAAAAcT0K16NwK0AUrkfheoRJQDMzMzMzcytATDeJQWCFSUCLbOf7qXErQGZmZmZmhklA";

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
