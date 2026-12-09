// Checks of the ISP wiring diagrams. Run with: pnpm test:editor
import targets from "./isp-wires.json" with { type: "json" };
import { artProblems, buildArt, findPin } from "./wiringart.ts";

let failed = 0;
function check(name: string, ok: boolean, detail = ""): void {
  if (!ok) {
    failed++;
    console.error(`FAIL ${name} ${detail}`);
  }
}

for (const t of targets) {
  const art = buildArt(t.id, t.wires);
  check(`${t.id}: diagram drawn`, art !== null);
  if (!art) continue;
  check(`${t.id}: one route per wire`, art.wires.length === t.wires.length);
  for (const w of art.wires) {
    const a = findPin(art.healthy, w.programmerPin);
    const b = findPin(art.faulty, w.targetPin);
    const first = w.points[0];
    const last = w.points[w.points.length - 1];
    check(`${t.id} ${w.signal}: starts on programmer ${w.programmerPin}`, !!a && a.x === first.x && a.y === first.y);
    check(`${t.id} ${w.signal}: ends on target ${w.targetPin}`, !!b && b.x === last.x && b.y === last.y);
  }
  for (const p of artProblems(art)) check(`${t.id}: clean routing`, false, p);
}

check("unknown board has no diagram", buildArt("leonardo", []) === null);

if (failed) {
  throw new Error(`${failed} wiring check(s) failed`);
}
console.log(`wiring diagrams: ${targets.length} boards checked`);
