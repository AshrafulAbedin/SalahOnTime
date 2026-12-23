// Fasting view: Sehri ends at Fajr, Iftar is at Maghrib.

import { $, countdown, percent } from "./shared.js";

/** The fast that is in progress, or the next one. */
function fastFor(day, now) {
  const iftar = day.prayers.find((p) => p.name === "Maghrib" && Date.parse(p.at) > now);
  if (!iftar) return null;
  const end = Date.parse(iftar.at);
  const sehri = day.prayers.findLast((p) => p.name === "Fajr" && Date.parse(p.at) < end);
  if (!sehri) return null;
  return { sehri, iftar, started: now >= Date.parse(sehri.at) };
}

function duration(ms) {
  const mins = Math.round(ms / 60000);
  return `${Math.floor(mins / 60)}h ${mins % 60}m`;
}

/** Draws the whole card; cheap enough to run every second. */
export function renderFasting(snapshot, now) {
  const { settings, day } = snapshot;
  const fast = day && fastFor(day, now);
  $("fast").hidden = !fast;
  $("fast-empty").hidden = Boolean(fast);
  if (!fast) {
    $("fast-empty").textContent = settings.location
      ? "Loading fasting times…"
      : "Choose a location from the menu to see Sehri and Iftar times.";
    return;
  }

  const { sehri, iftar, started } = fast;
  const sehriAt = Date.parse(sehri.at);
  const iftarAt = Date.parse(iftar.at);

  $("fast-kicker").textContent = iftar.today ? "Today's fast" : "Tomorrow's fast";
  $("fast-state").textContent = started ? "Fasting" : iftar.today ? "Sehri time" : "Fast complete";
  $("fast-length").textContent = `${duration(iftarAt - sehriAt)} fast`;
  $("fast-sehri").textContent = sehri.time;
  $("fast-iftar").textContent = iftar.time;

  $("fast-countdown-label").textContent = started ? "Iftar in" : "Sehri ends in";
  $("fast-countdown").textContent = countdown((started ? iftarAt : sehriAt) - now);

  const pct = started ? percent(sehriAt, iftarAt, now) : 0;
  $("fast-fill").style.width = `${pct}%`;
  $("fast-pct").textContent = started ? `${pct}% of the fast done` : "The fast begins at Fajr";
}
