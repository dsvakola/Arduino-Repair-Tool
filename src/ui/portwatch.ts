import { detectUsbState, type UsbState } from "../api";
import { portKeys, samePorts } from "./portselect";

/**
 * Watches for boards being plugged in or pulled out, so nobody has to press Refresh.
 * Asks the back end (which enumerates on a background thread) every `ms` while the window
 * is visible, and at once when the window gets the focus. `onChange` runs only when the set
 * of boards changed and the caller is not busy (a check or an upload is running).
 * Returns a function that records a result the caller already applied (after a Refresh).
 */
export function watchPorts(
  onChange: (usb: UsbState) => void,
  paused: () => boolean,
  ms = 1500,
  /** Also call onChange with the first result (to check a state that was already wrong). */
  fireFirst = false,
): (applied: UsbState) => void {
  let last: string[] | null = null;
  let inflight = false;
  const tick = async (): Promise<void> => {
    if (inflight || document.hidden || paused()) return;
    inflight = true;
    try {
      const usb = await detectUsbState();
      const keys = portKeys(usb);
      if (paused()) return; // A job started meanwhile: look again later.
      if (last === null || !samePorts(last, keys)) {
        const first = last === null;
        last = keys;
        if (!first || fireFirst) onChange(usb);
      }
    } catch {
      // Detection failed this time; the next tick tries again.
    } finally {
      inflight = false;
    }
  };
  window.setInterval(() => void tick(), ms);
  window.addEventListener("focus", () => void tick());
  document.addEventListener("visibilitychange", () => void tick());
  return (applied) => {
    last = portKeys(applied);
  };
}
