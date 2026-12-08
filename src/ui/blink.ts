import {
  openBackupsFolder,
  runBlink,
  runBlinkR4,
  type DiagReport,
  type RepairEvent,
  type RepairResult,
} from "../api";
import { busyBox, copyText, updateBusyBox } from "./common";
import { showMenu } from "./contextmenu";
import { setStatus } from "./statusbar";

export interface BlinkTarget {
  port: string;
  signature: string;
  programmer: string;
  baud: number;
}

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  cls?: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

export function resultCard(r: RepairResult): HTMLElement {
  const card = el("section", `card sev-${r.success ? "ok" : "error"}`);
  card.append(el("h2", undefined, r.title), el("p", "cause", r.message));
  if (r.steps.length) {
    const ol = el("ol");
    for (const s of r.steps) ol.append(el("li", undefined, s));
    card.append(ol);
  }
  if (r.backupPath) {
    const path = r.backupPath;
    const meta = el("p", "meta", `Backup of the previous contents saved to: ${path} `);
    const open = el("button", "link", "Open backups folder");
    open.type = "button";
    open.dataset.status = "Show the saved backups in Explorer.";
    open.addEventListener("click", () => void openBackupsFolder().catch((e) => setStatus(String(e))));
    meta.append(open);
    meta.dataset.status = "Right-click to copy the backup path.";
    meta.addEventListener("contextmenu", (e) =>
      showMenu(e.clientX, e.clientY, [
        { label: "Copy backup path", action: () => copyText(path, "Backup path copied.") },
        { label: "Open backups folder", action: () => void openBackupsFolder() },
      ]),
    );
    card.append(meta);
  }
  return card;
}

/** Blink rates offered, in ms, with their labels. Must match BLINK_RATES in repair.rs. */
const BLINK_RATES: [number, string][] = [
  [100, "Fast: 100 ms on, 100 ms off"],
  [1000, "Normal: 1 second on, 1 second off"],
  [5000, "Slow: 5 seconds on, 5 seconds off"],
];

const rateText = (ms: number): string => BLINK_RATES.find(([m]) => m === ms)?.[1] ?? `${ms} ms`;

/** The Blink panel that fits a diagnosis report, or null when none applies. */
export function blinkPanelFor(r: DiagReport): HTMLElement | null {
  if (r.diagnosis.next !== "uploadTest") return null;
  if (r.r4?.bootloaderMode) {
    const variant = r.r4.variant;
    const port = r.port?.port ?? null;
    if (variant === "wifi" && !port) return null;
    const where = port ? `the Uno R4 at ${port}` : "the Uno R4";
    return repairPanel(
      `This replaces the program on ${where}. The Uno R4 cannot save a backup of its program first.`,
      false,
      (on, _backup, rate) => runBlinkR4(variant, port, rate, on),
    );
  }
  const p = r.probe;
  if (r.port && p?.blinkSupported && p.signature && p.programmer && p.baud) {
    return blinkPanel({ port: r.port.port, signature: p.signature, programmer: p.programmer, baud: p.baud });
  }
  return null;
}

/** Panel with an "Upload Blink test" button, a confirmation and the result. */
export function blinkPanel(t: BlinkTarget): HTMLElement {
  return repairPanel(
    `This replaces the program on the board at ${t.port}.`,
    true,
    (on, backup, rate) => runBlink(t.port, t.signature, t.programmer, t.baud, rate, backup, on),
  );
}

function repairPanel(
  warning: string,
  canBackup: boolean,
  start: (on: (e: RepairEvent) => void, backup: boolean, rate: number) => Promise<void>,
): HTMLElement {
  const box = el("div", "blink-panel");
  const area = el("div");
  box.append(area);
  let backup = true;
  let rate = 1000;
  const showStart = () => {
    const rates = el("fieldset", "rates");
    rates.append(el("legend", undefined, "Blink rate of the LED on pin 13"));
    for (const [ms, text] of BLINK_RATES) {
      const rb = el("input");
      rb.type = "radio";
      rb.name = "blink-rate";
      rb.checked = ms === rate;
      rb.addEventListener("change", () => {
        rate = ms;
        setStatus(`Blink rate: ${text}.`);
      });
      const label = el("label", "choice");
      label.append(rb, el("span", undefined, text));
      label.dataset.status = `The LED will be on for ${ms} ms, then off for ${ms} ms.`;
      rates.append(label);
    }
    const b = el("button", "primary", "Upload Blink test");
    b.type = "button";
    b.dataset.status = "Make the LED on pin 13 blink to prove the board runs a program.";
    b.addEventListener("click", showConfirm);
    area.replaceChildren(rates, b);
  };
  const showConfirm = () => {
    const card = el("div", "card sev-warning");
    card.append(el("p", undefined, warning));
    card.append(el("p", undefined, `Blink rate: ${rateText(rate)}.`));
    if (canBackup) {
      const cb = el("input");
      cb.type = "checkbox";
      cb.checked = backup;
      cb.addEventListener("change", () => (backup = cb.checked));
      const label = el("label", "choice");
      label.append(cb, el("span", undefined, "Save a backup of the current program first (recommended)"));
      label.dataset.status = "The old program is saved in the backups folder before anything is written.";
      card.append(label);
    }
    const bar = el("div", "toolbar");
    const yes = el("button", "primary", "Yes, upload Blink");
    yes.type = "button";
    yes.addEventListener("click", () => void run());
    const no = el("button", undefined, "Cancel");
    no.type = "button";
    no.addEventListener("click", showStart);
    bar.append(yes, no);
    card.append(bar);
    area.replaceChildren(card);
  };
  const run = async () => {
    let stageText = "Working...";
    const busy = busyBox(stageText, null, true, "Do not unplug the board until this finishes.");
    area.replaceChildren(busy);
    let result: RepairResult | null = null;
    try {
      await start((e) => {
        if (e.event === "stage") {
          stageText = e.text;
          updateBusyBox(busy, stageText, null);
          setStatus(e.text);
        } else if (e.event === "progress") {
          updateBusyBox(busy, `${stageText} ${e.task} ${e.percent}%`, e.percent);
        } else if (e.event === "done") {
          result = e.result;
        }
      }, backup, rate);
    } catch (err) {
      setStatus(String(err));
      area.replaceChildren(el("p", "msg", String(err)));
      const retry = el("button", undefined, "Try again");
      retry.type = "button";
      retry.addEventListener("click", showStart);
      area.append(retry);
      return;
    }
    if (result) {
      const r: RepairResult = result;
      setStatus(r.title);
      area.replaceChildren(resultCard(r));
      const again = el("button", undefined, r.success ? "Upload again at another rate" : "Try again");
      again.type = "button";
      again.addEventListener("click", showStart);
      area.append(again);
    }
  };
  showStart();
  return box;
}
