import { appInfo } from "./api";
import { initContextMenus } from "./ui/contextmenu";
import { initDiagnose } from "./ui/diagnose";
import { initStatusBar } from "./ui/statusbar";

window.addEventListener("DOMContentLoaded", async () => {
  initStatusBar();
  initContextMenus();
  initDiagnose();
  const ver = document.querySelector<HTMLElement>("#status-ver");
  if (!ver) return;
  try {
    const info = await appInfo();
    ver.textContent = `Vidyasagar Academy | v${info.version}`;
  } catch {
    ver.textContent = "Vidyasagar Academy";
  }
});
