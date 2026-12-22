import "/lookout-predictor.js";
import { readJourneys } from "/kiosk/journeys.js";
import { openMap } from "/kiosk/map.js";

const JOURNEYS = "/map.pmtiles";
const WATCH_EACH_SESSION_MS = 120_000;
const WIDE_ENOUGH_FOR_A_MAP = matchMedia("(min-width: 768px)");
const MAP_MARGIN_PX = 32;
const TICK_INTERVAL_MS = 1_000;
const SPEEDS = {
  sped: {
    ticks: false,
    span: () => WATCH_EACH_SESSION_MS,
    offset: ({ samples }, at) => (at / samples.length) * WATCH_EACH_SESSION_MS,
    at: ({ samples }, elapsed) =>
      Math.min(Math.floor((elapsed / WATCH_EACH_SESSION_MS) * samples.length), samples.length - 1),
  },
  real: {
    ticks: true,
    span: ({ offsets }) => offsets.at(-1),
    offset: ({ offsets }, at) => offsets[at],
    at: ({ offsets }, elapsed) => offsets.findLastIndex((offset) => offset <= elapsed),
  },
};

function introduce(count, speed) {
  const each = WATCH_EACH_SESSION_MS % 60_000 === 0
    ? plural(WATCH_EACH_SESSION_MS / 60_000, "minute")
    : plural(Math.round(WATCH_EACH_SESSION_MS / 1_000), "second");
  const journeys = plural(count, "journey");
  document.querySelector("#intro").textContent =
    `${journeys[0].toUpperCase()}${journeys.slice(1)} recorded on trains, ` +
    "replayed to show what Lookout sees coming up. " +
    (speed === SPEEDS.real
      ? "Each takes as long to replay as it took to record, and "
      : `Each takes ${each} to replay, and `) +
    `${count === 1 ? "it runs" : "they run in turn"} for as long as this is left open.`;
}

function plural(count, thing) {
  if (count === 1) return `a ${thing}`;
  return `${count} ${thing}s`;
}

const predictor = document.querySelector("lookout-predictor");
const said = (message) => {
  document.querySelector("#said").textContent = message;
};

const shown = { journey: undefined, sample: undefined };
let map;

function placeMap() {
  if (WIDE_ENOUGH_FOR_A_MAP.matches && map === undefined) {
    map = openMap(document.querySelector("#map"), JOURNEYS)
      .then((opened) => {
        draw(opened);
        return opened;
      })
      .catch((error) => said(`could not show the map: ${error.message}`));
  } else if (!WIDE_ENOUGH_FOR_A_MAP.matches && map !== undefined) {
    map.then((opened) => opened?.remove());
    map = undefined;
  }
}

function onMap(change) {
  map?.then((opened) => opened && change(opened));
}

function draw(opened) {
  if (shown.journey) opened.showJourney(shown.journey, padding());
  if (shown.sample) opened.showSample(shown.sample);
}

function padding() {
  const panel = document.querySelector("#panel");
  return {
    top: MAP_MARGIN_PX,
    bottom: MAP_MARGIN_PX,
    left: MAP_MARGIN_PX,
    right: panel.offsetWidth + 2 * MAP_MARGIN_PX,
  };
}

await predictor.ready;

placeMap();
WIDE_ENOUGH_FOR_A_MAP.addEventListener("change", placeMap);

try {
  const sessions = (await readJourneys(JOURNEYS)).filter((session) => session.samples.length > 0);
  if (sessions.length === 0) {
    said(`${JOURNEYS} holds no journeys to replay`);
  } else {
    introduce(sessions.length, SPEEDS.sped);
    const { step, pace } = replay(sessions);
    document.querySelector("#previous").addEventListener("click", () => step(-1));
    document.querySelector("#next").addEventListener("click", () => step(1));
    const realTime = document.querySelector("#real-time");
    realTime.addEventListener("change", () => {
      const speed = realTime.checked ? SPEEDS.real : SPEEDS.sped;
      pace(speed);
      introduce(sessions.length, speed);
    });
    document.querySelector("#journeys").hidden = false;
  }
} catch (error) {
  said(`could not read ${JOURNEYS}: ${error.message}`);
}

function replay(sessions) {
  const journeys = sessions.map((session) => {
    const first = Date.parse(session.samples[0].t);
    return { ...session, first, offsets: session.samples.map(({ t }) => Date.parse(t) - first) };
  });
  let session = 0;
  let sent = -1;
  let started;
  let ticked = -Infinity;
  let speed = SPEEDS.sped;

  const begin = (chosen) => {
    session = (chosen + sessions.length) % sessions.length;
    sent = -1;
    started = undefined;
    ticked = -Infinity;
    predictor.dispatch("Reset");
    said(`${journeys[session].crossings} crossings on this journey`);
    shown.journey = journeys[session];
    shown.sample = undefined;
    onMap((opened) => opened.showJourney(shown.journey, padding()));
  };

  const frame = (now) => {
    started ??= now;
    const journey = journeys[session];
    const elapsed = now - started;

    if (elapsed >= speed.span(journey)) {
      begin(session + 1);
    } else {
      const at = speed.at(journey, elapsed);
      if (at > sent) {
        sent = at;
        predictor.dispatch({ Position: journey.samples[at] });
        shown.sample = journey.samples[at];
        onMap((opened) => opened.showSample(shown.sample));
      }
      if (speed.ticks && elapsed - ticked >= TICK_INTERVAL_MS) {
        ticked = elapsed;
        predictor.dispatch({ Tick: new Date(journey.first + elapsed).toISOString() });
      }
    }

    requestAnimationFrame(frame);
  };

  begin(session);
  requestAnimationFrame(frame);
  const pace = (chosen) => {
    if (started !== undefined) {
      started = performance.now() - chosen.offset(journeys[session], Math.max(sent, 0));
    }
    ticked = -Infinity;
    speed = chosen;
  };

  return { step: (by) => begin(session + by), pace };
}
