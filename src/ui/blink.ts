import { runBlink, runBlinkR4, type DiagReport, type RepairEvent, type RepairResult } from "../api";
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
  if (r.backupPath) card.append(el("p", "meta", `Backup of the previous contents saved to: ${r.backupPath}`));
  return card;
}

/** The Blink panel that fits a diagnosis report, or null when none applies. */
export function blinkPanelFor(r: DiagReport): HTMLElement | null {
  if (r.diagnosis.next !== "uploadTest" || !r.port) return null;
  if (r.r4?.bootloaderMode) {
    return repairPanel(
      `This replaces the program on the Uno R4 at ${r.port.port}. The R4 cannot save a backup of its program first.`,
      (on) => runBlinkR4(r.r4?.variant ?? "minima", r.port?.port ?? null, on),
    );
  }
  const p = r.probe;
  if (p?.blinkSupported && p.signature && p.programmer && p.baud) {
    return blinkPanel({ port: r.port.port, signature: p.signature, programmer: p.programmer, baud: p.baud });
  }
  return null;
}

/** Panel with an "Upload Blink test" button, a confirmation and the result. */
export function blinkPanel(t: BlinkTarget): HTMLElement {
  return repairPanel(
    `This replaces the program on the board at ${t.port}. A backup of the current contents is saved first.`,
    (on) => runBlink(t.port, t.signature, t.programmer, t.baud, true, on),
  );
}

function repairPanel(
  warning: string,
  start: (on: (e: RepairEvent) => void) => Promise<void>,
): HTMLElement {
  const box = el("div", "blink-panel");
  const area = el("div");
  box.append(area);

  const showStart = () => {
    const b = el("button", "primary", "Upload Blink test");
    b.type = "button";
    b.dataset.status = "Make the LED on pin 13 blink to prove the board runs a program.";
    b.addEventListener("click", showConfirm);
    area.replaceChildren(b);
  };

  const showConfirm = () => {
    const card = el("div", "card sev-warning");
    card.append(el("p", undefined, warning));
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
    const busy = el("div", "busy");
    const text = el("span", undefined, "Working...");
    busy.append(el("span", "spinner"), text);
    area.replaceChildren(busy);
    let result: RepairResult | null = null;
    try {
      await start((e) => {
        if (e.event === "stage") {
          text.textContent = e.text;
          setStatus(e.text);
        } else if (e.event === "done") {
          result = e.result;
        }
      });
    } catch (err) {
      setStatus(String(err));
      area.replaceChildren(el("p", "msg", String(err)));
      return;
    }
    if (result) {
      const r: RepairResult = result;
      setStatus(r.title);
      area.replaceChildren(resultCard(r));
      if (!r.success) {
        const retry = el("button", undefined, "Try again");
        retry.type = "button";
        retry.addEventListener("click", showStart);
        area.append(retry);
      }
    }
  };

  showStart();
  return box;
}
