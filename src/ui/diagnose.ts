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
import { openHelp } from "../help/help";
import { showMenu } from "./contextmenu";
import { CHOOSE_PORT, diagnoseControls, lostMessage } from "./portselect";
import { watchPorts } from "./portwatch";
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
};

const DIAGNOSE_HINT = "Check the USB connection and ask the board's bootloader.";
const EDITOR_HINT = "Write a sketch, verify it and upload it to the board that was checked.";
const EDITOR_NEEDS_CHECK = "Run Diagnose board for this port first.";

let log: string[] = [];
let lastReport: DiagReport | null = null;
/** The selection the result and log on screen belong to (null when nothing is shown). */
let shownFor: string | null = null;
let busy = false;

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

const selectedPort = (): string => el<HTMLSelectElement>("#port").value;

/** Enables Diagnose and "Write & Upload Code" only for a port the student chose. */
function updateControls(): void {
  const selected = selectedPort();
  const c = diagnoseControls(selected, busy, lastReport ? shownFor : null);
  const diag = el<HTMLButtonElement>("#diagnose");
  const editor = el<HTMLButtonElement>("#open-editor");
  diag.disabled = !c.diagnose;
  editor.disabled = !c.editor;
  const diagHint = selected === "" ? CHOOSE_PORT : DIAGNOSE_HINT;
  const editorHint = selected === "" ? CHOOSE_PORT : c.editor ? EDITOR_HINT : EDITOR_NEEDS_CHECK;
  diag.title = selected === "" ? CHOOSE_PORT : "";
  diag.dataset.status = diagHint;
  editor.title = c.editor ? "" : editorHint;
  editor.dataset.status = editorHint;
  el<HTMLSelectElement>("#port").disabled = busy;
  el<HTMLButtonElement>("#refresh").disabled = busy;
}

/** Removes the result and log, so a check is never shown against another port. */
function clearResult(): void {
  lastReport = null;
  shownFor = null;
  log = [];
  el<HTMLElement>("#log-text").textContent = "";
  const card = el<HTMLElement>("#result");
  card.hidden = true;
  card.replaceChildren();
}

/** Clears a result that no longer belongs to the selected port, then updates the buttons. */
function syncSelection(): void {
  if (shownFor !== null && shownFor !== selectedPort()) clearResult();
  updateControls();
}

async function openCodeEditor(): Promise<void> {
  if (!lastReport || shownFor !== selectedPort() || busy) return;
  try {
    await openEditor(editorTargetOf(lastReport));
    setStatus("Code editor opened.");
  } catch (e) {
    setStatus(String(e));
  }
}

function fillPorts(usb: UsbState, keep: string): string {
  return fillBoardSelect(el<HTMLSelectElement>("#port"), usb, keep);
}

/** A job runs from this tab (a check, or a Blink upload in the result card). */
const jobRunning = (): boolean => busy || el<HTMLElement>("#result").querySelector(".busy-box") !== null;

let syncKnown: (applied: UsbState) => void = () => {};

/** Shows a new set of boards: nothing is chosen, and a board that went is deselected and its result cleared. */
function applyPorts(usb: UsbState): void {
  const before = selectedPort();
  const now = fillPorts(usb, before);
  syncSelection();
  syncKnown(usb);
  const n = usb.ports.filter((p) => p.usb).length + usb.others.length;
  if (before !== "" && now === "") {
    setStatus(lostMessage(before));
  } else if (n === 0) {
    setStatus("No board found. Connect a board with a USB cable.");
  } else {
    setStatus(now === "" ? `${n} board(s) found. ${CHOOSE_PORT}` : `${n} board(s) found.`);
  }
}

async function refreshPorts(): Promise<void> {
  if (busy) return;
  if (jobRunning()) {
    setStatus("Wait for the upload to finish, then press Refresh.");
    return;
  }
  try {
    applyPorts(await detectUsbState());
  } catch (e) {
    syncSelection();
    setStatus(String(e));
  }
}

async function diagnose(): Promise<void> {
  const port = selectedPort();
  if (port === "" || busy) {
    setStatus(CHOOSE_PORT);
    return;
  }
  const cancel = el<HTMLButtonElement>("#cancel");
  clearResult();
  shownFor = port;
  busy = true;
  updateControls();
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
        fillPorts(e.report.usb, port);
        syncKnown(e.report.usb);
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
    busy = false;
    cancel.hidden = true;
    el<HTMLElement>("#busy").hidden = true;
    syncSelection();
  }
}

export function initDiagnose(): void {
  el<HTMLButtonElement>("#diagnose").addEventListener("click", () => void diagnose());
  el<HTMLButtonElement>("#refresh").addEventListener("click", () => void refreshPorts());
  const portSel = el<HTMLSelectElement>("#port");
  portSel.addEventListener("change", () => {
    // A Blink upload from the result card is still running: keep its board selected.
    if (shownFor !== null && el<HTMLElement>("#result").querySelector(".busy-box")) {
      portSel.value = shownFor;
      setStatus("Wait for the upload to finish before choosing another port.");
      return;
    }
    syncSelection();
    const label = portSel.selectedOptions[0]?.textContent ?? "";
    setStatus(portSel.value === "" ? CHOOSE_PORT : `${label} selected. Press Diagnose board.`);
  });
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
      { label: "Help: what this result means", separator: true, action: () => void openHelp("results") },
    ]);
  });
  el<HTMLElement>("#log").addEventListener("contextmenu", (e) => {
    showMenu(e.clientX, e.clientY, [
      { label: "Copy log", disabled: log.length === 0, action: () => copyText(log.join("\n"), "Log copied.") },
    ]);
  });
  // Boards plugged in or pulled out show up by themselves, without Refresh.
  syncKnown = watchPorts(applyPorts, jobRunning);
  void refreshPorts();
}
