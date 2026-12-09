import {
  cancelAvrdude,
  detectUsbState,
  openEditor,
  runDiagnosis,
  type EditorTarget,
  type DiagReport,
  type NextAction,
  type UsbState,
} from "../api";
import { blinkPanelFor } from "./blink";
import { copyText, fillBoardSelect, otherLabel, portLabel } from "./common";
import { showMenu } from "./contextmenu";
import { setStatus } from "./statusbar";

const NEXT_TEXT: Record<NextAction, string> = {
  none: "",
  uploadTest: "Next: upload the Blink test to confirm the board runs a program.",
  ispRepair: "Next: use the ISP repair tab to burn the bootloader.",
  changeCable: "Next: change the cable or USB port, then run the check again.",
  closeOtherPrograms: "Next: close other programs using the board, then run the check again.",
  checkWiring: "",
  replaceChip: "",
  burnBootloader: "",
  chooseBoard: "Next: choose the board in the Port list, or unplug the other boards, then run the check again.",
};

let log: string[] = [];
let lastReport: DiagReport | null = null;

function el<T extends HTMLElement>(sel: string): T {
  const e = document.querySelector<T>(sel);
  if (!e) throw new Error(`Missing element ${sel}`);
  return e;
}

function text(tag: string, content: string, cls?: string): HTMLElement {
  const e = document.createElement(tag);
  e.textContent = content;
  if (cls) e.className = cls;
  return e;
}

function reportText(r: DiagReport): string {
  const d = r.diagnosis;
  const lines = [`Arduino Repair Tool - ${d.title}`, d.cause, ""];
  d.steps.forEach((s, i) => lines.push(`${i + 1}. ${s}`));
  if (r.port) lines.push("", `Port: ${portLabel(r.port)}`);
  if (r.device) lines.push("", `Device: ${otherLabel(r.device)}`);
  if (r.probe?.signature) lines.push(`Signature: ${r.probe.signature} ${r.probe.chip ?? ""}`.trim());
  return lines.join("\n");
}

function renderReport(r: DiagReport): void {
  const card = el<HTMLElement>("#result");
  const d = r.diagnosis;
  card.hidden = false;
  card.className = `card sev-${d.severity}`;
  card.replaceChildren(text("h2", d.title), text("p", d.cause, "cause"));
  if (d.steps.length) {
    const ol = document.createElement("ol");
    for (const s of d.steps) ol.append(text("li", s));
    card.append(ol);
  }
  if (NEXT_TEXT[d.next]) card.append(text("p", NEXT_TEXT[d.next], "next"));
  const blink = blinkPanelFor(r);
  if (blink) card.append(blink);
  if (r.probe?.signature) {
    card.append(
      text("p", `Chip signature ${r.probe.signature}${r.probe.chip ? ` (${r.probe.chip})` : ""}`, "meta"),
    );
  }
}

/** The checked board as the code editor needs it. */
function editorTargetOf(r: DiagReport): EditorTarget {
  return {
    port: r.port?.port ?? null,
    signature: r.probe?.signature ?? null,
    chip: r.probe?.chip ?? null,
    programmer: r.probe?.programmer ?? null,
    baud: r.probe?.baud ?? null,
    r4Variant: r.r4?.variant ?? null,
    boardGuess: r.port?.boardGuess ?? null,
  };
}

async function openCodeEditor(): Promise<void> {
  if (!lastReport) return;
  try {
    await openEditor(editorTargetOf(lastReport));
    setStatus("Code editor opened.");
  } catch (e) {
    setStatus(String(e));
  }
}

function fillPorts(usb: UsbState, keep: string): void {
  fillBoardSelect(el<HTMLSelectElement>("#port"), usb, keep);
}

async function refreshPorts(): Promise<void> {
  const sel = el<HTMLSelectElement>("#port");
  try {
    const usb = await detectUsbState();
    fillPorts(usb, sel.value);
    const n = usb.ports.filter((p) => p.usb).length + usb.others.length;
    setStatus(n === 0 ? "No board found. Connect a board and press Refresh." : `${n} board(s) found.`);
  } catch (e) {
    setStatus(String(e));
  }
}

async function diagnose(): Promise<void> {
  const btn = el<HTMLButtonElement>("#diagnose");
  const cancel = el<HTMLButtonElement>("#cancel");
  const port = el<HTMLSelectElement>("#port").value || null;
  log = [];
  el<HTMLElement>("#log-text").textContent = "";
  el<HTMLElement>("#result").hidden = true;
  btn.disabled = true;
  cancel.hidden = false;
  el<HTMLElement>("#busy").hidden = false;
  try {
    await runDiagnosis(port, null, (e) => {
      if (e.event === "stage") {
        setStatus(e.text);
        el<HTMLElement>("#busy-text").textContent = e.text;
      } else if (e.event === "line") {
        log.push(e.text);
        el<HTMLElement>("#log-text").textContent = log.join("\n");
      } else {
        lastReport = e.report;
        renderReport(e.report);
        el<HTMLButtonElement>("#open-editor").disabled = false;
        fillPorts(e.report.usb, port ?? "");
        setStatus(`Diagnosis finished: ${e.report.diagnosis.title}`);
      }
    });
  } catch (err) {
    setStatus(String(err));
    const card = el<HTMLElement>("#result");
    card.hidden = false;
    card.className = "card sev-error";
    card.replaceChildren(text("h2", "The check could not run"), text("p", String(err), "cause"));
  } finally {
    btn.disabled = false;
    cancel.hidden = true;
    el<HTMLElement>("#busy").hidden = true;
  }
}

export function initDiagnose(): void {
  el<HTMLButtonElement>("#diagnose").addEventListener("click", () => void diagnose());
  el<HTMLButtonElement>("#refresh").addEventListener("click", () => void refreshPorts());
  el<HTMLButtonElement>("#open-editor").addEventListener("click", () => void openCodeEditor());
  el<HTMLButtonElement>("#cancel").addEventListener("click", () => {
    setStatus("Cancelling...");
    void cancelAvrdude();
  });
  el<HTMLElement>("#result").addEventListener("contextmenu", (e) => {
    showMenu(e.clientX, e.clientY, [
      {
        label: "Copy diagnosis",
        disabled: !lastReport,
        action: () => lastReport && copyText(reportText(lastReport), "Diagnosis copied."),
      },
    ]);
  });
  el<HTMLElement>("#log").addEventListener("contextmenu", (e) => {
    showMenu(e.clientX, e.clientY, [
      { label: "Copy log", disabled: log.length === 0, action: () => copyText(log.join("\n"), "Log copied.") },
    ]);
  });
  void refreshPorts();
}
