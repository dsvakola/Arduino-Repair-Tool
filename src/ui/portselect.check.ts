// Checks for the port selection rules. Run with: pnpm test:editor
import { diagnoseControls, keptSelection, resultStillValid } from "./portselect.ts";

let failed = 0;
const assert = {
  equal(actual: unknown, expected: unknown): void {
    if (JSON.stringify(actual) !== JSON.stringify(expected)) {
      failed++;
      console.error(`FAIL: got ${JSON.stringify(actual)}, expected ${JSON.stringify(expected)}`);
    }
  },
  deepEqual(actual: unknown, expected: unknown): void {
    assert.equal(actual, expected);
  },
};

// Nothing is preselected, even with only one board connected.
assert.equal(keptSelection("", ["COM3"]), "");
assert.equal(keptSelection("", ["COM3", "COM13"]), "");
// The student's own choice survives a Refresh while the board is present...
assert.equal(keptSelection("COM13", ["COM3", "COM13"]), "COM13");
// ...and falls back to the placeholder when the cable is pulled.
assert.equal(keptSelection("COM13", ["COM3"]), "");
assert.equal(keptSelection("COM13", []), "");

// No port chosen: both buttons are disabled.
assert.deepEqual(diagnoseControls("", false, null), { diagnose: false, editor: false });
assert.deepEqual(diagnoseControls("", false, "COM3"), { diagnose: false, editor: false });
// A port chosen but not checked yet: Diagnose only.
assert.deepEqual(diagnoseControls("COM3", false, null), { diagnose: true, editor: false });
// Checked on this port: both.
assert.deepEqual(diagnoseControls("COM3", false, "COM3"), { diagnose: true, editor: true });
// Checked on another port: the editor must not get the old board.
assert.deepEqual(diagnoseControls("COM13", false, "COM3"), { diagnose: true, editor: false });
// While a check runs: nothing.
assert.deepEqual(diagnoseControls("COM3", true, "COM3"), { diagnose: false, editor: false });

assert.equal(resultStillValid("COM3", "COM3"), true);
assert.equal(resultStillValid("COM13", "COM3"), false);
assert.equal(resultStillValid("", "COM3"), false);
assert.equal(resultStillValid("COM3", null), false);

if (failed) throw new Error(`${failed} port selection check(s) failed`);
console.log("port selection: all checks passed");
