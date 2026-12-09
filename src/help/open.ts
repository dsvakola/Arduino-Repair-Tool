import { openHelpWindow } from "../api";
import { setStatus } from "../ui/statusbar";

/** Opens the Help window (or brings it forward) at a section. */
export async function openHelp(section?: string): Promise<void> {
  try {
    await openHelpWindow(section);
  } catch (e) {
    setStatus(String(e));
  }
}

/** F1 opens the Help from anywhere in this window; `section` picks where it opens. */
export function initHelpKey(section: () => string | undefined = () => undefined): void {
  document.addEventListener("keydown", (e) => {
    if (e.key === "F1") {
      e.preventDefault();
      void openHelp(section());
    }
  });
}
