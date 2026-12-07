const DEFAULT_MESSAGE = "Ready";

let msgEl: HTMLElement | null = null;
let sticky = DEFAULT_MESSAGE;

export function initStatusBar(): void {
  msgEl = document.querySelector<HTMLElement>("#status-msg");
  // Hovering anything with data-status shows its hint, like a desktop application.
  document.addEventListener("mouseover", (e) => {
    const el = (e.target as HTMLElement).closest<HTMLElement>("[data-status]");
    if (el && msgEl) msgEl.textContent = el.dataset.status ?? sticky;
  });
  document.addEventListener("mouseout", (e) => {
    if ((e.target as HTMLElement).closest("[data-status]") && msgEl) msgEl.textContent = sticky;
  });
}

/** Sets the message that stays until replaced. */
export function setStatus(text: string): void {
  sticky = text || DEFAULT_MESSAGE;
  if (msgEl) msgEl.textContent = sticky;
}
