import { appInfo } from "./api";
import { initHelpKey, openHelp } from "./help/help";
import { initAbout } from "./ui/about";
import { initContextMenus } from "./ui/contextmenu";
import { initDiagnose } from "./ui/diagnose";
import { initWizard } from "./ui/wizard";
import { initStatusBar } from "./ui/statusbar";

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
