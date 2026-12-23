// Read view: books, articles and lectures with notes, categories and links.
// Stored in this window's localStorage; nothing leaves the machine.

import { $, invoke } from "./shared.js";

const KEY = "salahontime.reads";

/** @type {{id: string, title: string, notes: string, categories: string[], resources: {title: string, url: string}[], updated: number}[]} */
let reads = load();
let filter = null;
/** The read open in the editor; `null` while adding a new one. */
let editing = null;
let draftCats = [];

function load() {
  try {
    return JSON.parse(localStorage.getItem(KEY)) ?? [];
  } catch {
    return [];
  }
}

function persist() {
  localStorage.setItem(KEY, JSON.stringify(reads));
}

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text != null) node.textContent = text;
  return node;
}

const allCategories = () => [...new Set(reads.flatMap((r) => r.categories))].sort((a, b) => a.localeCompare(b));

function chip(label, { active = false, onClick, onRemove } = {}) {
  const node = el(onClick ? "button" : "span", `chip${active ? " is-active" : ""}`, label);
  if (onClick) {
    node.type = "button";
    node.addEventListener("click", onClick);
  }
  if (onRemove) {
    const x = el("button", "chip-x", "×");
    x.type = "button";
    x.setAttribute("aria-label", `Remove ${label}`);
    x.addEventListener("click", onRemove);
    node.append(x);
  }
  return node;
}

// ---------------------------------------------------------------------------
// List
// ---------------------------------------------------------------------------

function renderList() {
  const cats = allCategories();
  if (filter && !cats.includes(filter)) filter = null;
  $("read-filters").replaceChildren(
    ...(cats.length
      ? [chip("All", { active: !filter, onClick: () => setFilter(null) }),
         ...cats.map((c) => chip(c, { active: filter === c, onClick: () => setFilter(c) }))]
      : []),
  );

  const shown = reads
    .filter((r) => !filter || r.categories.includes(filter))
    .sort((a, b) => b.updated - a.updated);
  $("read-empty").hidden = reads.length > 0;
  $("read-list").replaceChildren(...shown.map(readCard));
}

function setFilter(category) {
  filter = category;
  renderList();
}

function readCard(read) {
  const card = el("article", "read-card");
  card.tabIndex = 0;
  card.addEventListener("click", () => openEditor(read));
  card.addEventListener("keydown", (e) => {
    if (e.key === "Enter") openEditor(read);
  });

  card.append(el("h3", "read-title", read.title || "Untitled"));
  if (read.categories.length) {
    const row = el("div", "chip-row");
    row.append(...read.categories.map((c) => chip(c)));
    card.append(row);
  }
  if (read.notes.trim()) card.append(el("p", "read-notes", read.notes.trim()));
  if (read.resources.length) {
    const links = el("div", "read-links");
    for (const res of read.resources) {
      const link = el("button", "read-link", res.title || res.url);
      link.type = "button";
      link.title = res.url;
      link.addEventListener("click", (e) => {
        e.stopPropagation();
        invoke("open_link", { url: res.url }).catch((err) => alert(err));
      });
      links.append(link);
    }
    card.append(links);
  }
  return card;
}

// ---------------------------------------------------------------------------
// Editor
// ---------------------------------------------------------------------------

function openEditor(read = null) {
  editing = read;
  draftCats = [...(read?.categories ?? (filter ? [filter] : []))];
  $("editor-title").value = read?.title ?? "";
  $("editor-notes").value = read?.notes ?? "";
  $("editor-cat-input").value = "";
  $("editor-resources").replaceChildren();
  (read?.resources ?? []).forEach(addResourceRow);
  $("editor-delete").hidden = !read;
  renderDraftCats();
  $("editor").showModal();
  growNotes();
  $("editor-title").focus();
}

function renderDraftCats() {
  $("editor-cats").replaceChildren(
    ...draftCats.map((c) =>
      chip(c, {
        onRemove: () => {
          draftCats = draftCats.filter((x) => x !== c);
          renderDraftCats();
        },
      }),
    ),
  );
  const typed = $("editor-cat-input").value.trim().toLowerCase();
  const suggestions = allCategories().filter(
    (c) => !draftCats.includes(c) && (!typed || c.toLowerCase().includes(typed)),
  );
  $("editor-cat-suggest").replaceChildren(
    ...suggestions.map((c) => chip(`+ ${c}`, { onClick: () => addCategory(c) })),
  );
}

function addCategory(name) {
  const value = name.trim();
  if (value && !draftCats.some((c) => c.toLowerCase() === value.toLowerCase())) draftCats.push(value);
  $("editor-cat-input").value = "";
  renderDraftCats();
}

function addResourceRow(res = { title: "", url: "" }) {
  const row = el("div", "resource-row");
  const title = el("input", "prop-input");
  title.placeholder = "Title";
  title.value = res.title;
  const url = el("input", "prop-input");
  url.placeholder = "https://…";
  url.type = "url";
  url.value = res.url;
  const remove = el("button", "chip-x", "×");
  remove.type = "button";
  remove.setAttribute("aria-label", "Remove resource");
  remove.addEventListener("click", () => row.remove());
  row.append(title, url, remove);
  $("editor-resources").append(row);
  return row;
}

function growNotes() {
  const notes = $("editor-notes");
  notes.style.height = "auto";
  notes.style.height = `${Math.max(140, notes.scrollHeight)}px`;
}

function normalizeUrl(raw) {
  const url = raw.trim();
  if (!url) return "";
  return /^https?:\/\//i.test(url) ? url : `https://${url}`;
}

function saveEditor() {
  // A category typed but not yet confirmed with Enter still counts.
  if ($("editor-cat-input").value.trim()) addCategory($("editor-cat-input").value);
  const resources = [...$("editor-resources").children]
    .map((row) => {
      const [title, url] = row.querySelectorAll("input");
      return { title: title.value.trim(), url: normalizeUrl(url.value) };
    })
    .filter((r) => r.url);
  const read = {
    id: editing?.id ?? crypto.randomUUID(),
    title: $("editor-title").value.trim(),
    notes: $("editor-notes").value,
    categories: draftCats,
    resources,
    updated: Date.now(),
  };
  if (!read.title && !read.notes.trim() && !resources.length) return; // nothing to keep
  reads = [read, ...reads.filter((r) => r.id !== read.id)];
  persist();
  renderList();
}

export function initReads() {
  $("read-add").addEventListener("click", () => openEditor());
  $("editor-form").addEventListener("submit", saveEditor);
  $("editor-cancel").addEventListener("click", () => $("editor").close());
  $("editor-delete").addEventListener("click", () => {
    if (!editing || !confirm(`Delete "${editing.title || "Untitled"}"?`)) return;
    reads = reads.filter((r) => r.id !== editing.id);
    persist();
    renderList();
    $("editor").close();
  });
  $("editor-add-resource").addEventListener("click", () => addResourceRow().querySelector("input").focus());
  $("editor-notes").addEventListener("input", growNotes);
  $("editor-cat-input").addEventListener("input", renderDraftCats);
  $("editor-cat-input").addEventListener("keydown", (e) => {
    if (e.key === "Enter" || e.key === ",") {
      e.preventDefault();
      addCategory(e.target.value);
    } else if (e.key === "Backspace" && !e.target.value && draftCats.length) {
      draftCats.pop();
      renderDraftCats();
    }
  });
  // Enter in the title moves on instead of submitting the form.
  $("editor-title").addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      $("editor-notes").focus();
    }
  });
  // Clicking the backdrop closes the editor.
  $("editor").addEventListener("click", (e) => {
    if (e.target === $("editor")) $("editor").close();
  });
  renderList();
}
