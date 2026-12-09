import { listen } from "@tauri-apps/api/event";
import { appInfo, helpSection, listIspTargets, type IspTarget } from "../api";
import appIconUrl from "../assets/app-icon.svg";
import { OPEN_SOURCE, TRADEMARKS } from "../ui/legal";
import { initContextMenus } from "../ui/contextmenu";
import { initStatusBar, setStatus } from "../ui/statusbar";
import { buildWiringMap } from "../ui/wiringmap";
import { SECTIONS, type HelpSection } from "./content";
import { WIRE_INFO, wireRows } from "./wires";

/**
 * The Help window (help.html): a window of its own beside the main window, with a bookmark
 * list on the left, the text on the right, search, previous/next and keyboard navigation.
 * Nothing is loaded from outside the app.
 */

let dlg: HTMLElement | null = null;
let current = SECTIONS[0].id;

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls?: string, text?: string): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

const secEl = (id: string): HTMLElement | null => dlg?.querySelector<HTMLElement>(`#help-${CSS.escape(id)}`) ?? null;
const navLink = (id: string): HTMLAnchorElement | null =>
  dlg?.querySelector<HTMLAnchorElement>(`.help-nav a[data-id="${CSS.escape(id)}"]`) ?? null;

function setCurrent(id: string): void {
  if (!dlg) return;
  current = id;
  for (const a of dlg.querySelectorAll<HTMLAnchorElement>(".help-nav a")) {
    const on = a.dataset.id === id;
    a.classList.toggle("on", on);
    if (on) a.setAttribute("aria-current", "true");
    else a.removeAttribute("aria-current");
  }
  navLink(id)?.scrollIntoView({ block: "nearest" });
  const i = SECTIONS.findIndex((s) => s.id === id);
  dlg.querySelector<HTMLButtonElement>(".help-prev")!.disabled = i <= 0;
  dlg.querySelector<HTMLButtonElement>(".help-next")!.disabled = i >= SECTIONS.length - 1;
}

function goTo(id: string): void {
  const sec = secEl(id);
  if (!sec) return;
  sec.scrollIntoView({ block: "start" });
  setCurrent(id);
  setStatus(`Help: ${SECTIONS.find((s) => s.id === id)?.title ?? ""}`);
}

function step(delta: number): void {
  const i = SECTIONS.findIndex((s) => s.id === current);
  const next = SECTIONS[i + delta];
  if (next) goTo(next.id);
}

/** Highlights the section at the top of the text while scrolling. */
function trackScroll(main: HTMLElement): void {
  let pending = false;
  main.addEventListener("scroll", () => {
    if (pending) return;
    pending = true;
    requestAnimationFrame(() => {
      pending = false;
      const top = main.getBoundingClientRect().top + 24;
      let id = SECTIONS[0].id;
      for (const s of SECTIONS) {
        const e = secEl(s.id);
        if (e && e.getBoundingClientRect().top <= top) id = s.id;
      }
      // At the very end, the last short sections cannot reach the top: show the last one.
      if (main.scrollTop + main.clientHeight >= main.scrollHeight - 2) id = SECTIONS[SECTIONS.length - 1].id;
      if (id !== current) setCurrent(id);
    });
  });
}

// ---------------------------------------------------------------- pictures and tables

function enlarge(t: IspTarget): void {
  const big = el("dialog", "wiring-big");
  const close = el("button", "primary", "Close");
  close.type = "button";
  close.addEventListener("click", () => big.close());
  const bar = el("div", "wiring-big-bar");
  bar.append(el("span", "hint", `Wiring for the ${t.name}. Press Esc to close.`), close);
  big.append(buildWiringMap(t), bar);
  big.addEventListener("close", () => big.remove());
  big.addEventListener("click", (e) => {
    if (e.target === big) big.close();
  });
  document.body.append(big);
  big.showModal();
}

function diagram(t: IspTarget): HTMLElement {
  const box = el("div", "map-box help-map");
  box.append(buildWiringMap(t));
  box.title = "Click to enlarge";
  box.dataset.status = "Wiring diagram. Click to enlarge it.";
  box.tabIndex = 0;
  box.setAttribute("role", "button");
  box.setAttribute("aria-label", `Enlarge the wiring diagram for the ${t.name}`);
  box.addEventListener("click", () => enlarge(t));
  box.addEventListener("keydown", (e) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      enlarge(t);
    }
  });
  return box;
}

function wireTable(t: IspTarget): HTMLElement {
  const table = el("table", "help-table help-wires");
  const head = el("tr");
  for (const h of ["Colour", "Healthy Uno pin", "Faulty board pin", "Signal", "What it does"])
    head.append(el("th", undefined, h));
  table.append(el("thead"));
  table.tHead!.append(head);
  const body = el("tbody");
  for (const r of wireRows(t.wires)) {
    const tr = el("tr");
    const c = el("td");
    c.append(el("span", `swatch sw-${r.signal}`), ` ${r.colour}`);
    tr.append(c, el("td", undefined, r.programmerPin), el("td", undefined, r.targetPin), el("td", undefined, WIRE_INFO[r.signal].short), el("td", undefined, r.purpose));
    body.append(tr);
  }
  table.append(body);
  const wrap = el("div", "help-table-wrap");
  wrap.append(table);
  return wrap;
}

/**
 * The six repair steps as numbered cards. Plain HTML boxes, so every label wraps inside
 * its card at any window size and scaling; the grid reflows to fewer columns when narrow.
 */
function repairFlow(): HTMLElement {
  const steps: [string, string][] = [
    ["Diagnose", "the faulty board"],
    ["Load the ISP programmer", "ArduinoISP on the healthy Uno R3"],
    ["Wire the boards", "five wires, no 5V wire"],
    ["Test the connection", "read the chip signature"],
    ["Burn the bootloader", "back up the chip first"],
    ["Blink test", "a fast blink means success"],
  ];
  const list = el("ol", "help-flow");
  list.setAttribute("aria-label", "The six steps of a repair");
  steps.forEach(([title, sub], i) => {
    const li = el("li", i === 4 ? "hf-write" : undefined);
    li.append(el("span", "hf-num", String(i + 1)), el("strong", "hf-title", title), el("span", "hf-sub", sub));
    list.append(li);
  });
  const wrap = el("div", "help-flow-wrap");
  wrap.append(list);
  return wrap;
}

/**
 * Elements whose content is wider than their box (text running out of a block), apart from
 * boxes meant to scroll. Empty when the Help fits. Used by the layout check.
 */
export function overflowing(root: ParentNode): HTMLElement[] {
  // Scroll boxes are meant to scroll; a step card's arrow sits outside it on purpose.
  const skip = ".help-main, .help-nav, .help-table-wrap, .map-box, .help-flow > li";
  const out = [...root.querySelectorAll<HTMLElement>("*")].filter(
    (e) =>
      e instanceof HTMLElement &&
      !e.matches(skip) &&
      !e.closest("svg") &&
      e.clientWidth > 0 &&
      (e.scrollWidth > e.clientWidth + 1 || (e.matches("button, input, .help-flow > li > *") && e.scrollHeight > e.clientHeight + 1)),
  );
  // A button whose label wrapped onto a second line.
  for (const b of root.querySelectorAll<HTMLElement>("button")) {
    const line = parseFloat(getComputedStyle(b).lineHeight) || 20;
    if (b.clientWidth > 0 && b.scrollHeight > line * 1.6 + 16) out.push(b);
  }
  // Text of a step card must stay inside its card.
  for (const card of root.querySelectorAll<HTMLElement>(".help-flow > li")) {
    const box = card.getBoundingClientRect();
    for (const c of card.children) {
      const r = c.getBoundingClientRect();
      if (r.left < box.left || r.right > box.right + 0.5 || r.bottom > box.bottom + 0.5) out.push(c as HTMLElement);
    }
  }
  return out;
}

// ---------------------------------------------------------------- building

function sectionNode(s: HelpSection, targets: Map<string, IspTarget>): HTMLElement {
  const sec = el("section", `help-sec${s.sub ? " help-subsec" : ""}`);
  sec.id = `help-${s.id}`;
  sec.append(el(s.sub ? "h4" : "h3", "help-h", s.title));
  const body = el("div");
  body.innerHTML = s.html; // static text written for this program, see content.ts
  for (const box of body.querySelectorAll<HTMLElement>("[data-wiring]")) {
    const t = targets.get(box.dataset.wiring ?? "");
    box.replaceWith(t ? diagram(t) : el("p", "warn", "This diagram could not be loaded."));
  }
  for (const box of body.querySelectorAll<HTMLElement>("[data-wire-table]")) {
    const t = targets.get(box.dataset.wireTable ?? "");
    box.replaceWith(t ? wireTable(t) : el("p", "warn", "This table could not be loaded."));
  }
  for (const box of body.querySelectorAll<HTMLElement>("[data-repair-flow]")) box.replaceWith(repairFlow());
  for (const t of body.querySelectorAll<HTMLTableElement>(":scope > table")) {
    const wrap = el("div", "help-table-wrap");
    t.replaceWith(wrap);
    wrap.append(t);
  }
  sec.append(...body.childNodes);
  return sec;
}

function filter(q: string): void {
  if (!dlg) return;
  const query = q.trim().toLowerCase();
  let shown = 0;
  for (const s of SECTIONS) {
    const li = navLink(s.id)?.parentElement;
    if (!li) continue;
    const hit = !query || s.title.toLowerCase().includes(query) || (secEl(s.id)?.textContent ?? "").toLowerCase().includes(query);
    li.hidden = !hit;
    if (hit) shown++;
  }
  const none = dlg.querySelector<HTMLElement>(".help-none")!;
  none.hidden = shown > 0;
  setStatus(query ? `${shown} Help section(s) match "${q.trim()}". Press Enter to open the first.` : "Ready");
}

function firstVisible(): string | null {
  for (const s of SECTIONS) if (navLink(s.id)?.parentElement?.hidden === false) return s.id;
  return null;
}

function moveFocus(from: HTMLAnchorElement, delta: number): void {
  const links = [...dlg!.querySelectorAll<HTMLAnchorElement>(".help-nav li:not([hidden]) a")];
  const i = links.indexOf(from);
  const to = links[Math.max(0, Math.min(links.length - 1, i + delta))];
  to?.focus();
}

async function build(): Promise<HTMLElement> {
  const targets = new Map<string, IspTarget>();
  try {
    for (const t of await listIspTargets()) targets.set(t.id, t);
  } catch {
    // The diagrams then show a short note instead.
  }
  const d = el("div", "help-page");

  const head = el("div", "help-head");
  const title = el("h2", "app-title");
  const icon = el("img");
  icon.src = appIconUrl;
  icon.alt = "";
  title.append(icon, "Help");
  const search = el("input", "help-search");
  search.type = "search";
  search.placeholder = "Search Help (Ctrl+F)";
  search.setAttribute("aria-label", "Search Help");
  search.dataset.status = "Type a word to find it in the Help. Press Enter to open the first match.";
  const btn = (cls: string, text: string, tip: string): HTMLButtonElement => {
    const b = el("button", cls, text);
    b.type = "button";
    b.title = tip;
    b.dataset.status = tip;
    return b;
  };
  const prev = btn("help-prev", "< Previous", "Previous section (Alt+Left)");
  const next = btn("help-next", "Next >", "Next section (Alt+Right)");
  head.append(title, search, prev, next);

  const nav = el("nav", "help-nav");
  nav.setAttribute("aria-label", "Help contents");
  const list = el("ul");
  for (const s of SECTIONS) {
    const li = el("li", s.sub ? "sub" : undefined);
    const a = el("a", undefined, s.title);
    a.href = `#${s.id}`;
    a.dataset.id = s.id;
    li.append(a);
    list.append(li);
  }
  nav.append(list, el("p", "help-none hint", "No section matches."));
  nav.querySelector<HTMLElement>(".help-none")!.hidden = true;

  const main = el("article", "help-main");
  main.tabIndex = 0;
  for (const s of SECTIONS) main.append(sectionNode(s, targets));
  const legal = el("footer", "help-legal");
  legal.append(el("p", undefined, TRADEMARKS), el("p", undefined, OPEN_SOURCE.replace("listed under Third-party notices", "listed under Third-party notices in the About box")));
  main.append(legal);

  const body = el("div", "help-body");
  body.append(nav, main);
  d.append(head, body);

  // Links inside the text and in the bookmark list jump to the section.
  d.addEventListener("click", (e) => {
    const a = (e.target as HTMLElement).closest<HTMLAnchorElement>('a[href^="#"]');
    if (!a) return;
    e.preventDefault();
    goTo(a.getAttribute("href")!.slice(1));
  });
  nav.addEventListener("keydown", (e) => {
    const a = (e.target as HTMLElement).closest<HTMLAnchorElement>("a");
    if (!a) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      moveFocus(a, e.key === "ArrowDown" ? 1 : -1);
    }
  });
  search.addEventListener("input", () => filter(search.value));
  search.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      const id = firstVisible();
      if (id) goTo(id);
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      nav.querySelector<HTMLAnchorElement>("li:not([hidden]) a")?.focus();
    }
  });
  d.addEventListener("keydown", (e) => {
    if (e.altKey && e.key === "ArrowLeft") {
      e.preventDefault();
      step(-1);
    } else if (e.altKey && e.key === "ArrowRight") {
      e.preventDefault();
      step(1);
    } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
      e.preventDefault();
      search.focus();
      search.select();
    }
  });
  prev.addEventListener("click", () => step(-1));
  next.addEventListener("click", () => step(1));
  trackScroll(main);
  document.querySelector("#help-root")!.replaceWith(d);
  return d;
}

/** Builds the Help window and opens it at the section it was asked for. */
export async function initHelpPage(): Promise<void> {
  initStatusBar();
  initContextMenus();
  dlg = await build();
  const want = await helpSection().catch(() => null);
  goTo(want && SECTIONS.some((s) => s.id === want) ? want : SECTIONS[0].id);
  dlg.querySelector<HTMLElement>(".help-main")?.focus();
  // Help asked for again from another window: jump to that section.
  void listen<string>("help-section", (e) => {
    if (SECTIONS.some((s) => s.id === e.payload)) goTo(e.payload);
  });
  const ver = document.querySelector<HTMLElement>("#status-ver");
  appInfo()
    .then((i) => ver && (ver.textContent = `Vidyasagar Academy | v${i.version}`))
    .catch(() => undefined);
  if (import.meta.env.DEV) {
    // Development builds report any text that runs out of its box (see overflowing()).
    const check = () => {
      const bad = overflowing(dlg!);
      if (bad.length) console.warn(`Help layout: ${bad.length} box(es) overflow at ${innerWidth}px`, bad);
    };
    requestAnimationFrame(check);
    addEventListener("resize", () => requestAnimationFrame(check));
  }
}

window.addEventListener("DOMContentLoaded", () => void initHelpPage());
