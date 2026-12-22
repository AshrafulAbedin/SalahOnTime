// Shared by the main window (app.js) and the tray popover (tray.js).

export const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

export const $ = (id) => document.getElementById(id);

export const ARABIC = { Fajr: "الفجر", Dhuhr: "الظهر", Asr: "العصر", Maghrib: "المغرب", Isha: "العشاء" };

/** Calls `render` with the current snapshot, then again on every change. */
export async function subscribe(render) {
  await listen("snapshot", (event) => render(event.payload));
  render(await invoke("get_snapshot"));
}

/**
 * Where the day stands. `current` is the prayer whose time is in progress;
 * it runs `from` one instant `until` another. Fajr's time ends at sunrise, so
 * between sunrise and Dhuhr nothing is current and the hero counts down to
 * `next` instead.
 */
export function prayerStatus(day, now) {
  const i = day.prayers.findIndex((p) => Date.parse(p.at) > now);
  if (i === -1) return null;
  const next = day.prayers[i];
  const prev = day.prayers[i - 1] ?? null;
  const sunrise = { name: "Sunrise", at: day.sunriseAt, time: day.sunrise };

  if (prev?.name === "Fajr" && now >= Date.parse(sunrise.at)) {
    return { current: null, next, from: sunrise, until: next };
  }
  return { current: prev, next, from: prev, until: prev?.name === "Fajr" ? sunrise : next };
}

/** Changes whenever the hero or the cards need redrawing. */
export const statusKey = (status) => `${status?.current?.at}|${status?.next?.at}`;

/** Fills the hero card (same element ids on both pages). */
export function paintHero(status, now) {
  const { current, next, from, until } = status ?? {};
  const shown = current ?? next;
  $("hero-kicker").textContent = current ? "Now" : "Next prayer";
  $("hero-name").textContent = shown?.name ?? "—";
  $("hero-ar").textContent = shown ? ARABIC[shown.name] : "";
  $("hero-time").textContent = shown?.time ?? "--:--";
  $("hero-countdown-label").textContent = !status ? "" : current ? "Time left" : "Starts in";
  $("progress-from").textContent = !status
    ? ""
    : current
      ? `${until.name} at ${until.time}`
      : `Since ${from.name.toLowerCase()} · ${from.time}`;
  tickHero(status, now);
}

/** Updates only the parts of the hero that change every second. */
export function tickHero(status, now) {
  const { from, until } = status ?? {};
  if (!until) {
    $("hero-countdown").textContent = "--:--:--";
    $("progress-pct").textContent = "";
    $("progress-fill").style.width = "0%";
    return;
  }
  const end = Date.parse(until.at);
  const secs = Math.max(0, Math.floor((end - now) / 1000));
  const pad = (n) => String(n).padStart(2, "0");
  $("hero-countdown").textContent = `${pad(Math.floor(secs / 3600))}:${pad(Math.floor(secs / 60) % 60)}:${pad(secs % 60)}`;

  const start = from ? Date.parse(from.at) : end;
  const pct = end > start ? Math.min(100, Math.max(0, Math.round(((now - start) / (end - start)) * 100))) : 0;
  $("progress-pct").textContent = from ? `${pct}%` : "";
  $("progress-fill").style.width = `${pct}%`;
}
