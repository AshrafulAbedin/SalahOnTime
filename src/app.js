// SalahOnTime window. It renders the snapshots the Rust side sends and saves
// settings; fetching, scheduling, notifications and formatting live in Rust.

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (id) => document.getElementById(id);

const ARABIC = { Fajr: "الفجر", Dhuhr: "الظهر", Asr: "العصر", Maghrib: "المغرب", Isha: "العشاء" };

const svg = (body) =>
  `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">${body}</svg>`;

const ICONS = {
  Fajr: svg('<path d="M12 3v2"/><path d="m5.2 7.2 1.4 1.4"/><path d="m18.8 7.2-1.4 1.4"/><path d="M3 17h18"/><path d="M7 17a5 5 0 0 1 10 0"/><path d="M5 21h14"/>'),
  Dhuhr: svg('<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>'),
  Asr: svg('<circle cx="12" cy="10" r="3.5"/><path d="M12 3v1.5"/><path d="m6.4 6.4 1 1"/><path d="m17.6 6.4-1 1"/><path d="M3 16h18"/><path d="M7 20h10"/>'),
  Maghrib: svg('<path d="M12 10V4"/><path d="m9 7 3 3 3-3"/><path d="M3 17h18"/><path d="M7 17a5 5 0 0 1 10 0"/><path d="M6 21h12"/>'),
  Isha: svg('<path d="M20.5 14.5A8.5 8.5 0 1 1 9.5 3.5a6.5 6.5 0 0 0 11 11Z"/>'),
  bell: svg('<path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9"/><path d="M10.3 21a1.94 1.94 0 0 0 3.4 0"/>'),
  bellOff: svg('<path d="M8.7 3A6 6 0 0 1 18 8a21.3 21.3 0 0 0 .6 5"/><path d="M17 17H3s3-2 3-9a4.67 4.67 0 0 1 .3-1.7"/><path d="M10.3 21a1.94 1.94 0 0 0 3.4 0"/><path d="m2 2 20 20"/>'),
};

let snapshot = null;
/** `at` of the prayer the Today view was last rendered around. */
let renderedNextAt;

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text != null) node.textContent = text;
  return node;
}

function save(changes) {
  invoke("save_settings", { settings: { ...snapshot.settings, ...changes } }).catch((err) =>
    showBanner(String(err)),
  );
}

function showBanner(message) {
  $("banner").hidden = !message;
  $("banner-text").textContent = message || "";
}

function showView(name) {
  document.querySelectorAll("[data-view]").forEach((tab) => {
    const active = tab.dataset.view === name;
    tab.classList.toggle("is-active", active);
    tab.setAttribute("aria-selected", String(active));
  });
  $("view-today").hidden = name !== "today";
  $("view-settings").hidden = name !== "settings";
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

function render(next) {
  snapshot = next;
  const { settings, day, error } = snapshot;

  $("title").textContent = settings.location?.name ?? "SalahOnTime";
  $("meta").textContent = day
    ? `${day.date} · ${day.hijri} · Sunrise ${day.sunrise}`
    : settings.location
      ? "Loading prayer times…"
      : "No location set";

  showBanner(day?.stale ? `Offline: showing the last downloaded times. ${error ?? ""}` : error);
  renderToday();
  renderSettings(settings);
}

function nextAndPrev(prayers, now) {
  const i = prayers.findIndex((p) => Date.parse(p.at) > now);
  return i === -1 ? {} : { next: prayers[i], prev: prayers[i - 1] };
}

function renderToday() {
  const { settings, day, error } = snapshot;
  $("today").hidden = !day;
  $("empty").hidden = Boolean(day);
  if (!day) {
    $("empty").textContent = !settings.location
      ? "Choose a location in Settings to see today's prayer times."
      : error
        ? "Couldn't load prayer times."
        : "Loading prayer times…";
    renderedNextAt = undefined;
    return;
  }

  const now = Date.now();
  const { next, prev } = nextAndPrev(day.prayers, now);
  renderedNextAt = next?.at;

  $("hero-name").textContent = next?.name ?? "—";
  $("hero-ar").textContent = next ? ARABIC[next.name] : "";
  $("hero-time").textContent = next?.time ?? "--:--";
  $("progress-from").textContent = prev ? `Since ${prev.name} · ${prev.time}` : "";

  const grid = $("prayer-grid");
  grid.replaceChildren(
    ...day.prayers.filter((p) => p.today).map((p) => prayerCard(p, next, now, settings)),
  );
  updateCountdown(next, prev, now);
}

function prayerCard(prayer, next, now, settings) {
  const key = prayer.name.toLowerCase();
  const alertOn = Boolean(settings.prayerAlerts[key]);
  const isNext = prayer.at === next?.at;
  const passed = !isNext && Date.parse(prayer.at) < now;

  const card = el("article", `prayer-card${isNext ? " is-next" : passed ? " is-passed" : ""}`);

  const head = el("div", "prayer-card-head");
  const icon = el("div", "prayer-icon-box");
  icon.innerHTML = ICONS[prayer.name];
  const bell = el("button", `card-bell-btn${alertOn ? " is-on" : ""}`);
  bell.type = "button";
  bell.innerHTML = alertOn ? ICONS.bell : ICONS.bellOff;
  bell.title = `${alertOn ? "Turn off" : "Turn on"} ${prayer.name} notifications`;
  bell.setAttribute("aria-pressed", String(alertOn));
  bell.addEventListener("click", () =>
    save({ prayerAlerts: { ...settings.prayerAlerts, [key]: !alertOn } }),
  );
  head.append(icon, bell);

  const body = el("div", "prayer-card-body");
  const titleRow = el("div", "prayer-card-title-row");
  titleRow.append(el("span", "prayer-name", prayer.name), el("span", "arabic arabic--small", ARABIC[prayer.name]));
  body.append(titleRow, el("div", "prayer-time tabular", prayer.time));

  const foot = el("div", "prayer-card-foot");
  const status = el("span", "prayer-status");
  status.append(
    el("span", `status-dot${isNext ? " status-dot--live" : passed ? "" : " status-dot--warm"}`),
    isNext ? "Next" : passed ? "Passed" : "Upcoming",
  );
  foot.append(status);

  card.append(head, body, foot);
  return card;
}

function updateCountdown(next, prev, now) {
  if (!next) {
    $("hero-countdown").textContent = "--:--:--";
    $("progress-pct").textContent = "";
    $("progress-fill").style.width = "0%";
    return;
  }
  const nextMs = Date.parse(next.at);
  const secs = Math.max(0, Math.floor((nextMs - now) / 1000));
  const pad = (n) => String(n).padStart(2, "0");
  $("hero-countdown").textContent = `${pad(Math.floor(secs / 3600))}:${pad(Math.floor(secs / 60) % 60)}:${pad(secs % 60)}`;

  const prevMs = prev ? Date.parse(prev.at) : nextMs;
  const pct = nextMs > prevMs ? Math.round(((now - prevMs) / (nextMs - prevMs)) * 100) : 0;
  $("progress-pct").textContent = prev ? `${pct}%` : "";
  $("progress-fill").style.width = `${pct}%`;
}

function tick() {
  if (!snapshot?.day) return;
  const now = Date.now();
  const { next, prev } = nextAndPrev(snapshot.day.prayers, now);
  if (next?.at !== renderedNextAt) renderToday();
  else updateCountdown(next, prev, now);
}

function renderSettings(settings) {
  $("loc-name").textContent = settings.location?.name ?? "Not set";
  $("loc-region").textContent = settings.location?.region ?? "";

  document.querySelectorAll("[data-setting]").forEach((input) => {
    const value = settings[input.dataset.setting];
    if (input.type === "checkbox") input.checked = Boolean(value);
    else input.value = String(value);
  });
  document.querySelectorAll("[data-school]").forEach((tile) => {
    tile.classList.toggle("is-selected", Number(tile.dataset.school) === settings.asrSchool);
  });
}

// ---------------------------------------------------------------------------
// Location
// ---------------------------------------------------------------------------

function setLocationStatus(message) {
  $("location-status").textContent = message;
}

function chooseLocation(location) {
  $("results").replaceChildren();
  $("search").value = "";
  setLocationStatus("");
  save({ location });
}

function renderResults(places) {
  $("results").replaceChildren(
    ...places.map((place) => {
      const item = el("li");
      item.setAttribute("role", "option");
      item.tabIndex = 0;
      const label = el("div");
      label.append(el("div", "result-name", place.name), el("div", "hint", place.region));
      item.append(label);
      item.addEventListener("click", () => chooseLocation(place));
      item.addEventListener("keydown", (e) => {
        if (e.key === "Enter") chooseLocation(place);
      });
      return item;
    }),
  );
  if (!places.length) setLocationStatus("No matching cities.");
}

function wireLocation() {
  let timer;
  let latest = 0;
  $("search").addEventListener("input", (e) => {
    clearTimeout(timer);
    const query = e.target.value.trim();
    setLocationStatus("");
    if (query.length < 2) {
      $("results").replaceChildren();
      return;
    }
    timer = setTimeout(async () => {
      const mine = ++latest;
      try {
        const places = await invoke("search_places", { query });
        if (mine === latest) renderResults(places);
      } catch (err) {
        if (mine === latest) setLocationStatus(String(err));
      }
    }, 300);
  });

  $("detect").addEventListener("click", async () => {
    const button = $("detect");
    button.disabled = true;
    setLocationStatus("Detecting your city…");
    try {
      chooseLocation(await invoke("detect_location"));
    } catch (err) {
      setLocationStatus(String(err));
    } finally {
      button.disabled = false;
    }
  });
}

// ---------------------------------------------------------------------------
// Boot
// ---------------------------------------------------------------------------

function wire() {
  document.querySelectorAll("[data-view]").forEach((tab) => {
    tab.addEventListener("click", () => showView(tab.dataset.view));
  });

  document.querySelectorAll("[data-setting]").forEach((input) => {
    input.addEventListener("change", () => {
      const value = input.type === "checkbox" ? input.checked : Number(input.value);
      save({ [input.dataset.setting]: value });
    });
  });

  document.querySelectorAll("[data-school]").forEach((tile) => {
    tile.addEventListener("click", () => save({ asrSchool: Number(tile.dataset.school) }));
  });

  $("banner-retry").addEventListener("click", () => invoke("retry"));
  $("test-notification").addEventListener("click", () => invoke("test_notification"));
  wireLocation();
}

async function boot() {
  const methods = await invoke("calculation_methods");
  $("method").append(...methods.map((m) => new Option(m.name, String(m.id))));

  wire();
  await listen("snapshot", (event) => render(event.payload));
  render(await invoke("get_snapshot"));
  showView(snapshot.settings.location ? "today" : "settings");
  setInterval(tick, 1000);
}

boot().catch((err) => showBanner(`SalahOnTime failed to start: ${err}`));
