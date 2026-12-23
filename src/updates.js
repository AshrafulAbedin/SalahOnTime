// Update banner and the "Check for updates" row in System settings. Rust
// checks GitHub Releases on its own; this only shows the result and starts
// the install when the user asks.

import { $, invoke } from "./shared.js";

const { listen } = window.__TAURI__.event;

const IDLE = "SalahOnTime checks for new versions on its own";

function show(update) {
  $("update-banner").hidden = !update;
  if (update) {
    $("update-banner-text").textContent = `SalahOnTime ${update.version} is available.`;
    $("update-status").textContent = `Version ${update.version} is ready to install`;
  }
}

async function check() {
  const button = $("update-check");
  button.disabled = true;
  $("update-status").textContent = "Checking…";
  try {
    const update = await invoke("check_for_update");
    show(update);
    if (!update) $("update-status").textContent = "You have the latest version";
  } catch (err) {
    $("update-status").textContent = `Couldn't check for updates: ${err}`;
  } finally {
    button.disabled = false;
  }
}

async function install() {
  const button = $("update-install");
  button.disabled = true;
  button.textContent = "Installing…";
  try {
    // The installer closes the app and reopens it on the new version.
    await invoke("install_update");
  } catch (err) {
    $("update-banner-text").textContent = `The update failed: ${err}`;
    button.disabled = false;
    button.textContent = "Try again";
  }
}

export async function initUpdates() {
  $("update-status").textContent = IDLE;
  $("update-check").addEventListener("click", check);
  $("update-install").addEventListener("click", install);
  await listen("update", (event) => show(event.payload));
  show(await invoke("pending_update"));
}
