/**
 * Plain-words facts about the five ISP wires, shared by the Help page and its checks.
 * The pins themselves always come from the ISP target list (isp.rs), never from here.
 */

export type Signal = "sck" | "miso" | "mosi" | "reset" | "gnd";

export interface WireInfo {
  /** Wire colour in the illustrated diagram (the .sw-* swatch classes use the same colours). */
  colour: string;
  name: string;
  /** The label used in the diagrams. */
  short: string;
  purpose: string;
}

export const WIRE_INFO: Record<Signal, WireInfo> = {
  sck: {
    short: "SCK",
    colour: "Green",
    name: "SCK (clock)",
    purpose: "The clock. Each pulse tells the faulty chip to take the next bit of data.",
  },
  miso: {
    short: "MISO",
    colour: "Yellow",
    name: "MISO (data back)",
    purpose: "Data from the faulty chip back to the programmer: its signature and the read-back for checking.",
  },
  mosi: {
    short: "MOSI",
    colour: "Orange",
    name: "MOSI (data out)",
    purpose: "Data from the programmer to the faulty chip: the commands and the new bootloader.",
  },
  reset: {
    short: "RESET",
    colour: "Red",
    name: "RESET",
    purpose: "Holds the faulty chip in reset, which puts it into programming mode while the programmer talks to it.",
  },
  gnd: {
    short: "GND",
    colour: "Black",
    name: "GND (common ground)",
    purpose: "Joins the two boards' 0 V, so both agree on what 'low' and 'high' mean. Without it nothing works.",
  },
};

export interface WireRow {
  signal: Signal;
  colour: string;
  programmerPin: string;
  targetPin: string;
  purpose: string;
}

/** One table row per wire of a target, in the target's own order. */
export function wireRows(wires: readonly { signal: Signal; programmerPin: string; targetPin: string }[]): WireRow[] {
  return wires.map((w) => ({
    signal: w.signal,
    colour: WIRE_INFO[w.signal].colour,
    programmerPin: w.programmerPin,
    targetPin: w.targetPin,
    purpose: WIRE_INFO[w.signal].purpose,
  }));
}
