export interface MenuItem {
  label: string;
  action: () => void;
  disabled?: boolean;
  /** Keyboard shortcut shown at the right, for example "Ctrl+C". */
  shortcut?: string;
  /** Draws a separator line above this item. */
  separator?: boolean;
}

let open: HTMLElement | null = null;

export function closeMenu(): void {
  open?.remove();
  open = null;
}

export function showMenu(x: number, y: number, items: MenuItem[]): void {
  closeMenu();
  const menu = document.createElement("div");
  menu.className = "ctx-menu";
  menu.setAttribute("role", "menu");
  for (const item of items) {
    if (item.separator) {
      const hr = document.createElement("div");
      hr.className = "ctx-sep";
      hr.setAttribute("role", "separator");
      menu.append(hr);
    }
    const b = document.createElement("button");
    b.type = "button";
    const label = document.createElement("span");
    label.textContent = item.label;
    b.append(label);
    if (item.shortcut) {
      const key = document.createElement("span");
      key.className = "ctx-key";
      key.textContent = item.shortcut;
      b.append(key);
    }
    b.disabled = item.disabled ?? false;
    b.setAttribute("role", "menuitem");
    b.addEventListener("click", () => {
      closeMenu();
      item.action();
    });
    menu.append(b);
  }
  document.body.append(menu);
  const r = menu.getBoundingClientRect();
  menu.style.left = `${Math.max(0, Math.min(x, window.innerWidth - r.width - 4))}px`;
  menu.style.top = `${Math.max(0, Math.min(y, window.innerHeight - r.height - 4))}px`;
  open = menu;
}

export function initContextMenus(): void {
  document.addEventListener("click", closeMenu);
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") closeMenu();
  });
  window.addEventListener("blur", closeMenu);
  // Only our own menus: suppress the browser default menu everywhere else.
  document.addEventListener("contextmenu", (e) => {
    const t = e.target as HTMLElement;
    if (!t.closest("input, textarea")) e.preventDefault();
  });
}
