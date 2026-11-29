// SalahOnTime frontend.
//
// The Rust side owns fetching, scheduling and notifications. This file only
// asks for a snapshot, renders it, and sends settings back.

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (id) => document.getElementById(id);

// --- Audio DB ---
const dbName = "SalahOnTimeDB";
const storeName = "sounds";
function getDB() {
    return new Promise((resolve, reject) => {
        const request = indexedDB.open(dbName, 1);
        request.onupgradeneeded = () => {
            request.result.createObjectStore(storeName);
        };
        request.onsuccess = () => resolve(request.result);
        request.onerror = () => reject(request.error);
    });
}
async function saveSound(blob) {
    const db = await getDB();
    const tx = db.transaction(storeName, "readwrite");
    tx.objectStore(storeName).put(blob, "notification");
    return new Promise((resolve, reject) => {
        tx.oncomplete = () => resolve();
        tx.onerror = () => reject(tx.error);
    });
}
async function getSound() {
    const db = await getDB();
    const tx = db.transaction(storeName, "readonly");
    const request = tx.objectStore(storeName).get("notification");
    return new Promise((resolve, reject) => {
        request.onsuccess = () => resolve(request.result);
        request.onerror = () => reject(request.error);
    });
}
async function deleteSound() {
    const db = await getDB();
    const tx = db.transaction(storeName, "readwrite");
    tx.objectStore(storeName).delete("notification");
    return new Promise((resolve, reject) => {
        tx.oncomplete = () => resolve();
        tx.onerror = () => reject(tx.error);
    });
}
let currentAudio = null;
async function playNotificationSound() {
    try {
        const blob = await getSound();
        if (blob) {
            if (currentAudio) {
                currentAudio.pause();
                currentAudio.currentTime = 0;
            }
            const url = URL.createObjectURL(blob);
            currentAudio = new Audio(url);
            currentAudio.play().catch(e => console.error("Audio play failed:", e));
        }
    } catch (e) {
        console.error("Failed to play custom sound:", e);
    }
}
// ----------------

const views = {
  setup: $("view-setup"),
  timetable: $("view-timetable"),
  settings: $("view-settings"),
};

/** Last snapshot from the backend; the single source of truth for rendering. */
let snapshot = null;
/** Place chosen in a search list but not yet saved. */
let pendingPlace = null;
let methods = [];

// ---------------------------------------------------------------------------
// Formatting
// ---------------------------------------------------------------------------

/** `clock` arrives as 24-hour "HH:MM" in the location's own time. */
function formatClock(clock) {
  if (!clock) return "--:--";
  if (snapshot?.settings?.use24Hour) return clock;
  const [h, m] = clock.split(":").map(Number);
  const suffix = h < 12 ? "AM" : "PM";
  const hour = h % 12 === 0 ? 12 : h % 12;
  return `${hour}:${String(m).padStart(2, "0")} ${suffix}`;
}

/** "2h 14m", counted from the prayer's absolute instant. */
function countdown(iso) {
  const ms = new Date(iso).getTime() - Date.now();
  if (Number.isNaN(ms)) return "";
  if (ms <= 0) return "now";
  const totalMinutes = Math.floor(ms / 60000);
  const hours = Math.floor(totalMinutes / 60);
  const minutes = totalMinutes % 60;
  if (totalMinutes < 1) return `in ${Math.max(1, Math.floor(ms / 1000))}s`;
  if (hours === 0) return `in ${minutes}m`;
  if (minutes === 0) return `in ${hours}h`;
  return `in ${hours}h ${minutes}m`;
}

/** True when the instant falls on a later day than today at the location. */
function isTomorrow(iso, today) {
  return Boolean(today) && !iso.startsWith(today.date);
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

function showView(name) {
  for (const [key, el] of Object.entries(views)) el.hidden = key !== name;
}

function renderMethods(select, selectedId) {
  select.innerHTML = "";
  for (const m of methods) {
    const option = document.createElement("option");
    option.value = String(m.id);
    option.textContent = m.name;
    option.selected = m.id === selectedId;
    select.append(option);
  }
}

function renderTimetable() {
  const table = snapshot?.timetable;
  const list = $("prayers");

  if (!table) {
    list.innerHTML = "";
    $("location").textContent = snapshot?.settings?.location?.name ?? "—";
    $("date").textContent = "Loading today's times…";
    $("hijri").textContent = "";
    $("next-name").textContent = "—";
    $("next-meta").textContent = "";
    showBanner(snapshot?.error);
    return;
  }

  $("location").textContent = table.locationName;
  $("date").textContent = `${table.today.weekday}, ${table.today.readable}`;
  $("hijri").textContent = table.today.hijri;

  const next = table.upcoming.find((p) => p.notify);
  const nextAt = next?.at ?? null;

  list.innerHTML = "";
  for (const p of table.today.prayers) {
    const li = document.createElement("li");
    if (!p.notify) li.classList.add("passive");
    if (p.at === nextAt) li.classList.add("next");
    else if (new Date(p.at).getTime() < Date.now()) li.classList.add("done");

    const name = document.createElement("span");
    name.className = "name";
    name.textContent = p.name;

    const time = document.createElement("span");
    time.className = "time";
    time.textContent = formatClock(p.clock);

    li.append(name, time);
    list.append(li);
  }

  if (next) {
    const day = isTomorrow(next.at, table.today) ? " tomorrow" : "";
    $("next-name").textContent = next.name;
    $("next-meta").textContent =
      `At ${formatClock(next.clock)}${day} · ${countdown(next.at)}`;
  } else {
    $("next-name").textContent = "—";
    $("next-meta").textContent = "";
  }

  showBanner(
    table.stale
      ? "Unable to update prayer times. Showing the times last downloaded."
      : snapshot?.error,
  );
}

function showBanner(message) {
  const banner = $("banner");
  banner.textContent = message ?? "";
  banner.hidden = !message;
}

/** Refreshes just the countdown line, once a second. */
function tickCountdown() {
  const table = snapshot?.timetable;
  if (!table || views.timetable.hidden) return;
  const next = table.upcoming.find((p) => p.notify);
  if (!next) return;
  const day = isTomorrow(next.at, table.today) ? " tomorrow" : "";
  $("next-meta").textContent =
    `At ${formatClock(next.clock)}${day} · ${countdown(next.at)}`;
  // The instant just passed — ask the backend for the advanced schedule.
  if (new Date(next.at).getTime() <= Date.now() - 1000) refresh(false);
}

function renderSettings() {
  const s = snapshot.settings;
  renderMethods($("settings-method"), s.calculationMethod);
  $("current-location").textContent = s.location
    ? `Currently: ${s.location.name} (${s.location.latitude.toFixed(3)}, ${s.location.longitude.toFixed(3)})`
    : "No location set.";
  $("opt-notifications").checked = s.notificationsEnabled;
  $("opt-startup").checked = s.startWithSystem;
  $("opt-tray").checked = s.minimizeToTray;
  $("opt-24h").checked = s.use24Hour;
  $("settings-search").value = "";
  $("settings-results").innerHTML = "";
  $("settings-status").textContent = "";
  $("opt-sound").value = "";
  pendingPlace = null;
}

function render() {
  if (!snapshot) return;
  if (!snapshot.configured) {
    showView("setup");
    return;
  }
  if (views.settings.hidden) showView("timetable");
  renderTimetable();
}

// ---------------------------------------------------------------------------
// Place search
// ---------------------------------------------------------------------------

function placeLabel(place) {
  return [place.admin, place.country].filter(Boolean).join(", ");
}

function renderResults(listEl, places, onPick) {
  listEl.innerHTML = "";
  for (const place of places) {
    const li = document.createElement("li");
    li.setAttribute("role", "option");
    li.innerHTML = "";

    const name = document.createElement("div");
    name.textContent = place.name;

    const sub = document.createElement("div");
    sub.className = "place-sub";
    sub.textContent = placeLabel(place);

    li.append(name, sub);
    li.addEventListener("click", () => onPick(place, li));
    listEl.append(li);
  }
}

/** Debounced city search wired to one input/list pair. */
function wireSearch(inputId, listId, statusId, onPick) {
  const input = $(inputId);
  const list = $(listId);
  let timer = null;
  let sequence = 0;

  input.addEventListener("input", () => {
    clearTimeout(timer);
    const query = input.value.trim();
    if (query.length < 2) {
      list.innerHTML = "";
      return;
    }
    timer = setTimeout(async () => {
      const mine = ++sequence;
      try {
        const places = await invoke("search_places", { query });
        if (mine !== sequence) return; // A newer keystroke won.
        if (places.length === 0) {
          $(statusId).textContent = "No matching place found.";
          $(statusId).classList.remove("error");
          list.innerHTML = "";
          return;
        }
        $(statusId).textContent = "";
        renderResults(list, places, onPick);
      } catch (err) {
        if (mine !== sequence) return;
        setStatus(statusId, String(err), true);
      }
    }, 300);
  });
}

function setStatus(id, message, isError = false) {
  const el = $(id);
  el.textContent = message;
  el.classList.toggle("error", isError);
}

// ---------------------------------------------------------------------------
// Backend calls
// ---------------------------------------------------------------------------

async function loadSnapshot() {
  snapshot = await invoke("get_snapshot");
  render();
}

async function refresh(force) {
  try {
    snapshot = await invoke("refresh_times", { force });
    render();
  } catch (err) {
    // The backend keeps the previous times and flags them stale; re-read so
    // the banner appears rather than replacing the table with an error.
    await loadSnapshot();
    showBanner(String(err));
  }
}

async function persist(next, statusId) {
  setStatus(statusId, "Saving…");
  try {
    snapshot = await invoke("save_settings", { settings: next });
    render();
    return true;
  } catch (err) {
    setStatus(statusId, String(err), true);
    return false;
  }
}

function placeToLocation(place) {
  return {
    latitude: place.latitude,
    longitude: place.longitude,
    name: place.name,
    timezone: place.timezone ?? "",
  };
}

// ---------------------------------------------------------------------------
// Wiring
// ---------------------------------------------------------------------------

function markSelected(list, li) {
  for (const other of list.querySelectorAll("li")) {
    other.removeAttribute("aria-selected");
  }
  li.setAttribute("aria-selected", "true");
}

async function completeSetup(place) {
  const next = {
    ...snapshot.settings,
    location: placeToLocation(place),
    calculationMethod: Number($("setup-method").value),
  };
  setStatus("setup-status", `Loading prayer times for ${place.name}…`);
  const ok = await persist(next, "setup-status");
  if (ok) {
    $("search").value = "";
    $("results").innerHTML = "";
    setStatus("setup-status", "");
  }
}

function wire() {
  // --- setup ---
  wireSearch("search", "results", "setup-status", (place, li) => {
    markSelected($("results"), li);
    completeSetup(place);
  });

  $("detect").addEventListener("click", async () => {
    const button = $("detect");
    button.disabled = true;
    setStatus("setup-status", "Detecting your location…");
    try {
      const place = await invoke("detect_location");
      await completeSetup(place);
    } catch (err) {
      setStatus("setup-status", `${err} — search for your city instead.`, true);
    } finally {
      button.disabled = false;
    }
  });

  // --- timetable ---
  $("refresh").addEventListener("click", async () => {
    const button = $("refresh");
    button.disabled = true;
    button.textContent = "Refreshing…";
    await refresh(true);
    button.disabled = false;
    button.textContent = "Refresh times";
  });

  $("minimize").addEventListener("click", () => invoke("hide_window"));

  $("open-settings").addEventListener("click", () => {
    renderSettings();
    showView("settings");
  });

  // --- settings ---
  $("close-settings").addEventListener("click", () => {
    showView("timetable");
    renderTimetable();
  });

  $("opt-sound").addEventListener("change", async (e) => {
    const file = e.target.files[0];
    if (!file) return;
    if (file.size > 2 * 1024 * 1024) {
      setStatus("settings-status", "File is too large (max 2MB).", true);
      e.target.value = "";
      return;
    }
    try {
      await saveSound(file);
      setStatus("settings-status", "Custom sound saved.");
    } catch (err) {
      setStatus("settings-status", `Failed to save sound: ${err}`, true);
    }
  });

  $("test-sound").addEventListener("click", playNotificationSound);
  
  $("clear-sound").addEventListener("click", async () => {
    await deleteSound();
    $("opt-sound").value = "";
    setStatus("settings-status", "Custom sound cleared.");
  });

  wireSearch("settings-search", "settings-results", "settings-status", (place, li) => {
    markSelected($("settings-results"), li);
    pendingPlace = place;
    setStatus("settings-status", `${place.name} selected — press Save to apply.`);
  });

  $("save-settings").addEventListener("click", async () => {
    const next = {
      ...snapshot.settings,
      location: pendingPlace ? placeToLocation(pendingPlace) : snapshot.settings.location,
      calculationMethod: Number($("settings-method").value),
      notificationsEnabled: $("opt-notifications").checked,
      startWithSystem: $("opt-startup").checked,
      minimizeToTray: $("opt-tray").checked,
      use24Hour: $("opt-24h").checked,
    };
    const ok = await persist(next, "settings-status");
    if (ok) {
      pendingPlace = null;
      showView("timetable");
      renderTimetable();
    }
  });

  $("quit").addEventListener("click", () => invoke("quit_app"));
}

// ---------------------------------------------------------------------------
// Backend events
// ---------------------------------------------------------------------------

function subscribe() {
  listen("timetable-updated", (event) => {
    if (!snapshot) return;
    snapshot = { ...snapshot, timetable: event.payload, error: null };
    render();
  });

  listen("timetable-error", (event) => {
    showBanner(String(event.payload));
  });

  listen("prayer-started", () => {
    refresh(false);
    playNotificationSound();
  });

  listen("refresh-started", () => refresh(true));

  // The tray menu asks for a specific view.
  listen("navigate", (event) => {
    if (event.payload === "settings" && snapshot?.configured) {
      renderSettings();
      showView("settings");
    } else {
      render();
    }
  });
}

async function main() {
  methods = await invoke("get_calculation_methods");
  await loadSnapshot();
  renderMethods($("setup-method"), snapshot.settings.calculationMethod);
  wire();
  subscribe();
  setInterval(tickCountdown, 1000);
}

main().catch((err) => {
  document.body.innerHTML =
    `<div class="view"><p class="banner">SalahOnTime failed to start: ${err}</p></div>`;
});
