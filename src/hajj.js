// Hajj view: the three types of Hajj, the rites day by day with their
// sources, and a pointer to Nusuk. The content is static; only the dates
// change, worked out on the Umm al-Qura calendar that Saudi Arabia uses.

import { $, invoke } from "./shared.js";

const svg = (body) =>
  `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;

/** The Kaaba as a small cube with its band, drawn around (x, y). */
const kaaba = (x, y, s = 1) => {
  const p = (dx, dy) => `${x + dx * s} ${y + dy * s}`;
  return (
    `<path d="M${p(-5, -2.5)} L${p(0, -5)} L${p(5, -2.5)} V${y + 4.5 * s} L${p(0, 7)} L${p(-5, 4.5)} Z"/>` +
    `<path d="M${p(-5, -2.5)} L${p(0, 0)} L${p(5, -2.5)}"/><path d="M${p(0, 0)} V${y + 7 * s}"/>` +
    `<path d="M${p(-5, 0)} L${p(0, 2.5)} L${p(5, 0)}"/>`
  );
};

const ICONS = {
  kaaba: svg(kaaba(12, 10, 1.3)),
  // Head and shoulders, with the upper sheet draped over one shoulder.
  ihram: svg('<circle cx="12" cy="5" r="2.5"/><path d="M5 21v-5.5a7 7 0 0 1 14 0V21"/><path d="M8.2 9.6 15.5 21"/><path d="M5 17h14"/>'),
  // The Kaaba with a path circling it.
  tawaf: svg(`${kaaba(12, 11, 0.75)}<path d="M19.5 15A8 8 0 1 1 18.4 6.6"/><path d="M18.9 3.2v3.6h-3.6"/>`),
  // Safa and Marwah, walked between.
  sai: svg('<path d="M2 19h20"/><path d="M2.5 19 6 13.5 9.5 19"/><path d="M14.5 19 18 13.5 21.5 19"/><path d="M8 8h8"/><path d="M14 6l2 2-2 2"/><path d="M10 6 8 8l2 2"/>'),
  // The tents of Mina.
  mina: svg('<path d="M2 20h20"/><path d="M3.5 20 9 9l5.5 11"/><path d="M9 9v11"/><path d="M9 9V5.5"/><path d="M14.5 20 18 13l3.5 7"/>'),
  // Jabal al-Rahmah with its pillar, under the afternoon sun.
  arafah: svg('<path d="M2 20h20"/><path d="M4 20 11 10l7 10"/><path d="M11 10V5"/><path d="M9.5 5h3"/><circle cx="19" cy="6" r="2"/>'),
  // Night under the open sky, gathering pebbles.
  muzdalifah: svg('<path d="M20.5 10A5.5 5.5 0 1 1 14 3.5a4.2 4.2 0 0 0 6.5 6.5Z"/><circle cx="5" cy="19" r="1.6"/><circle cx="10" cy="19.5" r="1.6"/><circle cx="7.5" cy="15.5" r="1.6"/>'),
  // A pebble thrown at the pillar.
  jamarat: svg('<path d="M15.5 3h4v16h-4z"/><path d="M13 21h9"/><circle cx="4.5" cy="11" r="1.6"/><path d="M8 11h4"/><path d="M10.5 8.8 12.7 11l-2.2 2.2"/>'),
  // The sacrificial animal.
  hady: svg('<path d="M6.5 10.5a3 3 0 0 1 4.6-2.3 3 3 0 0 1 4.8.4 3 3 0 0 1 .6 5.9H7.4a2.6 2.6 0 0 1-.9-4Z"/><path d="M9 14.5V19"/><path d="M14.5 14.5V19"/><path d="M16.5 9.2 20.5 8v3.4l-2.6.9"/>'),
  // Shaving or trimming the hair.
  halq: svg('<circle cx="6" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M8.2 8.2 20 20"/><path d="M8.2 15.8 20 4"/>'),
  // Leaving the Kaaba for home.
  farewell: svg(`${kaaba(8, 11, 0.85)}<path d="M15.5 12h6"/><path d="M18.5 9l3 3-3 3"/>`),
  // Types: Umrah, a break, then Hajj; the two joined; Hajj alone.
  tamattu: svg('<circle cx="5.5" cy="12" r="3.5"/><circle cx="18.5" cy="12" r="3.5"/><path d="M10.5 12h.01"/><path d="M13.5 12h.01"/>'),
  qiran: svg('<circle cx="9" cy="12" r="5.5"/><circle cx="15" cy="12" r="5.5"/>'),
  ifrad: svg('<circle cx="12" cy="12" r="6.5"/><circle cx="12" cy="12" r="1.6"/>'),
  // A phone carrying the Nusuk card.
  nusuk: svg('<rect x="6" y="2" width="12" height="20" rx="2.5"/><path d="M10.5 18.5h3"/><rect x="8.5" y="6" width="7" height="8" rx="1"/><circle cx="12" cy="9" r="1.3"/><path d="M10.3 12.4a2 2 0 0 1 3.4 0"/>'),
  book: svg('<path d="M2 4h6a4 4 0 0 1 4 4v13a3 3 0 0 0-3-3H2Z"/><path d="M22 4h-6a4 4 0 0 0-4 4v13a3 3 0 0 1 3-3h7Z"/>'),
  link: svg('<path d="M14 4h6v6"/><path d="M20 4 11 13"/><path d="M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"/>'),
};

/** Where each rite comes from. Keys are cited by the rites below. */
const SOURCES = {
  q3_97: { label: "Qur'an 3:97", title: "Hajj is owed to Allah by all who are able", url: "https://quran.com/3/97" },
  q2_196: { label: "Qur'an 2:196–203", title: "Hajj and Umrah, the sacrifice, Arafah and the days of Mina", url: "https://quran.com/2/196-203" },
  q22_27: { label: "Qur'an 22:26–29", title: "The call to Hajj, the sacrifice and the Tawaf of the Ancient House", url: "https://quran.com/22/26-29" },
  m1218: { label: "Muslim 1218", title: "Jabir's account of the Prophet's ﷺ Hajj, step by step", url: "https://sunnah.com/muslim:1218a" },
  m1297: { label: "Muslim 1297", title: "“Take your rites from me”, said while stoning on the Day of Sacrifice", url: "https://sunnah.com/muslim:1297" },
  m1306: { label: "Muslim 1306", title: "“Do it, there is no harm”: the rites of the 10th in any order", url: "https://sunnah.com/muslim:1306" },
  t889: { label: "Tirmidhi 889", title: "“Hajj is Arafah”", url: "https://sunnah.com/tirmidhi:889" },
  b1755: { label: "Bukhari 1755", title: "The farewell Tawaf, and its excuse for women in menses", url: "https://sunnah.com/bukhari:1755" },
};

const TYPES = [
  {
    icon: "tamattu",
    name: "Tamattuʿ",
    arabic: "التمتع",
    tag: "Most pilgrims",
    text: "Umrah first, in the months of Hajj. You leave ihram after it, then enter ihram again on the 8th for Hajj.",
    sacrifice: true,
  },
  {
    icon: "qiran",
    name: "Qiran",
    arabic: "القران",
    tag: "Umrah and Hajj joined",
    text: "One ihram for Umrah and Hajj together, kept on until the 10th. Most scholars hold that this is how the Prophet ﷺ performed his Hajj.",
    sacrifice: true,
  },
  {
    icon: "ifrad",
    name: "Ifrad",
    arabic: "الإفراد",
    tag: "Hajj alone",
    text: "Ihram for Hajj only, kept on until the 10th. There is no Umrah with it, and no sacrifice is owed.",
    sacrifice: false,
  },
];

const RANK = {
  pillar: ["Pillar", "Hajj is not valid without it"],
  wajib: ["Required", "If missed, a sacrifice makes up for it"],
  sunnah: ["Sunnah", "The Prophet's ﷺ practice"],
};

/** Rites grouped by day. `day` is the date in Dhul Hijjah, if it has one. */
const DAYS = [
  {
    title: "Arriving",
    sub: "Before the 8th",
    rites: [
      {
        icon: "ihram",
        name: "Ihram",
        arabic: "الإحرام",
        rank: "pillar",
        text: "At the miqat, make the intention for your type of Hajj and begin the Talbiyah: “Labbayk Allahumma labbayk.” Men wear two unstitched white sheets; women wear ordinary modest clothes, without a face veil or gloves. Ihram's restrictions begin.",
        sources: ["m1218"],
      },
      {
        icon: "tawaf",
        name: "Tawaf and Saʿi",
        arabic: "الطواف والسعي",
        text: "Tamattuʿ: perform Umrah, seven circuits of the Kaaba and seven walks between Safa and Marwah, then trim the hair and leave ihram. Qiran and Ifrad: make the arrival Tawaf (Tawaf al-Qudum) and stay in ihram. A Saʿi after it counts as the Saʿi of Hajj.",
        sources: ["m1218", "q2_196"],
      },
    ],
  },
  {
    day: 8,
    title: "Day of Tarwiyah",
    arabic: "يوم التروية",
    rites: [
      {
        icon: "mina",
        name: "To Mina",
        arabic: "منى",
        rank: "sunnah",
        text: "Pilgrims doing Tamattuʿ enter ihram again where they are staying. Go to Mina and pray Dhuhr, Asr, Maghrib, Isha and the next Fajr there, shortening the four-rakʿah prayers without combining them.",
        sources: ["m1218"],
      },
    ],
  },
  {
    day: 9,
    title: "Day of Arafah",
    arabic: "يوم عرفة",
    rites: [
      {
        icon: "arafah",
        name: "Standing at Arafah",
        arabic: "الوقوف بعرفة",
        rank: "pillar",
        text: "After sunrise, go to Arafah. Pray Dhuhr and Asr shortened and joined at Dhuhr time, then stand in duʿa and dhikr until sunset, inside Arafah's boundaries. This is the heart of Hajj: “Hajj is Arafah.”",
        sources: ["t889", "m1218"],
      },
      {
        icon: "muzdalifah",
        name: "The night at Muzdalifah",
        arabic: "المبيت بمزدلفة",
        rank: "wajib",
        text: "After sunset, move calmly to Muzdalifah. Pray Maghrib and Isha joined, and sleep there. Pray Fajr early, then remember Allah until the sky is bright. The weak and those caring for them may leave in the last part of the night. Pick up small pebbles here or in Mina.",
        sources: ["q2_196", "m1218"],
      },
    ],
  },
  {
    day: 10,
    title: "Day of Sacrifice",
    arabic: "يوم النحر",
    note: "Eid al-Adha. The Prophet ﷺ did these four in this order, and allowed any order to those who asked.",
    noteSource: "m1306",
    rites: [
      {
        icon: "jamarat",
        name: "Stoning Jamrat al-ʿAqabah",
        arabic: "رمي جمرة العقبة",
        rank: "wajib",
        text: "Leave Muzdalifah before sunrise for Mina. Throw seven pebbles at the large pillar, Jamrat al-ʿAqabah, saying “Allahu akbar” with each one. The Talbiyah ends here.",
        sources: ["m1297", "m1218"],
      },
      {
        icon: "hady",
        name: "The sacrifice",
        arabic: "الهدي",
        rank: "wajib",
        text: "Owed for Tamattuʿ and Qiran: a sheep or goat, or a seventh share of a camel or cow. Most pilgrims pay through the official sacrifice programme instead of slaughtering themselves. Whoever cannot afford it fasts three days during Hajj and seven at home.",
        sources: ["q2_196", "q22_27"],
      },
      {
        icon: "halq",
        name: "Shaving or trimming",
        arabic: "الحلق أو التقصير",
        rank: "wajib",
        text: "Men shave the head, which is better, or shorten the hair all over. Women cut a fingertip's length. After stoning and shaving, all of ihram's restrictions lift except marital relations.",
        sources: ["q22_27", "m1218"],
      },
      {
        icon: "tawaf",
        name: "Tawaf al-Ifadah and Saʿi",
        arabic: "طواف الإفاضة",
        rank: "pillar",
        text: "Return to Makkah for the Tawaf of Hajj, then Saʿi if you have not yet done the Saʿi of Hajj, which Tamattuʿ pilgrims always have to. After it, ihram's restrictions end completely. It may be done later, in the days of Tashriq.",
        sources: ["q22_27", "m1218"],
      },
    ],
  },
  {
    day: 11,
    until: 13,
    title: "Days of Tashriq",
    arabic: "أيام التشريق",
    rites: [
      {
        icon: "jamarat",
        name: "Stoning the three pillars",
        arabic: "رمي الجمرات",
        rank: "wajib",
        text: "Spend the nights in Mina. Each day after midday, throw seven pebbles at each pillar in order: the small, the middle, then al-ʿAqabah, with a duʿa after the first two. You may leave on the 12th if you are out of Mina before sunset; otherwise stay and stone on the 13th too.",
        sources: ["q2_196", "m1218"],
      },
    ],
  },
  {
    title: "Leaving Makkah",
    sub: "Last of all",
    rites: [
      {
        icon: "farewell",
        name: "The farewell Tawaf",
        arabic: "طواف الوداع",
        rank: "wajib",
        text: "Make a Tawaf around the Kaaba your last act in Makkah before you travel. Women in their menses are excused from it.",
        sources: ["b1755"],
      },
    ],
  },
];

const NUSUK_SITE = "https://www.nusuk.sa/";
const NUSUK_CARD = "https://haj.gov.sa/en/About-the-ministry/Ministry-initiatives/Nusuk-Card";

/** The honorific ﷺ is one wide ligature, unreadable at body size. */
const SALAWAT = "\uFDFA";

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text == null) return node;
  text.split(SALAWAT).forEach((part, i) => {
    if (i > 0) {
      const mark = document.createElement("span");
      mark.className = "salawat";
      mark.textContent = SALAWAT;
      node.append(mark);
    }
    node.append(part);
  });
  return node;
}

function iconBox(name, extra = "") {
  const box = el("div", `hajj-icon${extra}`);
  box.innerHTML = ICONS[name];
  return box;
}

function linkButton(className, text, url, title) {
  const button = el("button", className, text);
  button.type = "button";
  if (title) button.title = title;
  button.addEventListener("click", () => invoke("open_link", { url }).catch((err) => alert(err)));
  return button;
}

const sourceChip = (key) => {
  const { label, title, url } = SOURCES[key];
  return linkButton("hajj-ref", label, url, title);
};

// ---------------------------------------------------------------------------
// Dates
// ---------------------------------------------------------------------------

const DAY_MS = 86_400_000;
let umalqura;
try {
  umalqura = new Intl.DateTimeFormat("en-u-ca-islamic-umalqura", {
    day: "numeric",
    month: "numeric",
    year: "numeric",
    timeZone: "UTC",
  });
} catch {
  umalqura = null; // No calendar support: the page shows without dates.
}
const gregorian = new Intl.DateTimeFormat(undefined, { weekday: "short", day: "numeric", month: "short", timeZone: "UTC" });
const gregorianLong = new Intl.DateTimeFormat(undefined, { weekday: "long", day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });

function hijri(utcMidnight) {
  const parts = Object.fromEntries(umalqura.formatToParts(new Date(utcMidnight)).map((p) => [p.type, p.value]));
  return { day: Number(parts.day), month: Number(parts.month), year: Number(parts.year) };
}

/** Today, as a UTC midnight, from the local calendar date. */
function today(now) {
  const d = new Date(now);
  return Date.UTC(d.getFullYear(), d.getMonth(), d.getDate());
}

/** 8 Dhul Hijjah of this year's Hajj, or next year's once this one is over. */
function nextHajj(now) {
  if (!umalqura) return null;
  const start = today(now);
  for (let i = 0; i < 400; i++) {
    const at = start + i * DAY_MS;
    const h = hijri(at);
    if (h.month === 12 && h.day >= 8 && h.day <= 13) {
      return { year: h.year, eighth: at - (h.day - 8) * DAY_MS, todayIndex: i === 0 ? h.day - 8 : -1 };
    }
  }
  return null;
}

// ---------------------------------------------------------------------------
// Building
// ---------------------------------------------------------------------------

function typeCard(type) {
  const card = el("article", "hajj-type");
  const head = el("div", "hajj-type-head");
  head.append(iconBox(type.icon), el("span", "hajj-tag", type.tag));
  const titleRow = el("div", "hajj-title-row");
  titleRow.append(el("h3", "hajj-type-name", type.name), el("span", "arabic", type.arabic));
  const foot = el("div", "hajj-type-foot");
  const dot = el("span", `status-dot${type.sacrifice ? " status-dot--warm" : ""}`);
  foot.append(dot, el("span", null, type.sacrifice ? "Sacrifice owed" : "No sacrifice owed"));
  card.append(head, titleRow, el("p", "hajj-text", type.text), foot);
  return card;
}

function riteRow(rite) {
  const row = el("article", "hajj-rite");
  const body = el("div", "hajj-rite-body");
  const titleRow = el("div", "hajj-title-row");
  titleRow.append(el("h4", "hajj-rite-name", rite.name), el("span", "arabic arabic--rite", rite.arabic));
  if (rite.rank) {
    const [label, meaning] = RANK[rite.rank];
    const badge = el("span", `hajj-rank hajj-rank--${rite.rank}`, label);
    badge.title = meaning;
    titleRow.append(badge);
  }
  const refs = el("div", "hajj-refs");
  refs.append(...rite.sources.map(sourceChip));
  body.append(titleRow, el("p", "hajj-text", rite.text), refs);
  row.append(iconBox(rite.icon), body);
  return row;
}

function dayGroup(group, index) {
  const section = el("section", "hajj-day");
  section.dataset.index = String(index);
  const label = el("div", "hajj-day-label");
  if (group.day) {
    const num = el("div", "hajj-day-num", group.until ? `${group.day}–${group.until}` : String(group.day));
    label.append(num, el("div", "hajj-day-month", "Dhul Hijjah"));
  }
  label.append(el("div", "hajj-day-title", group.title));
  if (group.arabic) label.append(el("div", "arabic arabic--small", group.arabic));
  if (group.sub) label.append(el("div", "hint", group.sub));
  label.append(el("div", "hajj-day-date tabular"));

  const rites = el("div", "hajj-day-rites");
  if (group.note) {
    const note = el("p", "hajj-day-note", group.note + " ");
    note.append(sourceChip(group.noteSource));
    rites.append(note);
  }
  rites.append(...group.rites.map(riteRow));
  section.append(label, rites);
  return section;
}

function sourcesList() {
  const list = el("ul", "hajj-sources");
  for (const { label, title, url } of Object.values(SOURCES)) {
    const item = el("li");
    item.append(linkButton("hajj-source-link", label, url), el("span", "hint", title));
    list.append(item);
  }
  const item = el("li");
  item.append(
    linkButton("hajj-source-link", "Ministry of Hajj and Umrah", NUSUK_CARD),
    el("span", "hint", "The Nusuk card"),
  );
  list.append(item);
  return list;
}

/** Builds the page once; `updateHajj` fills in the dates. */
export function initHajj() {
  $("hajj-hero-icon").innerHTML = ICONS.kaaba;
  $("hajj-types").replaceChildren(...TYPES.map(typeCard));
  $("hajj-days").replaceChildren(...DAYS.map(dayGroup));

  $("hajj-ranks").replaceChildren(
    ...Object.entries(RANK).map(([key, [label, meaning]]) => {
      const item = el("span", "hajj-rank-key");
      item.append(el("span", `hajj-rank hajj-rank--${key}`, label), el("span", "hint", meaning));
      return item;
    }),
  );

  $("nusuk-icon").innerHTML = ICONS.nusuk;
  $("nusuk-links").replaceChildren(
    linkButton("btn btn--sm btn--primary", "Open nusuk.sa", NUSUK_SITE),
    linkButton("btn btn--sm btn--surface", "About the Nusuk card", NUSUK_CARD),
  );
  $("hajj-sources-icon").innerHTML = ICONS.book;
  $("hajj-sources").replaceWith(sourcesList());
  updateHajj(Date.now());
}

let shownFor;

/** Dates of the coming Hajj, and which day it is, if one is under way. */
export function updateHajj(now) {
  const key = today(now);
  if (key === shownFor) return;
  shownFor = key;

  const hajj = nextHajj(now);
  $("hajj-when").hidden = !hajj;
  document.querySelectorAll(".hajj-day").forEach((section) => {
    const group = DAYS[Number(section.dataset.index)];
    const date = section.querySelector(".hajj-day-date");
    const first = hajj && group.day ? hajj.eighth + (group.day - 8) * DAY_MS : null;
    const last = first != null && group.until ? first + (group.until - group.day) * DAY_MS : first;
    date.textContent =
      first == null ? "" : last === first ? gregorian.format(first) : `${gregorian.format(first)} – ${gregorian.format(last)}`;
    const t = today(now);
    section.classList.toggle("is-today", first != null && t >= first && t <= last);
  });
  if (!hajj) return;

  const arafah = hajj.eighth + DAY_MS;
  const days = Math.round((arafah - key) / DAY_MS);
  $("hajj-year").textContent = `Hajj ${hajj.year} AH`;
  $("hajj-arafah").textContent = gregorianLong.format(arafah);
  $("hajj-countdown").textContent =
    hajj.todayIndex >= 0
      ? `Day ${hajj.todayIndex + 1} of Hajj`
      : days === 1
        ? "Tomorrow"
        : `In ${days} days`;
}
