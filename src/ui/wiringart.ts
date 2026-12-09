// Geometry of the ISP wiring diagrams: board outlines, header pins and wire routes, in
// millimetres. Pure data with no DOM, so `pnpm test:editor` can check it with node.
// Wire end points always come from the wire list in isp.rs (copied in isp-wires.json and
// checked by a Rust test), so the picture and the wiring table can never disagree.

export interface Pt {
  x: number;
  y: number;
}
/** Side of the pin its silk-screen label is printed on. */
export type Side = "l" | "r" | "t" | "b";
export interface Pin {
  /** Lookup key, unique on the board ("13", "GND", "RESET"). */
  name: string;
  label: string;
  x: number;
  y: number;
  side: Side;
}
export type BoardKind = "uno-r3" | "uno-smd" | "mega" | "nano";
export interface Board {
  kind: BoardKind;
  x: number;
  y: number;
  w: number;
  h: number;
  /** Drawing scale: the small Nano is drawn larger than life so its pin names can be read. */
  scale: number;
  /** Absolute positions. */
  pins: Pin[];
  /** Direction the USB cable leaves the board. */
  usb: "up" | "right";
}
export interface WireSpec {
  signal: string;
  programmerPin: string;
  targetPin: string;
}
export interface WireRoute extends WireSpec {
  points: Pt[];
}
export interface Art {
  healthy: Board;
  faulty: Board;
  wires: WireRoute[];
}

export const PITCH = 2.54;
export const UNO_W = 53.34;
export const UNO_H = 68.58;
export const MEGA_W = 101.6;
export const MEGA_H = 53.34;
export const NANO_W = 43.2;
export const NANO_H = 17.8;
export const NANO_SCALE = 1.5;

type PinName = string | [name: string, label: string];

function line(x0: number, y0: number, dx: number, dy: number, names: PinName[], side: Side): Pin[] {
  return names.map((n, i) => {
    const [name, label] = typeof n === "string" ? [n, n] : n;
    return { name, label, x: x0 + dx * i, y: y0 + dy * i, side };
  });
}

/** Uno R3 standing upright: USB at the top, digital header on the right, power header on the left. */
function unoPins(resetName: string): Pin[] {
  return [
    ...line(50.8, 17.53, 0, PITCH, ["SCL", "SDA", "AREF", "GND", "13", "12", ["11", "~11"], ["10", "~10"], ["9", "~9"], "8"], "l"),
    ...line(50.8, 44.45, 0, PITCH, ["7", ["6", "~6"], ["5", "~5"], "4", ["3", "~3"], "2", ["1", "TX 1"], ["0", "RX 0"]], "l"),
    ...line(2.54, 26.67, 0, PITCH, [["NC", ""], "IOREF", resetName, "3V3", "5V", ["GND_P1", "GND"], ["GND_P2", "GND"], "VIN"], "r"),
    ...line(2.54, 49.53, 0, PITCH, ["A0", "A1", "A2", "A3", "A4", "A5"], "r"),
  ];
}

/** Mega 2560 lying on its side, USB on the right: the 2x18 header is at the left end. */
function megaPins(): Pin[] {
  const inner: PinName[] = [];
  const outer: PinName[] = [];
  for (let i = 0; i < 18; i++) {
    if (i === 0) {
      inner.push(["5V_I", "5V"]);
      outer.push(["5V_O", "5V"]);
    } else if (i === 17) {
      inner.push(["GND_I", "GND"]);
      outer.push("GND");
    } else {
      inner.push(String(20 + 2 * i));
      outer.push(String(21 + 2 * i));
    }
  }
  const digital: PinName[] = ["SCL", "SDA", "AREF", ["GND_D", "GND"], "13", "12", "11", "10", "9", "8"];
  return [
    ...line(74.93, 2.54, -PITCH, 0, [["NC", ""], "IOREF", "RESET", "3V3", "5V", ["GND_P1", "GND"], ["GND_P2", "GND"], "VIN"], "b"),
    ...line(52.07, 2.54, -PITCH, 0, ["A0", "A1", "A2", "A3", "A4", "A5", "A6", "A7"], "b"),
    ...line(29.21, 2.54, -PITCH, 0, ["A8", "A9", "A10", "A11", "A12", "A13", "A14", "A15"], "b"),
    ...line(84.07, 50.8, -PITCH, 0, digital, "t"),
    ...line(57.15, 50.8, -PITCH, 0, ["7", "6", "5", "4", "3", "2", ["1", "TX0 1"], ["0", "RX0 0"]], "t"),
    ...line(35.31, 50.8, -PITCH, 0, ["14", "15", "16", "17", "18", "19", "20", "21"], "t"),
    ...line(7.62, 48.89, 0, -PITCH, inner, "r"),
    ...line(5.08, 48.89, 0, -PITCH, outer, "l"),
  ];
}

/** Nano lying on its side, USB on the right. */
function nanoPins(): Pin[] {
  const top: PinName[] = [["13", "D13"], "3V3", "REF", "A0", "A1", "A2", "A3", "A4", "A5", "A6", "A7", "5V", ["RST_2", "RST"], "GND", "VIN"];
  const bottom: PinName[] = [["12", "D12"], ["11", "D11"], ["10", "D10"], ["9", "D9"], ["8", "D8"], ["7", "D7"], ["6", "D6"], ["5", "D5"], ["4", "D4"], ["3", "D3"], ["2", "D2"], ["GND_2", "GND"], "RST", ["0", "RX0"], ["1", "TX1"]];
  return [...line(38.12, 1.27, -PITCH, 0, top, "b"), ...line(38.12, 16.51, -PITCH, 0, bottom, "t")];
}

function board(kind: BoardKind, x: number, y: number): Board {
  const scale = kind === "nano" ? NANO_SCALE : 1;
  const [w, h, local, usb]: [number, number, Pin[], "up" | "right"] =
    kind === "mega"
      ? [MEGA_W, MEGA_H, megaPins(), "right"]
      : kind === "nano"
        ? [NANO_W, NANO_H, nanoPins(), "right"]
        : [UNO_W, UNO_H, unoPins(kind === "uno-smd" ? "RES" : "RESET"), "up"];
  return {
    kind,
    x,
    y,
    w: w * scale,
    h: h * scale,
    scale,
    usb,
    pins: local.map((p) => ({ ...p, x: p.x * scale + x, y: p.y * scale + y })),
  };
}

/** "D52 (SCK)" -> "52", "D13" -> "13", "RESET" -> "RESET". */
export function pinKey(label: string): string {
  const s = label.replace(/\s*\(.*\)\s*$/, "").trim().toUpperCase();
  return /^D\d+$/.test(s) ? s.slice(1) : s;
}

export function findPin(b: Board, label: string): Pin | undefined {
  const key = pinKey(label);
  return b.pins.find((p) => p.name === key);
}

const FAULTY_KIND: Record<string, BoardKind> = {
  "uno-r3": "uno-r3",
  "uno-smd": "uno-smd",
  nano: "nano",
  mega: "mega",
};

/** Where the faulty board sits: right of the programmer and a little lower. */
const FAULTY_AT: Record<BoardKind, Pt> = {
  "uno-r3": { x: UNO_W + 6, y: 12 },
  "uno-smd": { x: UNO_W + 6, y: 12 },
  mega: { x: UNO_W + 14, y: 22 },
  nano: { x: UNO_W + 16, y: 20.5 },
};

/**
 * Route of one wire, from the programmer pin `a` to the target pin `b`. Uno targets use
 * straight parallel wires over the board (as on Professor's drawing). Mega and Nano wires
 * pass between the header pins in separate lanes so no wire crosses another.
 */
function route(f: Board, signal: string, a: Pt, b: Pt): Pt[] {
  const fx = f.x;
  const fy = f.y;
  if (f.kind === "mega") {
    switch (signal) {
      case "sck":
        return [a, { x: fx - 2, y: b.y - PITCH / 2 }, { x: b.x - PITCH, y: b.y - PITCH / 2 }, b];
      case "miso":
        return [a, { x: fx - 2, y: b.y - PITCH / 2 }, { x: b.x - PITCH, y: b.y - PITCH / 2 }, b];
      case "mosi":
        return [a, { x: fx - 2, y: b.y }, b];
      case "reset":
        return [a, { x: fx - 2, y: fy + 14.6 }, { x: fx + 22, y: fy + 14.6 }, { x: b.x, y: fy + 11 }, b];
      default:
        return [a, b];
    }
  }
  if (f.kind === "nano") {
    const lane: Record<string, number> = { sck: 6.1, miso: 7.75, mosi: 9.4, reset: 11.05 };
    if (signal in lane) {
      const y = fy + lane[signal] * f.scale;
      return [a, { x: fx - 2, y }, { x: b.x, y }, b];
    }
    return [a, { x: b.x, y: fy - 3 }, b];
  }
  return [a, b];
}

/** The diagram for an ISP target, or null for a board this version cannot draw. */
export function buildArt(targetId: string, wires: WireSpec[]): Art | null {
  const kind = FAULTY_KIND[targetId];
  if (!kind) return null;
  const healthy = board("uno-r3", 0, 0);
  const at = FAULTY_AT[kind];
  const faulty = board(kind, at.x, at.y);
  const routes: WireRoute[] = [];
  for (const w of wires) {
    const a = findPin(healthy, w.programmerPin);
    const b = findPin(faulty, w.targetPin);
    if (!a || !b) return null;
    routes.push({ ...w, points: route(faulty, w.signal, { x: a.x, y: a.y }, { x: b.x, y: b.y }) });
  }
  return { healthy, faulty, wires: routes };
}

// ---- Checks used by the tests: no crossing wires and no wire over a pin it does not use ----

function segDist(p: Pt, a: Pt, b: Pt): number {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const len2 = dx * dx + dy * dy;
  const t = len2 === 0 ? 0 : Math.max(0, Math.min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / len2));
  return Math.hypot(p.x - (a.x + t * dx), p.y - (a.y + t * dy));
}

function cross(o: Pt, a: Pt, b: Pt): number {
  return (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
}

function segsIntersect(a: Pt, b: Pt, c: Pt, d: Pt): boolean {
  const d1 = cross(c, d, a);
  const d2 = cross(c, d, b);
  const d3 = cross(a, b, c);
  const d4 = cross(a, b, d);
  return d1 * d2 < 0 && d3 * d4 < 0;
}

function segSegDist(a: Pt, b: Pt, c: Pt, d: Pt): number {
  if (segsIntersect(a, b, c, d)) return 0;
  return Math.min(segDist(a, c, d), segDist(b, c, d), segDist(c, a, b), segDist(d, a, b));
}

/** Smallest gap between the centre lines of two wires, in mm. */
export function wireGap(p: Pt[], q: Pt[]): number {
  let best = Infinity;
  for (let i = 1; i < p.length; i++) {
    for (let j = 1; j < q.length; j++) best = Math.min(best, segSegDist(p[i - 1], p[i], q[j - 1], q[j]));
  }
  return best;
}

/** Smallest distance from a wire to a pin, in mm. */
export function pinGap(p: Pt[], pin: Pt): number {
  let best = Infinity;
  for (let i = 1; i < p.length; i++) best = Math.min(best, segDist(pin, p[i - 1], p[i]));
  return best;
}

export const MIN_WIRE_GAP = 1.1;
export const MIN_PIN_GAP = 1.0;

/** Problems in a diagram; an empty list means it is clean. */
export function artProblems(art: Art): string[] {
  const out: string[] = [];
  const ws = art.wires;
  for (let i = 0; i < ws.length; i++) {
    for (let j = i + 1; j < ws.length; j++) {
      const g = wireGap(ws[i].points, ws[j].points);
      if (g < MIN_WIRE_GAP) out.push(`${ws[i].signal} and ${ws[j].signal} wires are ${g.toFixed(2)} mm apart`);
    }
    const own = [ws[i].points[0], ws[i].points[ws[i].points.length - 1]];
    for (const pin of [...art.healthy.pins, ...art.faulty.pins]) {
      if (own.some((o) => Math.hypot(o.x - pin.x, o.y - pin.y) < 0.01)) continue;
      const g = pinGap(ws[i].points, pin);
      if (g < MIN_PIN_GAP) out.push(`${ws[i].signal} wire passes ${g.toFixed(2)} mm from pin ${pin.label || pin.name}`);
    }
  }
  return out;
}
