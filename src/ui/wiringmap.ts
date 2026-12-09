import type { IspTarget, Wire } from "../api";
import { buildArt, type Art, type Board, type Pin, type Pt } from "./wiringart";

const NS = "http://www.w3.org/2000/svg";
const SIGNAL_NAME: Record<Wire["signal"], string> = {
  sck: "SCK",
  miso: "MISO",
  mosi: "MOSI",
  reset: "RESET",
  gnd: "GND",
};

type Attrs = Record<string, string | number>;

function svg<K extends keyof SVGElementTagNameMap>(tag: K, attrs: Attrs, text?: string): SVGElementTagNameMap[K] {
  const e = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, String(v));
  if (text !== undefined) e.textContent = text;
  return e;
}

function g(attrs: Attrs = {}): SVGGElement {
  return svg("g", attrs);
}

const rect = (x: number, y: number, w: number, h: number, cls: string, rx = 0) =>
  svg("rect", { x, y, width: w, height: h, rx, class: cls });
const circle = (cx: number, cy: number, r: number, cls: string) => svg("circle", { cx, cy, r, class: cls });
const text = (x: number, y: number, s: string, cls: string, anchor = "middle", rotate = 0) =>
  svg("text", { x, y, class: cls, "text-anchor": anchor, "dominant-baseline": "central", ...(rotate ? { transform: `rotate(${rotate} ${x} ${y})` } : {}) }, s);

// ---------------------------------------------------------------- board parts

function header(parent: SVGGElement, pins: Pin[], ox: number, oy: number): void {
  for (const p of pins) {
    parent.append(rect(p.x - ox - 1.27, p.y - oy - 1.27, 2.54, 2.54, "wa-hdr"));
    parent.append(rect(p.x - ox - 0.55, p.y - oy - 0.55, 1.1, 1.1, "wa-hole"));
  }
}

function dip(parent: SVGGElement, x: number, y: number, w: number, h: number, legs: number): void {
  for (let i = 0; i < legs; i++) {
    const ly = y + 1.4 + i * 2.54;
    parent.append(rect(x - 1, ly - 0.35, 1, 0.7, "wa-leg"), rect(x + w, ly - 0.35, 1, 0.7, "wa-leg"));
  }
  parent.append(rect(x, y, w, h, "wa-chip", 0.4));
  parent.append(svg("path", { d: `M${x + w / 2 - 1},${y} a1,1 0 0 0 2,0`, class: "wa-notch" }));
}

function qfp(parent: SVGGElement, cx: number, cy: number, size: number, angle: number): void {
  const q = g({ transform: `rotate(${angle} ${cx} ${cy})` });
  q.append(rect(cx - size / 2 - 0.6, cy - size / 2 - 0.6, size + 1.2, size + 1.2, "wa-legs"));
  q.append(rect(cx - size / 2, cy - size / 2, size, size, "wa-chip", 0.3));
  q.append(circle(cx - size / 2 + 1, cy - size / 2 + 1, 0.35, "wa-dot"));
  parent.append(q);
}

function cap(parent: SVGGElement, cx: number, cy: number, r: number): void {
  parent.append(circle(cx, cy, r, "wa-cap"));
  parent.append(svg("path", { d: `M${cx},${cy - r} a${r},${r} 0 0 0 0,${2 * r} z`, class: "wa-capside" }));
}

function icsp(parent: SVGGElement, x: number, y: number, cols: number, rows: number): void {
  parent.append(rect(x, y, cols * 2.54, rows * 2.54, "wa-hdr"));
  for (let c = 0; c < cols; c++) {
    for (let r = 0; r < rows; r++) parent.append(rect(x + 0.82 + c * 2.54, y + 0.82 + r * 2.54, 0.9, 0.9, "wa-pinmetal"));
  }
}

function led(parent: SVGGElement, x: number, y: number, w: number, h: number, label: string, lx: number, ly: number, rot = 0): void {
  parent.append(rect(x, y, w, h, "wa-led", 0.2));
  if (label) parent.append(text(lx, ly, label, "wa-silk", "middle", rot));
}

function resetButton(parent: SVGGElement, x: number, y: number, s: number): void {
  parent.append(rect(x, y, s, s, "wa-btnbase", 0.5));
  parent.append(circle(x + s / 2, y + s / 2, s * 0.3, "wa-btn"));
}

function hole(parent: SVGGElement, cx: number, cy: number): void {
  parent.append(circle(cx, cy, 1.6, "wa-mount"));
}

function drawUno(b: Board): SVGGElement {
  const smd = b.kind === "uno-smd";
  const el = g({ transform: `translate(${b.x} ${b.y})` });
  el.append(
    svg("path", {
      d: `M1.5,0 H51.84 a1.5,1.5 0 0 1 1.5,1.5 V64.5 L50.3,${b.h} H3 L0,65.6 V1.5 a1.5,1.5 0 0 1 1.5,-1.5 z`,
      class: "wa-pcb",
    }),
  );
  // power jack, USB-B socket, regulator, capacitors
  el.append(rect(3.3, -1.8, 9, 14.3, "wa-jack", 0.6), rect(4.6, -1.8, 6.4, 5.5, "wa-jackin", 0.4));
  el.append(rect(31.8, -6.35, 12, 16, "wa-metal", 0.5), rect(33.8, -6.35, 8, 4.4, "wa-metalin", 0.3));
  for (let i = 0; i < 3; i++) el.append(rect(15.6 + i * 2, 5.4, 0.9, 2.2, "wa-pinmetal"));
  el.append(rect(15, 7.5, 6.2, 4.2, "wa-chip", 0.3));
  cap(el, 8.2, 20.5, 2.7);
  cap(el, 8.2, 27.2, 2.7);
  hole(el, 50.6, 13.6);
  hole(el, 5.4, 14.2);
  hole(el, 45.72, 66.04);
  hole(el, 17.0, 65.6);
  resetButton(el, 46.6, 1.8, 5.2);
  el.append(text(44.7, 4.5, "RESET", "wa-silk", "middle", 90));
  // USB chip, ICSP2, LEDs
  qfp(el, 31.4, 19.6, 4.4, 0);
  icsp(el, 40.0, 16.4, 2, 3);
  el.append(text(38.4, 20.2, "ICSP2", "wa-silk", "middle", 90));
  led(el, 34.0, 30.4, 1.3, 2.2, "RX", 34.65, 27.6, 90);
  led(el, 36.4, 30.4, 1.3, 2.2, "TX", 37.05, 27.6, 90);
  led(el, 40.2, 30.4, 1.3, 2.2, "L", 40.85, 28.3, 90);
  led(el, 37.4, 57.6, 1.3, 2.2, "ON", 39.9, 58.7, 90);
  // main chip
  if (smd) {
    qfp(el, 20, 40, 7, 45);
  } else {
    dip(el, 14.2, 27, 7.6, 35.6, 14);
  }
  icsp(el, 24.2, 62.9, 3, 2);
  el.append(text(28, 61.6, "ICSP", "wa-silk"));
  // logo and header captions
  el.append(rect(35.5, 38.5, 9.4, 17, "wa-logo", 4.7));
  el.append(text(40.2, 47, "UNO", "wa-logotext", "middle", 90));
  el.append(text(32.6, 47, smd ? "SMD" : "R3", "wa-silk", "middle", 90));
  el.append(text(45.7, 51, "DIGITAL", "wa-silk", "middle", 90));
  el.append(text(11.2, 36, "POWER", "wa-silk", "middle", 90));
  el.append(text(11.2, 56, "ANALOG IN", "wa-silk", "middle", 90));
  header(el, b.pins, b.x, b.y);
  return el;
}

function drawMega(b: Board): SVGGElement {
  const el = g({ transform: `translate(${b.x} ${b.y})` });
  el.append(rect(0, 0, b.w, b.h, "wa-pcb", 1.5));
  el.append(rect(89.1, 3.3, 14.3, 9, "wa-jack", 0.6), rect(97.9, 4.6, 5.5, 6.4, "wa-jackin", 0.4));
  el.append(rect(92.1, 31.8, 15.85, 12, "wa-metal", 0.5), rect(103.55, 33.8, 4.4, 8, "wa-metalin", 0.3));
  for (let i = 0; i < 3; i++) el.append(rect(86.6, 16.2 + i * 2, 2.2, 0.9, "wa-pinmetal"));
  el.append(rect(82.6, 15.6, 4.2, 6.2, "wa-chip", 0.3));
  cap(el, 77.5, 16.5, 2.5);
  cap(el, 77.5, 23, 2.5);
  hole(el, 87.6, 50.8);
  hole(el, 86.4, 2.6);
  hole(el, 35.6, 45.7);
  hole(el, 35.6, 17.8);
  resetButton(el, 91.6, 46.2, 5);
  el.append(text(89.6, 48.7, "RESET", "wa-silk", "middle", 90));
  qfp(el, 84, 37.6, 4.2, 0);
  icsp(el, 81.4, 25.6, 3, 2);
  el.append(text(85.2, 31.4, "ICSP2", "wa-silk"));
  led(el, 74.2, 39.5, 2.2, 1.3, "L", 72.8, 40.15);
  led(el, 74.2, 42, 2.2, 1.3, "TX", 72.4, 42.65);
  led(el, 74.2, 44.5, 2.2, 1.3, "RX", 72.4, 45.15);
  led(el, 23.6, 29.6, 2.2, 1.3, "ON", 24.7, 32.2);
  qfp(el, 52, 24.5, 12, 45);
  icsp(el, 12.2, 23.4, 2, 3);
  el.append(text(13.9, 32.2, "ICSP", "wa-silk"));
  el.append(rect(13.4, 35.8, 20, 6, "wa-logo", 3));
  el.append(text(23.4, 38.8, "MEGA 2560", "wa-logotext", "middle"));
  el.lastElementChild?.setAttribute("style", "font-size: 3.1px");
  el.append(text(66, 9.9, "POWER", "wa-silk"));
  el.append(text(30, 9.9, "ANALOG IN", "wa-silk"));
  el.append(rect(3.81, 4.44, 5.08, 45.72, "wa-hdr"));
  header(el, b.pins, b.x, b.y);
  return el;
}

function drawNano(b: Board): SVGGElement {
  const el = g({ transform: `translate(${b.x} ${b.y}) scale(${b.scale})` });
  el.append(rect(0, 0, b.w / b.scale, b.h / b.scale, "wa-pcb", 0.8));
  el.append(rect(39.8, 5.9, 5.9, 6, "wa-metal", 0.4), rect(43.7, 7.4, 2, 3, "wa-metalin", 0.2));
  qfp(el, 25.4, 8.9, 5.6, 45);
  resetButton(el, 14.4, 6.6, 4.6);
  led(el, 33.4, 4.6, 1.6, 1, "", 0, 0);
  led(el, 33.4, 12.2, 1.6, 1, "", 0, 0);
  for (const p of b.pins) {
    const x = (p.x - b.x) / b.scale;
    const y = (p.y - b.y) / b.scale;
    el.append(circle(x, y, 1.0, "wa-pad"), circle(x, y, 0.5, "wa-hole"));
  }
  return el;
}

/** White silk-screen pin names, drawn over the wires with a board-coloured backing. */
function pinLabels(b: Board): SVGGElement {
  const el = g();
  const size = b.kind === "nano" ? 1.4 * b.scale : 1.55;
  for (const p of b.pins) {
    if (!p.label) continue;
    const w = p.label.length * size * 0.62 + 0.5;
    const gap = b.kind === "nano" ? 1.45 * b.scale : 1.6;
    let x = p.x;
    let y = p.y;
    let rot = 0;
    let anchor = "middle";
    if (p.side === "l") {
      x -= gap;
      anchor = "end";
    } else if (p.side === "r") {
      x += gap;
      anchor = "start";
    } else {
      // rows: text reads upward, starting next to the pin
      rot = -90;
      y += p.side === "b" ? gap : -gap;
      anchor = p.side === "b" ? "end" : "start";
    }
    const back =
      rot === 0
        ? rect(anchor === "end" ? x - w : x - 0.25, y - size * 0.62, w, size * 1.24, "wa-silkback")
        : rect(x - size * 0.62, anchor === "end" ? y - 0.25 : y - w, size * 1.24, w, "wa-silkback");
    el.append(back, svg("text", { x, y, class: "wa-pinlbl", "font-size": size, "text-anchor": anchor, "dominant-baseline": "central", ...(rot ? { transform: `rotate(${rot} ${x} ${y})` } : {}) }, p.label));
  }
  return el;
}

function drawBoard(b: Board): SVGGElement {
  if (b.kind === "mega") return drawMega(b);
  if (b.kind === "nano") return drawNano(b);
  return drawUno(b);
}

// ---------------------------------------------------------------- cables and titles

interface CableEnd {
  path: Pt[];
  plug: Pt;
  dir: -1 | 1;
}

/** USB plug in the board, then the cable out to a USB-A plug at the edge of the picture. */
function cable(b: Board, dir: -1 | 1, reach: number): { el: SVGGElement; end: CableEnd } {
  const el = g();
  let path: Pt[];
  if (b.usb === "up") {
    const cx = b.x + 37.8;
    el.append(rect(cx - 4.5, b.y - 13.6, 9, 7.6, "wa-plug", 0.8));
    const turnY = b.y - 17.5;
    const endX = dir < 0 ? b.x - reach : b.x + b.w + reach;
    path = [{ x: cx, y: b.y - 13.6 }, { x: cx, y: turnY + 3 }, { x: cx + dir * 3, y: turnY }, { x: endX, y: turnY }];
  } else {
    const mega = b.kind === "mega";
    const usbRight = mega ? b.x + 107.95 : b.x + 45.7 * b.scale;
    const cy = mega ? b.y + 37.8 : b.y + 8.9 * b.scale;
    const plugLen = mega ? 7.6 : 7;
    const plugH = mega ? 9 : 8;
    el.append(rect(usbRight, cy - plugH / 2, plugLen, plugH, "wa-plug", 0.8));
    path = [{ x: usbRight + plugLen, y: cy }, { x: b.x + b.w + reach, y: cy }];
  }
  el.append(svg("polyline", { points: path.map((p) => `${p.x},${p.y}`).join(" "), class: "wa-cable" }));
  const end = path[path.length - 1];
  // USB-A plug: moulded body, then the metal shell pointing away from the board
  const bx = dir < 0 ? end.x - 10 : end.x;
  el.append(rect(bx, end.y - 3, 10, 6, "wa-plug", 1));
  const mx = dir < 0 ? bx - 6 : bx + 10;
  el.append(rect(mx, end.y - 2.3, 6, 4.6, "wa-metal", 0.3));
  el.append(text(dir < 0 ? bx - 1 : bx + 11, end.y + 5.6, "to PC USB port", "wa-note"));
  return { el, end: { path, plug: end, dir } };
}

function titles(b: Board, title: string, sub: string): SVGGElement {
  const el = g();
  const cx = b.x + b.w / 2;
  const top = b.usb === "up" ? b.y - 31 : b.y - 13;
  el.append(text(cx, top, title, "wa-title"), text(cx, top + 5.4, sub, "wa-sub"));
  return el;
}

function wireEl(points: Pt[], signal: string): SVGGElement {
  const el = g({ class: `wa-wire w-${signal}` });
  const pts = points.map((p) => `${p.x},${p.y}`).join(" ");
  el.append(svg("polyline", { points: pts, class: "wa-under" }), svg("polyline", { points: pts, class: "wa-core" }));
  for (const p of [points[0], points[points.length - 1]]) el.append(circle(p.x, p.y, 0.8, "wa-end"));
  return el;
}

function artSvg(art: Art, target: IspTarget): SVGSVGElement {
  const { healthy: h, faulty: f } = art;
  const left = cable(h, -1, 18);
  const right = cable(f, 1, 16);
  const minX = left.end.plug.x - 10 - 6 - 6;
  const maxX = right.end.plug.x + 10 + 6 + 6;
  const minY = Math.min(h.y - 31, f.usb === "up" ? f.y - 31 : f.y - 13) - 5;
  const maxY = Math.max(h.y + h.h, f.y + f.h) + 3;
  const root = svg("svg", {
    viewBox: `${minX} ${minY} ${maxX - minX} ${maxY - minY}`,
    class: "wiring-art",
    role: "img",
    "aria-label": `Wiring diagram: healthy Arduino Uno R3 on the left wired to the faulty ${target.name} on the right`,
  });
  root.append(drawBoard(h), drawBoard(f), left.el, right.el);
  for (const w of art.wires) root.append(wireEl(w.points, w.signal));
  root.append(pinLabels(h), pinLabels(f));
  root.append(titles(h, "Healthy Board (Programmer)", "Arduino Uno R3 with ArduinoISP"), titles(f, "Faulty Board", target.name));
  return root;
}

// ---------------------------------------------------------------- simple fallback

/** Vector wiring map for a board without an illustrated diagram. Never a power wire. */
function simpleMap(target: IspTarget): SVGSVGElement {
  const wires = target.wires;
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
  box(20, "Healthy Board", "Uno R3 programmer");
  box(540, "Faulty Board", target.name.replace(/ \(.*\)$/, ""));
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

/** Illustrated wiring diagram for the target board (a simple map for an unknown board). */
export function buildWiringMap(target: IspTarget): SVGSVGElement {
  const art = buildArt(target.id, target.wires);
  return art ? artSvg(art, target) : simpleMap(target);
}

export function signalName(s: Wire["signal"]): string {
  return SIGNAL_NAME[s];
}

export function wiringText(target: IspTarget): string {
  return [
    `Wiring for ${target.name}:`,
    ...target.wires.map(
      (w) => `Healthy board ${w.programmerPin}  ->  Faulty board ${w.targetPin}  (${SIGNAL_NAME[w.signal]})`,
    ),
    "No 5V, 3.3V or VIN wire. Each board is powered by its own USB cable.",
  ].join("\n");
}
