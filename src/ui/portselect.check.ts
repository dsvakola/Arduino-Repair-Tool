// Checks for the port selection rules. Run with: pnpm test:editor
import {
  afterPortChange,
  diagnoseControls,
  editorPortPresent,
  keptSelection,
  lostMessage,
  portKeys,
  resultStillValid,
  samePorts,
} from "./portselect.ts";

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

// ---------- plugging and unplugging ----------

const two = portKeys({ ports: [{ port: "COM8" }, { port: "COM11" }], others: [] });
const one = portKeys({ ports: [{ port: "COM8" }], others: [] });
let unplugFailed = 0;
const check = (name: string, ok: boolean): void => {
  if (!ok) {
    unplugFailed++;
    console.error(`FAIL: ${name}`);
  }
};
check("same set in any order", samePorts(two, portKeys({ ports: [{ port: "COM11" }, { port: "COM8" }], others: [] })));
check("a board pulled out is a change", !samePorts(two, one));
check("a port-less board counts", !samePorts(one, portKeys({ ports: [{ port: "COM8" }], others: [{ key: "usb:x:0" }] })));
// The selected board is pulled out: back to the placeholder, and say which one went.
check("unplugged choice resets", JSON.stringify(afterPortChange("COM11", one)) === JSON.stringify({ selected: "", lost: "COM11" }));
// Another board is pulled out: the student's choice stays.
check("other board unplugged keeps choice", JSON.stringify(afterPortChange("COM8", one)) === JSON.stringify({ selected: "COM8", lost: null }));
// A board is plugged in: it is listed but never selected.
check("plugged-in board is not selected", JSON.stringify(afterPortChange("", two)) === JSON.stringify({ selected: "", lost: null }));
check("lost message names the port", lostMessage("COM11") === "COM11 is not connected any more. Choose a COM port first.");
check("lost message for a port-less board", lostMessage("usb:x:0").startsWith("The selected board"));
check("editor port present", editorPortPresent("com8", one));
check("editor port gone", !editorPortPresent("COM11", one));
check("editor board without a port", editorPortPresent(null, []));
if (unplugFailed) throw new Error(`${unplugFailed} plug/unplug check(s) failed`);
console.log("plug/unplug: all checks passed");
