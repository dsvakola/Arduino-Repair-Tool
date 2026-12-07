import {
  cancelAvrdude,
  detectUsbState,
  runDiagnosis,
  type DiagReport,
  type NextAction,
  type PortInfo,
} from "../api";
import { blinkPanel } from "./blink";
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

function describePort(p: PortInfo): string {
  return p.boardGuess ? `${p.port} - ${p.boardGuess}` : `${p.port} - ${p.name}`;
}

function reportText(r: DiagReport): string {
  const d = r.diagnosis;
  const lines = [`Arduino Repair Tool - ${d.title}`, d.cause, ""];
  d.steps.forEach((s, i) => lines.push(`${i + 1}. ${s}`));
  if (r.port) lines.push("", `Port: ${describePort(r.port)}`);
  if (r.probe?.signature) lines.push(`Signature: ${r.probe.signature} ${r.probe.chip ?? ""}`.trim());
  return lines.join("\n");
}

function copy(textToCopy: string, done: string): void {
  navigator.clipboard
    .writeText(textToCopy)
    .then(() => setStatus(done))
    .catch(() => setStatus("Could not copy to the clipboard."));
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
  if (d.next === "uploadTest" && r.port && r.probe?.signature && ["1E950F", "1E9307"].includes(r.probe.signature) && r.probe.programmer && r.probe.baud) {
    card.append(
      blinkPanel({
        port: r.port.port,
        signature: r.probe.signature,
        programmer: r.probe.programmer,
        baud: r.probe.baud,
      }),
    );
  }
  if (r.probe?.signature) {
    card.append(
      text("p", `Chip signature ${r.probe.signature}${r.probe.chip ? ` (${r.probe.chip})` : ""}`, "meta"),
    );
  }
}

function fillPorts(ports: PortInfo[], keep: string): void {
  const sel = el<HTMLSelectElement>("#port");
  sel.replaceChildren(new Option("Automatic", ""));
  for (const p of ports) sel.append(new Option(describePort(p), p.port));
  sel.value = ports.some((p) => p.port === keep) ? keep : "";
}

async function refreshPorts(): Promise<void> {
  const sel = el<HTMLSelectElement>("#port");
  try {
    const usb = await detectUsbState();
    fillPorts(usb.kind === "ports" ? usb.ports : [], sel.value);
    setStatus(
      usb.kind === "ports"
        ? `${usb.ports.length} serial port(s) found.`
        : "No serial port found. Connect a board and refresh.",
    );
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
    await runDiagnosis(port, (e) => {
      if (e.event === "stage") {
        setStatus(e.text);
        el<HTMLElement>("#busy-text").textContent = e.text;
      } else if (e.event === "line") {
        log.push(e.text);
        el<HTMLElement>("#log-text").textContent = log.join("\n");
      } else {
        lastReport = e.report;
        renderReport(e.report);
        if (e.report.usb.kind === "ports") fillPorts(e.report.usb.ports, e.report.port?.port ?? "");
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
  el<HTMLButtonElement>("#cancel").addEventListener("click", () => {
    setStatus("Cancelling...");
    void cancelAvrdude();
  });
  el<HTMLElement>("#result").addEventListener("contextmenu", (e) => {
    showMenu(e.clientX, e.clientY, [
      {
        label: "Copy diagnosis",
        disabled: !lastReport,
        action: () => lastReport && copy(reportText(lastReport), "Diagnosis copied."),
      },
    ]);
  });
  el<HTMLElement>("#log").addEventListener("contextmenu", (e) => {
    showMenu(e.clientX, e.clientY, [
      { label: "Copy log", disabled: log.length === 0, action: () => copy(log.join("\n"), "Log copied.") },
    ]);
  });
  void refreshPorts();
}
