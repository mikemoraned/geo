import init, { process_event, view } from "/wasm/lookout.js";
import { geoAzimuthalEquidistant, geoDistance } from "/vendor/d3-geo-3.1.1.js";
import { scaleSymlog } from "/vendor/d3-scale-4.0.2.js";
import { select } from "/vendor/d3-selection-3.0.1.js";
import "/vendor/d3-transition-3.0.2.js";
import { WKBLoader } from "/vendor/loaders-gl-wkt-4.5.4.js";
import { PMTiles } from "/vendor/pmtiles-4.5.0.js";
import { layerLines } from "/tiles.js";

const loaded = init();

const CROSSINGS = "/crossings.json";
const MAP = "/map.pmtiles";
const RAIL_ZOOM = 12;
const LINEAR_WITHIN_METRES = 500;
const SIZE = 320;
const MIDDLE = SIZE / 2;
const RADIUS = MIDDLE - 4;
const EARTH_RADIUS_METRES = 6_371_008.8;

let map;

function base64(bytes) {
  return btoa(Array.from(bytes, (byte) => String.fromCharCode(byte)).join(""));
}

function geometry(wkb) {
  const bytes = Uint8Array.from(atob(wkb), (character) => character.charCodeAt(0));
  return WKBLoader.parseSync(bytes.buffer);
}

function polylines({ type, coordinates }) {
  return type === "MultiLineString" ? coordinates : [coordinates];
}
const HERE_RADIUS = 3;
const DOT_RADIUS = 3;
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
const RINGED = new Set(["alerted_pass", "actual_pass"]);

function speed(metres_per_second) {
  if (metres_per_second === null || metres_per_second === undefined) return "no speed yet";
  return `${(metres_per_second * 3.6).toFixed(0)} km/h`;
}

class LookoutPredictor extends HTMLElement {
  #screen;
  #picture;
  #rail;

  connectedCallback() {
    const root = this.attachShadow({ mode: "open" });
    root.innerHTML = `
      <style>
        :host { display: block; font: 0.9rem ui-monospace, monospace; color: #7f8; }
        .screen { display: inline-block; padding: 1rem; background: #032; }
        svg { display: block; width: ${SIZE}px; height: ${SIZE}px; }
        .ring-guide, .pass { fill: none; stroke: #175; }
        .lines path { fill: none; }
        .rail { stroke: #3a6; stroke-width: 1.5; stroke-dasharray: 3 2; }
        .trace { stroke: rgba(204, 255, 221, 0.6); stroke-width: 2; }
        .dot { fill: #7f8; }
        .ring { fill: none; stroke: #7f8; }
        .ring.alerted_pass { stroke-dasharray: 2 2; animation: turning 0.5s linear infinite; }
        @keyframes turning { to { stroke-dashoffset: -4; } }
        .here { fill: #cfd; }
        .notice { fill: #7f8; }
        .notice.missed { fill: #f55; }
        .notice.alerted { fill: none; stroke: #7f8; }
        .status { margin: .6rem 0 0; white-space: pre-line; }
      </style>
      <div class="screen">
        <svg viewBox="0 0 ${SIZE} ${SIZE}">
          <clipPath id="reach"><circle cx="${MIDDLE}" cy="${MIDDLE}" r="${RADIUS}"></circle></clipPath>
          <circle class="ring-guide" cx="${MIDDLE}" cy="${MIDDLE}" r="${RADIUS}"></circle>
          <circle class="ring-guide" cx="${MIDDLE}" cy="${MIDDLE}" r="${RADIUS / 2}"></circle>
          <g class="lines" clip-path="url(#reach)"></g>
          <g class="passing"></g>
          <g class="crossings"></g>
          <g class="centre"></g>
          <g class="notices"></g>
        </svg>
        <p class="status">…</p>
      </div>`;
    this.#screen = root.querySelector(".status");
    this.#picture = select(root.querySelector("svg"));

    this.ready = loaded;
  }

  async dispatch(event) {
    if (event === "Reset") this.#picture.select(".notices").selectAll("*").interrupt().remove();
    const requests = JSON.parse(process_event(JSON.stringify(event)));
    let moved = false;
    const notices = [];
    for (const request of requests) {
      if ("Render" in request.effect) moved = true;
      if ("Crossings" in request.effect) await this.#fetchCrossings();
      if ("Lines" in request.effect) this.#fetchRail(request.effect.Lines);
      if ("Notify" in request.effect) notices.push(...request.effect.Notify);
    }
    if (moved) this.#paint();
    this.#play(notices);
  }

  async #fetchCrossings() {
    try {
      const response = await fetch(CROSSINGS);
      if (!response.ok) throw new Error(`${response.status} ${response.statusText}`);
      await this.dispatch({ Crossings: await response.json() });
    } catch (failed) {
      this.#screen.textContent = `could not load ${CROSSINGS}: ${failed.message}`;
    }
  }

  async #fetchRail({ id, area }) {
    this.#rail?.abort();
    const asked = new AbortController();
    this.#rail = asked;
    try {
      map ??= new PMTiles(MAP);
      const { xmin, ymin, xmax, ymax } = area;
      const bounds = [xmin, ymin, xmax, ymax];
      const rail = await layerLines(map, "rail", RAIL_ZOOM, bounds, asked.signal);
      await this.dispatch({ Lines: { id, lines: rail.map(base64) } });
    } catch (failed) {
      if (!asked.signal.aborted) {
        this.#screen.textContent = `could not load the rail from ${MAP}: ${failed.message}`;
      }
    }
  }

  #paint() {
    const {
      now, crossings, radius_metres, pass_radius_metres, here, predicted, lines, trace_unwritten,
    } = JSON.parse(view());
    this.#draw(here, predicted, lines, radius_metres, pass_radius_metres);
    if (trace_unwritten) console.error(`could not draw the trace: ${trace_unwritten}`);
    this.#screen.textContent = [
      now ? new Date(now).toLocaleTimeString() : "no time yet",
      here ? speed(here.speed_mps) : "no position yet",
      here
        ? `${predicted.length} within ${(radius_metres / 1000).toFixed(0)}km`
        : `${crossings.toLocaleString()} crossings`,
    ].join("\n");
  }

  #draw(here, predicted, lines, maximum, passing) {
    const reach = scaleSymlog()
      .domain([0, maximum])
      .range([0, RADIUS])
      .constant(LINEAR_WITHIN_METRES)
      .clamp(true);
    const beyond = reach.copy().clamp(false);
    const { at, metres } = here ? placing(here) : {};

    const paths = here
      ? lines.flatMap(({ category, wkb }) =>
        polylines(geometry(wkb)).map((polyline) => ({
          category,
          d: `M${polyline.map((point) => at(point, beyond(metres(point)))).join("L")}`,
        })))
      : [];
    this.#picture
      .select(".lines")
      .selectAll("path")
      .data(paths)
      .join("path")
      .attr("class", ({ category }) => category)
      .attr("d", ({ d }) => d);

    this.#picture
      .select(".passing")
      .selectAll("circle")
      .data(here ? [reach(passing)] : [])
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
    const crossings = this.#picture.select(".crossings");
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
      .attr("r", 6);

    this.#picture
      .select(".centre")
      .selectAll("circle")
      .data(here ? [here] : [])
      .join("circle")
      .attr("class", "here")
      .attr("cx", MIDDLE)
      .attr("cy", MIDDLE)
      .attr("r", HERE_RADIUS);
  }

  #play(notices) {
    for (const { kind } of notices) {
      const [from, to] = kind === "alerted" ? CLOSING : BURSTING;
      this.#picture
        .select(".notices")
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
  }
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
      return [MIDDLE + out * Math.sin(angle), MIDDLE - out * Math.cos(angle)];
    },
    metres: (point) => geoDistance(centre, point) * EARTH_RADIUS_METRES,
  };
}

customElements.define("lookout-predictor", LookoutPredictor);
