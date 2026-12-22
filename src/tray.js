// Tray popover: the current prayer at a glance, plus Open and Quit.

import { $, invoke, paintHero, prayerStatus, statusKey, subscribe, tickHero } from "./shared.js";

let snapshot = null;
let renderedKey;

function render() {
  const { settings, day, error } = snapshot;
  $("place").textContent = settings.location?.name ?? "";
  $("status").hidden = !day;
  $("empty").hidden = Boolean(day);
  if (!day) {
    $("empty").textContent = !settings.location
      ? "Open SalahOnTime to choose your location."
      : error
        ? "Couldn't load prayer times."
        : "Loading prayer times…";
    renderedKey = undefined;
    return;
  }
  $("offline").hidden = !day.stale;
  const now = Date.now();
  const status = prayerStatus(day, now);
  renderedKey = statusKey(status);
  paintHero(status, now);
}

function tick() {
  if (!snapshot?.day) return;
  const now = Date.now();
  const status = prayerStatus(snapshot.day, now);
  if (statusKey(status) !== renderedKey) render();
  else tickHero(status, now);
}

$("open").addEventListener("click", () => invoke("open_window"));
$("quit").addEventListener("click", () => invoke("quit"));
window.addEventListener("keydown", (e) => {
  if (e.key === "Escape") window.__TAURI__.window.getCurrentWindow().hide();
});

subscribe((next) => {
  snapshot = next;
  render();
});
setInterval(tick, 1000);
