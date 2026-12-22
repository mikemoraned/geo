import init, { process_event, view } from "/wasm/lookout.js";
import { PMTiles } from "/vendor/pmtiles-4.5.0.js";
import { picture, SIZE } from "/picture.js";
import { layerGeometries } from "/tiles.js";

const loaded = init();

const CROSSINGS = "/crossings.json";
const MAP = "/map.pmtiles";
const ZOOM = 12;

let map;

function base64(bytes) {
  return btoa(Array.from(bytes, (byte) => String.fromCharCode(byte)).join(""));
}

function speed(metres_per_second) {
  if (metres_per_second === null || metres_per_second === undefined) return "no speed yet";
  return `${(metres_per_second * 3.6).toFixed(0)} km/h`;
}

class LookoutPredictor extends HTMLElement {
  #screen;
  #picture;
  #rail;
  #water;

  connectedCallback() {
    const root = this.attachShadow({ mode: "open" });
    root.innerHTML = `
      <style>
        :host { display: block; font: 0.9rem ui-monospace, monospace; color: #7f8; }
        .screen { display: inline-block; padding: 1rem; background: #032; }
        svg { display: block; width: ${SIZE}px; height: ${SIZE}px; }
        .ring-guide, .pass { fill: none; stroke: #175; }
        .water { fill: url(#hatch); }
        .water .line { fill: none; stroke: #39f; stroke-width: 1.5; }
        .hatch path { stroke: #39f; stroke-width: 1.5; }
        .lines path { fill: none; }
        .rail { stroke: #999; stroke-width: 1.5; stroke-dasharray: 3 2; }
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
        <svg></svg>
        <p class="status">…</p>
      </div>`;
    this.#screen = root.querySelector(".status");
    this.#picture = picture(root.querySelector("svg"));

    this.ready = loaded;
  }

  async dispatch(event) {
    if (event === "Reset") this.#picture.silence();
    const requests = JSON.parse(process_event(JSON.stringify(event)));
    let moved = false;
    const notices = [];
    for (const request of requests) {
      if ("Render" in request.effect) moved = true;
      if ("Crossings" in request.effect) await this.#fetchCrossings();
      if ("Lines" in request.effect) this.#fetchRail(request.effect.Lines);
      if ("Water" in request.effect) this.#fetchWater(request.effect.Water);
      if ("Notify" in request.effect) notices.push(...request.effect.Notify);
    }
    if (moved) this.#paint();
    this.#picture.play(notices);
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
    this.#rail = new AbortController();
    await this.#fetchLayer("rail", area, this.#rail, (lines) => ({
      LinesFromTileSource: { id, lines },
    }));
  }

  async #fetchWater({ id, area }) {
    this.#water?.abort();
    this.#water = new AbortController();
    await this.#fetchLayer("water", area, this.#water, (water) => ({
      WaterFromTileSource: { id, water },
    }));
  }

  async #fetchLayer(layer, { xmin, ymin, xmax, ymax }, asked, answer) {
    try {
      map ??= new PMTiles(MAP);
      const bounds = [xmin, ymin, xmax, ymax];
      const geometries = await layerGeometries(map, layer, ZOOM, bounds, asked.signal);
      await this.dispatch(answer(geometries.map(base64)));
    } catch (failed) {
      if (!asked.signal.aborted) {
        this.#screen.textContent = `could not load the ${layer} from ${MAP}: ${failed.message}`;
      }
    }
  }

  #paint() {
    const projected = JSON.parse(view());
    const { now, crossings, radius_metres, here, predicted, trace_unwritten, water_unwritten } =
      projected;
    this.#picture.draw(projected);
    if (trace_unwritten) console.error(`could not draw the trace: ${trace_unwritten}`);
    if (water_unwritten) console.error(`could not draw the water: ${water_unwritten}`);
    this.#screen.textContent = [
      now ? new Date(now).toLocaleTimeString() : "no time yet",
      here ? speed(here.speed_mps) : "no position yet",
      here
        ? `${predicted.length} within ${(radius_metres / 1000).toFixed(0)}km`
        : `${crossings.toLocaleString()} crossings`,
    ].join("\n");
  }
}

customElements.define("lookout-predictor", LookoutPredictor);
