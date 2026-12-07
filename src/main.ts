import { appInfo } from "./api";

window.addEventListener("DOMContentLoaded", async () => {
  const ver = document.querySelector<HTMLElement>("#status-ver");
  if (!ver) return;
  try {
    const info = await appInfo();
    ver.textContent = `Vidyasagar Academy | v${info.version}`;
  } catch {
    ver.textContent = "Vidyasagar Academy";
  }
});
