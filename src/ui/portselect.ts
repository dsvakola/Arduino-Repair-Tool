/**
 * Port selection rules shared by every port list. Nothing is ever chosen for the student:
 * a list starts on the placeholder, and a choice survives a Refresh only while that board
 * is still connected. Kept free of the DOM so it can be checked with Node.
 */

export const PORT_PLACEHOLDER = "Select a COM port...";
export const CHOOSE_PORT = "Choose a COM port first.";

/** The value to show after the list is filled again: the student's own choice, if still present. */
export function keptSelection(chosen: string, present: readonly string[]): string {
  return chosen !== "" && present.includes(chosen) ? chosen : "";
}

export interface DiagnoseControls {
  /** Diagnose may run. */
  diagnose: boolean;
  /** "Write & Upload Code" may open, for the board that was checked. */
  editor: boolean;
}

/**
 * What the Diagnose tab allows. `checked` is the port the last finished check ran on
 * (null when there is none), so the editor is only offered for the port that is shown.
 */
export function diagnoseControls(selected: string, busy: boolean, checked: string | null): DiagnoseControls {
  const chosen = selected !== "";
  return {
    diagnose: chosen && !busy,
    editor: chosen && !busy && checked === selected,
  };
}

/** Whether a finished check still belongs to the current selection; a stale one must be cleared. */
export function resultStillValid(selected: string, checked: string | null): boolean {
  return checked !== null && checked === selected;
}

/** The ports and port-less boards in a detection result, sorted, for comparing two results. */
export function portKeys(usb: { ports: readonly { port: string }[]; others: readonly { key: string }[] }): string[] {
  return [...usb.ports.map((p) => p.port), ...usb.others.map((o) => o.key)].sort();
}

/** Whether two results from portKeys hold the same boards. */
export function samePorts(a: readonly string[], b: readonly string[]): boolean {
  return a.length === b.length && a.every((k, i) => k === b[i]);
}

export interface PortChange {
  /** The value to select now: the student's choice while present, else the placeholder. */
  selected: string;
  /** The choice that was dropped because its board was unplugged, or null. */
  lost: string | null;
}

/** What happens to the selection when the connected boards change. Nothing is ever chosen. */
export function afterPortChange(selected: string, present: readonly string[]): PortChange {
  const kept = keptSelection(selected, present);
  return { selected: kept, lost: selected !== "" && kept === "" ? selected : null };
}

/** Status-bar text for a selected board that was unplugged. */
export function lostMessage(key: string): string {
  return `${key.startsWith("usb:") ? "The selected board" : key} is not connected any more. ${CHOOSE_PORT}`;
}

/** Whether the editor's board is still connected (a board without a port cannot be checked here). */
export function editorPortPresent(port: string | null, present: readonly string[]): boolean {
  if (port === null || port === "") return true;
  return present.some((k) => k.toUpperCase() === port.toUpperCase());
}
