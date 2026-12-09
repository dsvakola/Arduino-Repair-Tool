import { cancelAvrdude, type OtherDevice, type PortInfo, type UsbState } from "../api";
import { keptSelection, PORT_PLACEHOLDER } from "./portselect";
import { setStatus } from "./statusbar";

const OTHER_LABEL: Record<OtherDevice["kind"], string> = {
  r4MinimaBootloader: "Uno R4 Minima in bootloader mode (no COM port)",
  usbChipDfu: "USB chip in update mode (DFU), no COM port",
  driverProblem: "driver missing, no COM port",
  descriptorFailed: "USB device not recognised",
};

export function portLabel(p: PortInfo, programmerPort?: string): string {
  const base = p.boardGuess ? `${p.port} - ${p.boardGuess}` : `${p.port} - ${p.name}`;
  return p.port === programmerPort ? `${base} (programmer board)` : base;
}

export function otherLabel(o: OtherDevice): string {
  if (o.kind === "driverProblem") return `${o.name || "USB-serial chip"} - ${OTHER_LABEL[o.kind]}`;
  return OTHER_LABEL[o.kind];
}

/**
 * Fills a board selector with a "Select a COM port..." placeholder, every port and every
 * board without a port. Nothing is preselected: `keep` (the student's own earlier choice)
 * stays selected only while that board is still connected. The programmer board cannot be
 * chosen. Returns the value now selected.
 */
export function fillBoardSelect(
  sel: HTMLSelectElement,
  usb: UsbState,
  keep: string,
  programmerPort?: string,
): string {
  sel.replaceChildren(new Option(PORT_PLACEHOLDER, ""));
  for (const p of usb.ports) {
    const o = new Option(portLabel(p, programmerPort), p.port);
    o.disabled = p.port === programmerPort;
    sel.append(o);
  }
  for (const o of usb.others) sel.append(new Option(otherLabel(o), o.key));
  const keys = [
    ...usb.ports.filter((p) => p.port !== programmerPort).map((p) => p.port),
    ...usb.others.map((o) => o.key),
  ];
  sel.value = keptSelection(keep, keys);
  return sel.value;
}

export const emptyUsb = (): UsbState => ({ ports: [], others: [] });

/** Spinner, optional progress bar and an optional Cancel button for a running job. */
export function busyBox(
  text: string,
  percent: number | null,
  cancellable: boolean,
  warning?: string,
): HTMLElement {
  const box = document.createElement("div");
  box.className = "busy-box";
  const row = document.createElement("div");
  row.className = "busy";
  row.setAttribute("role", "status");
  const spin = document.createElement("span");
  spin.className = "spinner";
  spin.setAttribute("aria-hidden", "true");
  const label = document.createElement("span");
  label.textContent = text;
  row.append(spin, label);
  if (cancellable) {
    const b = document.createElement("button");
    b.type = "button";
    b.textContent = "Cancel";
    b.dataset.status = "Stop the running operation.";
    b.addEventListener("click", () => {
      b.disabled = true;
      setStatus("Cancelling...");
      void cancelAvrdude();
    });
    row.append(b);
  }
  box.append(row);
  if (percent !== null) {
    const bar = document.createElement("progress");
    bar.max = 100;
    bar.value = percent;
    box.append(bar);
  }
  if (warning) {
    const p = document.createElement("p");
    p.className = "hint";
    p.textContent = warning;
    box.append(p);
  }
  return box;
}

/** Updates the text and progress of a box made by busyBox, without re-rendering the page. */
export function updateBusyBox(box: HTMLElement, text: string, percent: number | null): void {
  const label = box.querySelector(".busy span:not(.spinner)");
  if (label) label.textContent = text;
  let bar = box.querySelector("progress");
  if (percent === null) {
    bar?.remove();
    return;
  }
  if (!bar) {
    bar = document.createElement("progress");
    bar.max = 100;
    box.querySelector(".busy")?.after(bar);
  }
  bar.value = percent;
}

export function copyText(text: string, done: string): void {
  navigator.clipboard
    .writeText(text)
    .then(() => setStatus(done))
    .catch(() => setStatus("Could not copy to the clipboard."));
}
