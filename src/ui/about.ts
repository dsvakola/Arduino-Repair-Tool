import appIconUrl from "../assets/app-icon.svg";
import logoUrl from "../assets/logo.png";
import { OPEN_SOURCE, TRADEMARKS } from "./legal";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { aboutFit, appInfo, getNotice, openAbout, openLink } from "../api";
import { initContextMenus } from "./contextmenu";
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

async function build(): Promise<HTMLElement> {
  const info = await appInfo().catch(() => ({ name: "Arduino Repair Tool", version: "" }));
  const dlg = el("main", "about");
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

  const notice = el("details", "log about-notice");
  notice.append(el("summary", undefined, "Third-party notices and source code"), el("p", "about-legal", OPEN_SOURCE));
  const pre = el("pre");
  notice.append(pre);
  notice.addEventListener("toggle", () => {
    if (notice.open && !pre.textContent) void getNotice().then((t) => ((pre.textContent = t), fit()));
    else fit();
  });

  const close = el("button", "primary", "Close");
  close.type = "button";
  close.addEventListener("click", () => void getCurrentWindow().close());

  // One column, as in the earlier About box; the body text is the same small size as
  // the trademark notice so the window stays compact.
  dlg.append(
    logo,
    title,
    el("p", "about-version", info.version ? `Version ${info.version}` : ""),
    el("p", "about-desc", "Diagnoses and repairs Arduino boards: checks the USB connection and the bootloader, burns a new bootloader through a healthy Uno R3 used as an ISP programmer, uploads a Blink test, and writes and uploads your own sketches."),
    developers(),
    links,
    el("p", "about-legal", TRADEMARKS),
    notice,
    close,
  );
  document.body.append(dlg);
  close.focus({ preventScroll: true });
  return dlg;
}

/**
 * Sizes the About window to its content: grows (or shrinks) the window by the difference
 * between the page and the visible area, and checks again after the resize. The Rust side
 * keeps it on the screen and centred; if the screen is too small the page scrolls.
 */
function fit(tries = 3): void {
  requestAnimationFrame(() => {
    const main = document.querySelector<HTMLElement>("main.about");
    if (!main) return;
    const content = Math.ceil(main.getBoundingClientRect().height);
    if ((content <= innerHeight && content + 8 >= innerHeight) || tries <= 0) return;
    aboutFit(content + 4, innerHeight)
      .then(() => setTimeout(() => fit(tries - 1), 120))
      .catch((e) => main.append(el("p", "about-legal", String(e))));
  });
}

/** The About button of the main window: About opens as a modal window over it. */
export function initAbout(): void {
  document.querySelector<HTMLButtonElement>("#about-btn")?.addEventListener("click", () => {
    openAbout().catch((e) => setStatus(String(e)));
  });
}

/** about.html: the About window itself. Esc or Close closes it. */
export async function initAboutPage(): Promise<void> {
  initContextMenus();
  await build();
  // Fit once the logo has its size, and again if the text size changes (display scaling).
  const logo = document.querySelector<HTMLImageElement>(".about-logo");
  if (logo && !logo.complete) logo.addEventListener("load", () => fit(), { once: true });
  fit();
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") void getCurrentWindow().close();
  });
}
