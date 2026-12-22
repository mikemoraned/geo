import { geoAzimuthalEquidistant, geoDistance } from "/vendor/d3-geo-3.1.1.js";
import { scaleSymlog } from "/vendor/d3-scale-4.0.2.js";
import { select } from "/vendor/d3-selection-3.0.1.js";
import "/vendor/d3-transition-3.0.2.js";
import { WKBLoader } from "/vendor/loaders-gl-wkt-4.5.4.js";

export const SIZE = 320;
const MIDDLE = SIZE / 2;
const RADIUS = MIDDLE - 4;
const LINEAR_WITHIN_METRES = 500;
const EARTH_RADIUS_METRES = 6_371_008.8;
const HERE_RADIUS = 3;
const DOT_RADIUS = 3;
const RING_RADIUS = 6;
const HATCH = 6;
const RINGED = new Set(["alerted_pass", "actual_pass"]);
const NOTICE_MS = 800;
const NOTICE_OPACITY = 0.6;
const FRAME_RADIUS = Math.hypot(MIDDLE, MIDDLE);
const HALF_WAY_RADIUS = RADIUS / 2;
const BURSTING = [
  { r: HERE_RADIUS, width: 0, opacity: NOTICE_OPACITY },
  { r: FRAME_RADIUS, width: 0, opacity: 0 },
];
const CLOSING = [annulus(FRAME_RADIUS, 0), annulus(HALF_WAY_RADIUS, NOTICE_OPACITY)];

function annulus(outer, opacity) {
  return { r: (outer + HALF_WAY_RADIUS) / 2, width: outer - HALF_WAY_RADIUS, opacity };
}

function rounded(value) {
  return Math.round(value * 100) / 100;
}

function geometry(wkb) {
  const bytes = Uint8Array.from(atob(wkb), (character) => character.charCodeAt(0));
  return WKBLoader.parseSync(bytes.buffer);
}

function polylines({ type, coordinates }) {
  switch (type) {
    case "LineString":
      return [coordinates];
    case "MultiLineString":
      return coordinates;
    default:
      return [];
  }
}

function polygons({ type, coordinates }) {
  switch (type) {
    case "Polygon":
      return [coordinates];
    case "MultiPolygon":
      return coordinates;
    default:
      return [];
  }
}

export function picture(element) {
  const svg = select(element).attr("viewBox", `0 0 ${SIZE} ${SIZE}`);
  svg
    .append("clipPath")
    .attr("id", "reach")
    .append("circle")
    .attr("cx", MIDDLE)
    .attr("cy", MIDDLE)
    .attr("r", RADIUS);
  svg
    .append("pattern")
    .attr("id", "hatch")
    .attr("class", "hatch")
    .attr("patternUnits", "userSpaceOnUse")
    .attr("width", HATCH)
    .attr("height", HATCH)
    .attr("patternTransform", "rotate(45)")
    .append("path")
    .attr("d", `M${HATCH / 2} 0V${HATCH}M0 ${HATCH / 2}H${HATCH}`);
  for (const r of [RADIUS, HALF_WAY_RADIUS]) {
    svg
      .append("circle")
      .attr("class", "ring-guide")
      .attr("cx", MIDDLE)
      .attr("cy", MIDDLE)
      .attr("r", r);
  }
  const water = svg
    .append("g")
    .attr("class", "water")
    .attr("clip-path", "url(#reach)")
    .attr("fill-rule", "evenodd");
  const lines = svg.append("g").attr("class", "lines").attr("clip-path", "url(#reach)");
  const passing = svg.append("g").attr("class", "passing");
  const crossings = svg.append("g").attr("class", "crossings");
  const centre = svg.append("g").attr("class", "centre");
  const notices = svg.append("g").attr("class", "notices");

  return {
    draw(view) {
      drawn(view, { water, lines, passing, crossings, centre });
    },
    play(noticed) {
      for (const { kind } of noticed) {
        const [from, to] = kind === "alerted" ? CLOSING : BURSTING;
        notices
          .append("circle")
          .attr("class", `notice ${kind}`)
          .attr("cx", MIDDLE)
          .attr("cy", MIDDLE)
          .attr("r", from.r)
          .attr("stroke-width", from.width)
          .style("opacity", from.opacity)
          .transition()
          .duration(NOTICE_MS)
          .attr("r", to.r)
          .attr("stroke-width", to.width)
          .style("opacity", to.opacity)
          .remove();
      }
    },
    silence() {
      notices.selectAll("*").interrupt().remove();
    },
  };
}

function drawn(
  { here, predicted, lines, water, radius_metres, pass_radius_metres },
  { water: watered, lines: lined, passing, crossings, centre },
) {
  const reach = scaleSymlog()
    .domain([0, radius_metres])
    .range([0, RADIUS])
    .constant(LINEAR_WITHIN_METRES)
    .clamp(true);
  const beyond = reach.copy().clamp(false);
  const { at, metres } = here ? placing(here) : {};
  const place = (point) => at(point, beyond(metres(point)));

  const waters = here ? water.map(geometry) : [];
  const areas = waters.flatMap((shape) =>
    polygons(shape).map((rings) => ({
      kind: "area",
      d: rings.map((ring) => `M${ring.map(place).join("L")}Z`).join(""),
    }))
  );
  const courses = waters.flatMap((shape) =>
    polylines(shape).map((polyline) => ({ kind: "line", d: `M${polyline.map(place).join("L")}` }))
  );
  watered
    .selectAll("path")
    .data([...areas, ...courses])
    .join("path")
    .attr("class", ({ kind }) => kind)
    .attr("d", ({ d }) => d);

  const paths = here
    ? lines.flatMap(({ category, wkb }) =>
      polylines(geometry(wkb)).map((polyline) => ({
        category,
        d: `M${polyline.map(place).join("L")}`,
      })))
    : [];
  lined
    .selectAll("path")
    .data(paths)
    .join("path")
    .attr("class", ({ category }) => category)
    .attr("d", ({ d }) => d);

  passing
    .selectAll("circle")
    .data(here ? [rounded(reach(pass_radius_metres))] : [])
    .join("circle")
    .attr("class", "pass")
    .attr("cx", MIDDLE)
    .attr("cy", MIDDLE)
    .attr("r", (r) => r);

  const placed = here
    ? predicted.map(({ position, metres, state }) => {
      const [x, y] = at([position.x, position.y], reach(metres));
      return { x, y, state };
    })
    : [];
  crossings
    .selectAll(".dot")
    .data(placed)
    .join("circle")
    .attr("class", "dot")
    .attr("cx", ({ x }) => x)
    .attr("cy", ({ y }) => y)
    .attr("r", DOT_RADIUS);
  crossings
    .selectAll(".ring")
    .data(placed.filter(({ state }) => RINGED.has(state)))
    .join("circle")
    .attr("class", ({ state }) => `ring ${state}`)
    .attr("cx", ({ x }) => x)
    .attr("cy", ({ y }) => y)
    .attr("r", RING_RADIUS);

  centre
    .selectAll("circle")
    .data(here ? [here] : [])
    .join("circle")
    .attr("class", "here")
    .attr("cx", MIDDLE)
    .attr("cy", MIDDLE)
    .attr("r", HERE_RADIUS);
}

function placing(here) {
  const centre = [here.position.x, here.position.y];
  const project = geoAzimuthalEquidistant()
    .rotate([-centre[0], -centre[1]])
    .translate([0, 0])
    .scale(1);
  return {
    at(point, out) {
      const [x, y] = project(point);
      const angle = Math.atan2(x, -y);
      return [rounded(MIDDLE + out * Math.sin(angle)), rounded(MIDDLE - out * Math.cos(angle))];
    },
    metres: (point) => geoDistance(centre, point) * EARTH_RADIUS_METRES,
  };
}
