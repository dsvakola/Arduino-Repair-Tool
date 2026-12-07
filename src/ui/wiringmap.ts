import type { IspTarget, Wire } from "../api";

const NS = "http://www.w3.org/2000/svg";
const SIGNAL_NAME: Record<Wire["signal"], string> = {
  sck: "SCK",
  miso: "MISO",
  mosi: "MOSI",
  reset: "RESET",
  gnd: "GND",
  power: "5 V",
};

function svg<K extends keyof SVGElementTagNameMap>(
  tag: K,
  attrs: Record<string, string | number>,
  text?: string,
): SVGElementTagNameMap[K] {
  const e = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, String(v));
  if (text !== undefined) e.textContent = text;
  return e;
}

export function wiresFor(target: IspTarget, withPower: boolean): Wire[] {
  return withPower ? [...target.wires, target.powerWire] : target.wires;
}

/** Vector wiring map: programmer pins on the left, target pins on the right. */
export function buildWiringMap(target: IspTarget, withPower: boolean): SVGSVGElement {
  const wires = wiresFor(target, withPower);
  const rowH = 46;
  const top = 76;
  const height = top + wires.length * rowH + 14;
  const root = svg("svg", {
    viewBox: `0 0 760 ${height}`,
    class: "wiring-map",
    role: "img",
    "aria-label": `Wiring from the programmer board to the ${target.name}`,
  });
  const box = (x: number, title: string, sub: string) => {
    root.append(svg("rect", { x, y: 8, width: 200, height: height - 16, rx: 10, class: "wm-box" }));
    root.append(svg("text", { x: x + 100, y: 36, class: "wm-title", "text-anchor": "middle" }, title));
    root.append(svg("text", { x: x + 100, y: 56, class: "wm-sub", "text-anchor": "middle" }, sub));
  };
  box(20, "Programmer", "healthy board");
  box(540, "Target", target.name.replace(/ \(.*\)$/, ""));
  wires.forEach((w, i) => {
    const y = top + 18 + i * rowH;
    root.append(svg("text", { x: 40, y: y + 5, class: "wm-pin" }, w.programmerPin));
    root.append(svg("text", { x: 700, y: y + 5, class: "wm-pin", "text-anchor": "end" }, w.targetPin));
    root.append(svg("line", { x1: 220, y1: y, x2: 540, y2: y, class: `wm-wire w-${w.signal}` }));
    root.append(svg("circle", { cx: 220, cy: y, r: 6, class: `wm-dot w-${w.signal}` }));
    root.append(svg("circle", { cx: 540, cy: y, r: 6, class: `wm-dot w-${w.signal}` }));
    root.append(svg("text", { x: 380, y: y - 9, class: "wm-signal", "text-anchor": "middle" }, SIGNAL_NAME[w.signal]));
  });
  return root;
}

export function wiringText(target: IspTarget, withPower: boolean): string {
  return [
    `Wiring for ${target.name}:`,
    ...wiresFor(target, withPower).map(
      (w) => `Programmer ${w.programmerPin}  ->  Target ${w.targetPin}  (${SIGNAL_NAME[w.signal]})`,
    ),
  ].join("\n");
}
