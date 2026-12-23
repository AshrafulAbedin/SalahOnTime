// Sound & Notification page: built-in Windows sounds, the user's MP3s,
// playback of those MP3s, and the menu button's click.

import { $, invoke } from "./shared.js";

/** Windows notification sounds, by the name the Rust side passes on. */
const SYSTEM_SOUNDS = [
  ["Reminder", "Reminder chime"],
  ["Default", "Default"],
  ["Mail", "Mail"],
  ["SMS", "Message"],
  ["IM", "Instant message"],
  ["Alarm", "Alarm"],
  ["Alarm2", "Alarm 2"],
  ["Call", "Ring"],
  ["Silent", "Silent"],
];
const CUSTOM = "custom:";

const MUSIC_ICON =
  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/></svg>';

// ---------------------------------------------------------------------------
// Playback
// ---------------------------------------------------------------------------

const urls = new Map();
const player = new Audio();
let audio;

/** Plays one of the user's MP3s. */
export async function playCustom(id) {
  if (!urls.has(id)) {
    const bytes = await invoke("sound_data", { id });
    urls.set(id, URL.createObjectURL(new Blob([bytes], { type: "audio/mpeg" })));
  }
  player.pause();
  player.src = urls.get(id);
  player.currentTime = 0;
  await player.play();
}

export function stopCustom() {
  player.pause();
}

/** A soft two-note tick, for the menu button only. */
export function clickSound() {
  audio ??= new AudioContext();
  const t = audio.currentTime;
  for (const [freq, at] of [[880, 0], [1320, 0.045]]) {
    const osc = audio.createOscillator();
    const gain = audio.createGain();
    osc.type = "sine";
    osc.frequency.value = freq;
    gain.gain.setValueAtTime(0.0001, t + at);
    gain.gain.exponentialRampToValueAtTime(0.08, t + at + 0.008);
    gain.gain.exponentialRampToValueAtTime(0.0001, t + at + 0.09);
    osc.connect(gain).connect(audio.destination);
    osc.start(t + at);
    osc.stop(t + at + 0.1);
  }
}

// ---------------------------------------------------------------------------
// Settings page
// ---------------------------------------------------------------------------

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text != null) node.textContent = text;
  return node;
}

/** Plays whatever a sound setting names: an MP3 here, or a test toast. */
export function preview(sound) {
  if (sound.startsWith(CUSTOM)) {
    playCustom(sound.slice(CUSTOM.length)).catch((err) => setStatus(String(err)));
  } else {
    invoke("test_notification", { sound });
  }
}

function setStatus(message) {
  $("sound-status").textContent = message;
}

export function renderSounds(settings) {
  const custom = settings.customSounds;
  document.querySelectorAll("[data-setting$='Sound']").forEach((select) => {
    const system = el("optgroup");
    system.label = "Windows";
    system.append(...SYSTEM_SOUNDS.map(([value, label]) => new Option(label, value)));
    const groups = [system];
    if (custom.length) {
      const mine = el("optgroup");
      mine.label = "Your sounds";
      mine.append(...custom.map((c) => new Option(c.name, CUSTOM + c.id)));
      groups.push(mine);
    }
    select.replaceChildren(...groups);
    select.value = settings[select.dataset.setting];
  });

  $("sound-empty").hidden = custom.length > 0;
  $("sound-list").replaceChildren(
    ...custom.map((sound) => {
      const item = el("li", "sound-item");
      item.insertAdjacentHTML("afterbegin", MUSIC_ICON);
      const play = el("button", "btn btn--surface btn--sm", "Play");
      play.type = "button";
      play.addEventListener("click", () => preview(CUSTOM + sound.id));
      const remove = el("button", "chip-x", "×");
      remove.type = "button";
      remove.title = `Remove ${sound.name}`;
      remove.addEventListener("click", () => {
        stopCustom();
        invoke("remove_sound", { id: sound.id }).catch((err) => setStatus(String(err)));
      });
      item.append(el("span", "sound-name", sound.name), play, remove);
      return item;
    }),
  );
}

export function wireSounds(getSettings) {
  document.querySelectorAll("[data-play]").forEach((button) => {
    button.addEventListener("click", () => preview(getSettings()[button.dataset.play]));
  });

  $("sound-file").addEventListener("change", async (e) => {
    const file = e.target.files[0];
    e.target.value = "";
    if (!file) return;
    if (!/\.mp3$/i.test(file.name) && file.type !== "audio/mpeg") {
      setStatus("Choose an MP3 file.");
      return;
    }
    setStatus(`Adding ${file.name}…`);
    const replacesOldest = getSettings().customSounds.length >= 3;
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      const name = file.name.replace(/\.mp3$/i, "");
      await invoke("add_sound", bytes, { headers: { "x-name": encodeURIComponent(name) } });
      setStatus(replacesOldest ? `Added ${name}. The oldest sound was removed.` : `Added ${name}.`);
    } catch (err) {
      setStatus(String(err));
    }
  });

  // The Rust side asks for an MP3 when a prayer alert uses one.
  window.__TAURI__.event.listen("play-sound", (event) =>
    playCustom(event.payload).catch((err) => console.error("could not play sound", err)),
  );
}
