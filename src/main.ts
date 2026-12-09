import { getCurrentWindow } from "@tauri-apps/api/window";
import { appInfo, requestQuit } from "./api";
import { initHelpKey, openHelp } from "./help/open";
import { initAbout } from "./ui/about";
import { initContextMenus } from "./ui/contextmenu";
import { initDiagnose } from "./ui/diagnose";
import { initWizard } from "./ui/wizard";
import { initStatusBar, setStatus } from "./ui/statusbar";

window.addEventListener("DOMContentLoaded", async () => {
  initStatusBar();
  initContextMenus();
  initDiagnose();
  initAbout();
  // F1 opens the Help at the part that belongs to the tab on screen.
  const ispOpen = () => document.querySelector("#tab-isp")?.getAttribute("aria-selected") === "true";
  initHelpKey(() => (ispOpen() ? "how" : undefined));
  document.querySelector("#help-btn")?.addEventListener("click", () => void openHelp(ispOpen() ? "how" : undefined));
  void initWizard();
  // Closing the main window ends the program: not while a dialog is open or a board is
  // being written, and the code editor asks about unsaved changes first.
  void getCurrentWindow().onCloseRequested(async (e) => {
    if (document.querySelector("dialog[open]") || document.querySelector(".busy-box")) {
      e.preventDefault();
      setStatus("Finish or close the open dialog first.");
      return;
    }
    if (!(await requestQuit().catch(() => true))) e.preventDefault();
  });
  const tabs = [
    ["#tab-diagnose", "#view-diagnose"],
    ["#tab-isp", "#view-isp"],
  ];
  for (const [tab] of tabs) {
    document.querySelector<HTMLElement>(tab)?.addEventListener("click", () => {
      for (const [t, v] of tabs) {
        const on = t === tab;
        document.querySelector<HTMLElement>(t)?.setAttribute("aria-selected", String(on));
        const view = document.querySelector<HTMLElement>(v);
        if (view) view.hidden = !on;
      }
    });
  }
  const ver = document.querySelector<HTMLElement>("#status-ver");
  if (!ver) return;
  try {
    const info = await appInfo();
    ver.textContent = `Vidyasagar Academy | v${info.version}`;
  } catch {
    ver.textContent = "Vidyasagar Academy";
  }
});
