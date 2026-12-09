// Checks of the Help text. Run with: pnpm test:editor
import targets from "../ui/isp-wires.json" with { type: "json" };
import { SECTIONS, WIRING_IDS } from "./content.ts";
import { WIRE_INFO, wireRows, type Signal } from "./wires.ts";

let failed = 0;
function check(name: string, ok: boolean, detail = ""): void {
  if (!ok) {
    failed++;
    console.error(`FAIL: ${name}${detail ? ` (${detail})` : ""}`);
  }
}

const ids = SECTIONS.map((s) => s.id);
check("section ids are unique", new Set(ids).size === ids.length);
for (const s of SECTIONS) {
  const text = s.html.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ").trim();
  check(`${s.id}: has a title`, s.title.trim().length > 0);
  check(`${s.id}: has content`, text.length >= 80, `${text.length} characters`);
  for (const m of s.html.matchAll(/href="#([^"]+)"/g)) check(`${s.id}: link #${m[1]} has a target`, ids.includes(m[1]));
  check(`${s.id}: no remote links`, !/(src|href)="(https?:)?\/\//.test(s.html));
  check(`${s.id}: no scripts`, !/<script|on\w+=/i.test(s.html));
}
check("the first section is a top-level one", SECTIONS[0].sub !== true);

// Every board in the wiring data has a diagram and a wire table, and nothing else does.
const dataIds = targets.map((t) => t.id).sort();
check("Help covers every ISP target", JSON.stringify([...WIRING_IDS].sort()) === JSON.stringify(dataIds), dataIds.join(","));
const used = (attr: string) => SECTIONS.flatMap((s) => [...s.html.matchAll(new RegExp(`${attr}="([^"]+)"`, "g"))].map((m) => m[1]));
for (const id of WIRING_IDS) {
  check(`${id}: diagram shown`, used("data-wiring").includes(id));
  check(`${id}: wire table shown`, used("data-wire-table").includes(id));
  check(`${id}: has its own section`, ids.includes(`wiring-${id}`));
}
for (const id of [...used("data-wiring"), ...used("data-wire-table")]) check(`${id}: is a known board`, dataIds.includes(id));

// The table rows are the wiring data itself (isp-wires.json, which a Rust test ties to isp.rs).
for (const t of targets) {
  const rows = wireRows(t.wires as { signal: Signal; programmerPin: string; targetPin: string }[]);
  check(`${t.id}: one row per wire`, rows.length === t.wires.length);
  rows.forEach((r, i) => {
    const w = t.wires[i];
    check(`${t.id} ${w.signal}: same pins`, r.programmerPin === w.programmerPin && r.targetPin === w.targetPin);
    check(`${t.id} ${w.signal}: explained`, WIRE_INFO[r.signal as Signal] !== undefined && r.purpose.length > 20);
  });
  check(`${t.id}: has a GND wire`, t.wires.some((w) => w.signal === "gnd"));
}

if (failed) throw new Error(`${failed} Help check(s) failed`);
console.log(`help: ${SECTIONS.length} sections checked`);
