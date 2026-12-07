import { appInfo } from "./api";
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
