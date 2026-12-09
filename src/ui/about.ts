import appIconUrl from "../assets/app-icon.svg";
import logoUrl from "../assets/logo.png";
import { TRADEMARKS } from "./legal";
import { appInfo, getNotice, openLink } from "../api";
import { setStatus } from "./statusbar";

const WEBSITE = "https://vsa.edu.in/software/";
const EMAIL = "softinquiry@vsa.edu.in";

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  cls?: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

/** Developed by: two lines, as on the Vidyasagar Academy software pages. */
function developers(): HTMLElement {
  const p = el("p", "about-dev");
  p.append(
    el("strong", undefined, "Developed by: "),
    document.createTextNode("Prof. Dattaraj S. Vidyasagar"),
    el("br"),
    document.createTextNode("& Prof. Yash D. Vidyasagar, for Vidyasagar Academy"),
  );
  return p;
}

function linkButton(label: string, url: string): HTMLButtonElement {
  const b = el("button", "link", label);
  b.type = "button";
  b.dataset.status = `Open ${url}`;
  b.addEventListener("click", () => void openLink(url).catch(() => setStatus("Could not open the link.")));
  return b;
}

async function build(): Promise<HTMLDialogElement> {
  const info = await appInfo().catch(() => ({ name: "Arduino Repair Tool", version: "" }));
  const dlg = el("dialog", "about");
  dlg.setAttribute("aria-labelledby", "about-title");

  const logo = el("img", "about-logo");
  logo.src = logoUrl;
  logo.alt = "Vidyasagar Academy logo";
  logo.width = 96;
  logo.height = 96;

  const title = el("h2", "app-title about-title");
  title.id = "about-title";
  const icon = el("img");
  icon.src = appIconUrl;
  icon.alt = "";
  title.append(icon, "Arduino Repair Tool");

  const links = el("div", "about-links");
  const row = (label: string, link: HTMLElement): HTMLElement => {
    const p = el("p");
    p.append(el("strong", undefined, `${label}: `), link);
    return p;
  };
  links.append(row("Website", linkButton("vsa.edu.in/software", WEBSITE)), row("Email", linkButton(EMAIL, `mailto:${EMAIL}`)));

  const notice = el("details", "log");
  notice.append(el("summary", undefined, "Third-party notices"));
  const pre = el("pre");
  notice.append(pre);
  notice.addEventListener("toggle", () => {
    if (notice.open && !pre.textContent) void getNotice().then((t) => (pre.textContent = t));
  });

  const close = el("button", "primary", "Close");
  close.type = "button";
  close.addEventListener("click", () => dlg.close());

  dlg.append(
    logo,
    title,
    el("p", "about-version", info.version ? `Version ${info.version}` : ""),
    el("p", undefined, "Diagnoses and repairs Arduino boards: checks the USB connection and the bootloader, burns a new bootloader through a healthy Uno R3 used as an ISP programmer, uploads a Blink test, and writes and uploads your own sketches."),
    developers(),
    links,
    el("p", "about-legal", TRADEMARKS),
    notice,
    close,
  );
  dlg.addEventListener("click", (e) => {
    if (e.target === dlg) dlg.close();
  });
  document.body.append(dlg);
  return dlg;
}

export function initAbout(): void {
  const btn = document.querySelector<HTMLButtonElement>("#about-btn");
  let dlg: HTMLDialogElement | null = null;
  btn?.addEventListener("click", async () => {
    dlg ??= await build();
    dlg.showModal();
  });
}
