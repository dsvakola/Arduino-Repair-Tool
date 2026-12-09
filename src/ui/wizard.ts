import {
  checkIspProgrammer,
  detectUsbState,
  getBurnPlan,
  listIspTargets,
  loadIspProgrammer,
  runBurn,
  runDiagnosis,
  runIspTest,
  type DiagReport,
  type Diagnosis,
  type IspTarget,
  type PortInfo,
  type RepairEvent,
  type RepairResult,
  type UsbState,
} from "../api";
import { blinkPanelFor, resultCard } from "./blink";
import { chipReplacementGuide } from "./chipguide";
import { busyBox, copyText, emptyUsb, fillBoardSelect, portLabel } from "./common";
import { showMenu } from "./contextmenu";
import { CHOOSE_PORT, lostMessage, PORT_PLACEHOLDER } from "./portselect";
import { watchPorts } from "./portwatch";
import { setStatus } from "./statusbar";
import { buildWiringMap, signalName, wiringText } from "./wiringmap";

const STEP_TITLES = ["Faulty board", "Programmer board", "Wiring", "Test connection", "Burn bootloader", "Finish"];
const LAST_STEP = STEP_TITLES.length - 1;

const NEXT_TEXT: Record<string, string> = {
  burnBootloader: "Next: continue to burn the bootloader.",
  checkWiring: "Next: correct the problem above, then test again.",
  replaceChip: "Next: check the wiring once more. If it is correct, replace the chip as shown below.",
  closeOtherPrograms: "Next: close other programs using the board, then test again.",
};

interface State {
  step: number;
  targets: IspTarget[];
  targetId: string;
  port: string;
  programmerReady: boolean;
  wiringChecked: boolean;
  targetPowered: boolean;
  confirmFlash: boolean;
  busy: boolean;
  log: string[];
  result: Diagnosis | null;
  message: string;
  signature: string;
  backup: boolean;
  confirmBurn: boolean;
  burnPlan: string[];
  burnResult: RepairResult | null;
  loadResult: RepairResult | null;
  stage: string;
  percent: number | null;
  finish: DiagReport | null;
  finishPort: string;
}

const s: State = {
  step: 0,
  targets: [],
  targetId: "uno-r3",
  port: "",
  programmerReady: false,
  wiringChecked: false,
  targetPowered: false,
  confirmFlash: false,
  busy: false,
  log: [],
  result: null,
  message: "",
  signature: "",
  backup: true,
  confirmBurn: false,
  burnPlan: [],
  burnResult: null,
  loadResult: null,
  stage: "",
  percent: null,
  finish: null,
  finishPort: "",
};

let usb: UsbState = emptyUsb();
let root: HTMLElement;

const target = (): IspTarget => s.targets.find((t) => t.id === s.targetId) ?? s.targets[0];

function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Partial<HTMLElementTagNameMap[K]> & { cls?: string } = {},
  ...kids: (Node | string)[]
): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  const { cls, ...rest } = props;
  if (cls) e.className = cls;
  Object.assign(e, rest);
  e.append(...kids);
  return e;
}

function canNext(): boolean {
  if (s.busy) return false;
  if (s.step === 0) return s.targets.length > 0;
  if (s.step === 1) return s.programmerReady && s.port !== "";
  if (s.step === 2) return s.wiringChecked;
  if (s.step === 3) return s.result?.next === "burnBootloader" && s.signature !== "";
  if (s.step === 4) return s.burnResult?.success === true;
  return s.step < LAST_STEP;
}

function render(): void {
  if (s.targets.length === 0) {
    root.replaceChildren(h("p", { cls: "msg" }, s.message || "Loading..."));
    return;
  }
  const t = target();
  const stepper = h("ol", { cls: "stepper" });
  STEP_TITLES.forEach((title, i) => {
    stepper.append(h("li", { cls: i === s.step ? "current" : i < s.step ? "done" : "" }, `${i + 1}. ${title}`));
  });
  const body = h("div", { cls: "wiz-body" });
  if (s.step === 0) body.append(...stepTarget());
  if (s.step === 1) body.append(...stepProgrammer());
  if (s.step === 2) body.append(...stepWiring(t));
  if (s.step === 3) body.append(...stepTest(t));
  if (s.step === 4) body.append(...stepBurn());
  if (s.step === LAST_STEP) body.append(...stepFinish());
  const back = h("button", { type: "button", textContent: "Back", disabled: s.step === 0 || s.busy });
  back.dataset.status = "Go to the previous step.";
  back.addEventListener("click", () => go(s.step - 1));
  const next = h("button", { type: "button", cls: "primary", textContent: "Next", disabled: !canNext() });
  next.dataset.status = "Go to the next step.";
  next.addEventListener("click", () => go(s.step + 1));
  const nav = h("div", { cls: "wiz-nav" }, back);
  if (s.step < LAST_STEP) nav.append(next);
  root.replaceChildren(stepper, body, nav);
}

function go(step: number): void {
  s.step = Math.max(0, Math.min(LAST_STEP, step));
  s.confirmFlash = false;
  s.confirmBurn = false;
  s.message = "";
  if (s.step === 4 && !s.burnResult) void loadBurnPlan();
  setStatus(`ISP repair: ${STEP_TITLES[s.step]}`);
  render();
}

/** Runs one job: marks the wizard busy, shows its stages and progress, and re-renders. */
async function job(startText: string, run: (on: (e: RepairEvent) => void) => Promise<void>): Promise<RepairResult | null> {
  s.busy = true;
  s.stage = startText;
  s.percent = null;
  s.message = "";
  s.log = [];
  setStatus(startText);
  render();
  let result: RepairResult | null = null;
  try {
    await run((e) => {
      if (e.event === "stage") {
        s.stage = e.text;
        s.percent = null;
        setStatus(e.text);
        render();
      } else if (e.event === "progress") {
        s.percent = e.percent;
        render();
      } else if (e.event === "line") {
        s.log.push(e.text);
      } else {
        result = e.result;
        setStatus(e.result.title);
      }
    });
  } catch (err) {
    s.message = String(err);
    setStatus(s.message);
  } finally {
    s.busy = false;
    s.percent = null;
    render();
  }
  return result;
}

function busy(warning?: string): HTMLElement {
  const text = s.percent === null ? s.stage || "Working..." : `${s.stage} ${s.percent}%`;
  return busyBox(text, s.percent, true, warning);
}

function logBox(): HTMLElement {
  const log = h("details", { cls: "log" }, h("summary", {}, "Technical details"), h("pre", {}, s.log.join("\n")));
  log.dataset.status = "Technical output of the programmer tool. Right-click to copy.";
  log.addEventListener("contextmenu", (e) =>
    showMenu(e.clientX, e.clientY, [
      { label: "Copy log", disabled: s.log.length === 0, action: () => copyText(s.log.join("\n"), "Log copied.") },
    ]),
  );
  return log;
}

function stepTarget(): Node[] {
  const list = h("div", { cls: "choices", role: "radiogroup" });
  for (const t of s.targets) {
    const input = h("input", { type: "radio", name: "target", value: t.id, checked: t.id === s.targetId });
    input.addEventListener("change", () => {
      s.targetId = t.id;
      s.result = null;
      s.signature = "";
      s.burnResult = null;
      s.wiringChecked = false;
      render();
    });
    const label = h("label", { cls: "choice" }, input, h("span", {}, t.name));
    label.dataset.status = `Repair a ${t.name}.`;
    list.append(label);
  }
  const notes = h("ul", { cls: "notes" });
  for (const n of target().notes) notes.append(h("li", {}, n));
  return [
    h("h2", {}, "Which board is faulty?"),
    h("p", { cls: "hint" }, "Choose the board you want to repair. A second, healthy Arduino Uno R3 is used as the programmer."),
    list,
    notes,
  ];
}

/**
 * Why a port cannot be the ISP programmer, or null when it may be one. Only an Uno R3
 * (or an Uno-compatible clone, which the tool checks before writing) can run the
 * ISP programmer sketch used here.
 */
function notProgrammer(p: PortInfo): string | null {
  const g = p.boardGuess ?? "";
  if (!p.usb) return "This is not a USB board port.";
  if (g.includes("Uno R4"))
    return "An Arduino Uno R4 cannot be the programmer: it uses a different chip and cannot run the ISP programmer sketch. Use a healthy Arduino Uno R3. The R4 itself is fine.";
  if (g.includes("Mega"))
    return "An Arduino Mega cannot be the programmer in this tool. Use a healthy Arduino Uno R3. The Mega itself is fine.";
  return null;
}

/** Forgets the programmer port and everything learned about it. */
function resetProgrammer(): void {
  s.port = "";
  s.programmerReady = false;
  s.confirmFlash = false;
  s.loadResult = null;
}

function stepProgrammer(): Node[] {
  const usbPorts = usb.ports.filter((p) => notProgrammer(p) === null);
  // Nothing is chosen for the student. A choice whose board was unplugged is dropped.
  if (s.port && !usb.ports.some((p) => p.port === s.port && notProgrammer(p) === null)) {
    if (!usb.ports.some((p) => p.port === s.port)) setStatus(lostMessage(s.port));
    resetProgrammer();
  }
  const sel = h("select", { id: "wiz-port" });
  sel.dataset.status = "Choose the port of the HEALTHY board that will act as the programmer.";
  sel.replaceChildren(new Option(PORT_PLACEHOLDER, ""));
  for (const p of usb.ports) {
    const bad = notProgrammer(p) !== null;
    const o = new Option(portLabel(p) + (bad ? " (cannot be the programmer)" : ""), p.port);
    o.disabled = bad;
    sel.append(o);
  }
  sel.value = s.port;
  sel.disabled = s.busy;
  sel.addEventListener("change", () => {
    s.port = sel.value;
    s.programmerReady = false;
    s.confirmFlash = false;
    s.loadResult = null;
    render();
  });
  const refresh = h("button", { type: "button", textContent: "Refresh", disabled: s.busy });
  refresh.dataset.status = "Look for connected boards again.";
  refresh.addEventListener("click", () => void loadPorts().then(render));
  const out: Node[] = [
    h("h2", {}, "Prepare the programmer board"),
    h("p", { cls: "hint" }, "Connect only the healthy Uno R3 to this computer with a USB cable. Keep the faulty board unplugged for now."),
    h("div", { cls: "toolbar" }, h("label", { htmlFor: "wiz-port" }, "Port"), sel, refresh),
  ];
  if (usb.ports.length === 0) out.push(h("p", { cls: "warn" }, "No serial port found. Connect the healthy board and press Refresh."));
  const unsuitable = usb.ports.filter((p) => p.usb && notProgrammer(p) !== null);
  for (const p of unsuitable) out.push(h("p", { cls: "warn" }, `${p.port}: ${notProgrammer(p)}`));
  if (usb.ports.length > 0 && usbPorts.length === 0)
    out.push(h("p", { cls: "warn" }, "None of the connected boards can be the programmer. Connect a healthy Arduino Uno R3 and press Refresh."));
  if (usbPorts.length > 1) out.push(h("p", { cls: "warn" }, "More than one board is connected. Unplug the faulty board, or make sure the port you choose is the healthy board."));
  if (!s.port && usbPorts.length > 0) out.push(h("p", { cls: "hint" }, CHOOSE_PORT));
  if (s.busy) {
    out.push(busy("Do not unplug the healthy board until this finishes."));
  } else if (s.programmerReady) {
    out.push(h("p", { cls: "okline" }, "The ISP programmer is ready on this board. Continue with Next."));
  } else if (s.port) {
    if (!s.confirmFlash) {
      const b = h("button", { type: "button", cls: "primary", textContent: "Load ISP programmer" });
      b.dataset.status = "Put the ISP programmer sketch on the healthy board.";
      b.addEventListener("click", () => {
        s.confirmFlash = true;
        render();
      });
      const skip = h("button", { type: "button", textContent: "Already loaded: check it" });
      skip.dataset.status = "Check, without changing anything, whether the ISP programmer is already on the board.";
      skip.addEventListener("click", () => void checkProgrammer());
      out.push(h("div", { cls: "toolbar" }, b, skip));
    } else {
      const yes = h("button", { type: "button", cls: "primary", textContent: "Yes, replace the sketch" });
      yes.addEventListener("click", () => void loadProgrammer());
      const no = h("button", { type: "button", textContent: "Cancel" });
      no.addEventListener("click", () => {
        s.confirmFlash = false;
        render();
      });
      out.push(
        h("div", { cls: "card sev-warning" },
          h("p", {}, `This replaces the sketch on the board at ${s.port}. The board itself stays healthy: its bootloader and settings are not touched, and a normal sketch can be uploaded to it again at any time.`),
          h("div", { cls: "toolbar" }, yes, no)),
      );
    }
  }
  if (s.loadResult && !s.loadResult.success) out.push(resultCard(s.loadResult));
  if (s.message) out.push(h("p", { cls: "msg" }, s.message));
  if (s.log.length) out.push(logBox());
  return out;
}

async function loadProgrammer(): Promise<void> {
  s.confirmFlash = false;
  s.loadResult = null;
  const r = await job("Loading the ISP programmer...", (on) => loadIspProgrammer(s.port, on));
  s.loadResult = r;
  s.programmerReady = r?.success === true;
  render();
}

async function checkProgrammer(): Promise<void> {
  s.busy = true;
  s.stage = "Checking for the ISP programmer...";
  s.message = "";
  s.loadResult = null;
  render();
  try {
    const o = await checkIspProgrammer(s.port);
    s.programmerReady = o === "ok";
    if (!s.programmerReady) {
      s.message =
        o === "portError"
          ? "The port is busy. Close the Arduino IDE and Serial Monitor, then try again."
          : "The ISP programmer is not on this board. Press \"Load ISP programmer\".";
    }
    setStatus(s.programmerReady ? "The ISP programmer answers." : s.message);
  } catch (err) {
    s.message = String(err);
  } finally {
    s.busy = false;
    render();
  }
}

function stepWiring(t: IspTarget): Node[] {
  const checked = h("input", { type: "checkbox", checked: s.wiringChecked });
  checked.addEventListener("change", () => {
    s.wiringChecked = checked.checked;
    render();
  });
  const checkLabel = h("label", { cls: "choice" }, checked, h("span", {}, "I have connected every wire exactly as shown, and no 5 V, 3.3 V or VIN wire"));
  const mapBox = h("div", { cls: "map-box" });
  mapBox.append(buildWiringMap(t));
  mapBox.dataset.status = "Wiring diagram. Click to enlarge it; right-click to copy the wiring list.";
  mapBox.title = "Click to enlarge";
  mapBox.addEventListener("click", () => showBigDiagram(t));
  mapBox.addEventListener("contextmenu", (e) =>
    showMenu(e.clientX, e.clientY, [
      { label: "Enlarge diagram", action: () => showBigDiagram(t) },
      { label: "Copy wiring list", action: () => copyText(wiringText(t), "Wiring list copied.") },
    ]),
  );
  const table = h("table", { cls: "wire-table" },
    h("thead", {}, h("tr", {}, h("th", {}, "Wire"), h("th", {}, "Healthy board pin"), h("th", {}, "Faulty board pin"), h("th", {}, "Signal"))));
  const tb = h("tbody");
  for (const w of t.wires) {
    tb.append(h("tr", {}, h("td", {}, h("span", { cls: `swatch sw-${w.signal}` })), h("td", {}, w.programmerPin), h("td", {}, w.targetPin), h("td", {}, signalName(w.signal))));
  }
  table.append(tb);
  const safety = h("div", { cls: "card sev-error safety" },
    h("h2", {}, "Protect the healthy board"),
    h("ul", {},
      h("li", {}, "Unplug BOTH boards from USB while you connect the wires."),
      h("li", {}, "Connect only the five wires in the table. Never connect 5 V, 3.3 V or VIN between the boards: each board gets power from its own USB cable."),
      h("li", {}, "Check every wire against the table before plugging anything in. A wire in the wrong header hole can damage a board."),
    ),
  );
  const notes = h("ul", { cls: "notes" });
  for (const n of t.notes) notes.append(h("li", {}, n));
  return [
    h("h2", {}, `Wire the healthy board to the faulty ${t.name}`),
    h("p", { cls: "hint" }, "Connect each coloured wire from the pin on the healthy board (left) to the pin on the faulty board (right), exactly as drawn. Click the diagram to enlarge it."),
    safety, mapBox, table, notes, checkLabel,
  ];
}

/** The wiring diagram filling the window, for reading the pin names. */
function showBigDiagram(t: IspTarget): void {
  const dlg = h("dialog", { cls: "wiring-big" });
  const close = h("button", { type: "button", cls: "primary" }, "Close");
  close.addEventListener("click", () => dlg.close());
  dlg.append(buildWiringMap(t), h("div", { cls: "wiring-big-bar" }, h("span", { cls: "hint" }, `Wiring for the ${t.name}. Press Esc to close.`), close));
  dlg.addEventListener("close", () => {
    dlg.remove();
    setStatus("Wiring diagram closed. Click it to enlarge again.");
  });
  dlg.addEventListener("click", (e) => {
    if (e.target === dlg) dlg.close();
  });
  document.body.append(dlg);
  dlg.showModal();
  setStatus("Wiring diagram enlarged. Press Esc or Close to go back.");
}

function diagCard(d: Diagnosis): HTMLElement {
  const card = h("section", { cls: `card sev-${d.severity}` }, h("h2", {}, d.title), h("p", { cls: "cause" }, d.cause));
  if (d.steps.length) {
    const ol = h("ol");
    for (const x of d.steps) ol.append(h("li", {}, x));
    card.append(ol);
  }
  const next = NEXT_TEXT[d.next];
  if (next) card.append(h("p", { cls: "next" }, next));
  return card;
}

function stepTest(t: IspTarget): Node[] {
  const powered = h("input", { type: "checkbox", checked: s.targetPowered, disabled: s.busy });
  powered.addEventListener("change", () => {
    s.targetPowered = powered.checked;
    render();
  });
  const poweredLabel = h("label", { cls: "choice" }, powered,
    h("span", {}, "The healthy board is plugged into this computer, and the faulty board is plugged into its own USB cable (computer or phone charger) with its ON LED lit"));
  poweredLabel.dataset.status = "The faulty board must be powered by its own USB cable before the test.";
  const out: Node[] = [
    h("h2", {}, "Test the connection"),
    h("p", { cls: "hint" }, "Now plug in both boards. If the faulty board gets hot, or its ON LED stays dark, unplug everything at once: it may have a short circuit."),
    poweredLabel,
  ];
  const btn = h("button", { type: "button", cls: "primary", textContent: s.result ? "Test again" : "Test connection", disabled: s.busy || !s.targetPowered });
  btn.dataset.status = "Read the faulty board's chip through the programmer board. Nothing is written.";
  btn.addEventListener("click", () => void testConnection());
  if (s.busy) out.push(busy());
  else out.push(h("div", { cls: "toolbar" }, btn));
  if (s.result) out.push(diagCard(s.result));
  if (s.result?.next === "replaceChip" && t.chipReplaceable) out.push(chipReplacementGuide());
  if (s.message) out.push(h("p", { cls: "msg" }, s.message));
  out.push(logBox());
  return out;
}

async function testConnection(): Promise<void> {
  s.busy = true;
  s.stage = "Reading the target chip...";
  s.result = null;
  s.message = "";
  s.log = [];
  setStatus(s.stage);
  render();
  try {
    await runIspTest(s.targetId, s.port, (e) => {
      if (e.event === "line") s.log.push(e.text);
      else {
        s.result = e.result.diagnosis;
        s.signature = e.result.signature ?? "";
        s.burnResult = null;
        s.burnPlan = [];
        setStatus(`Test finished: ${e.result.diagnosis.title}`);
      }
    });
  } catch (err) {
    s.message = String(err);
    setStatus(s.message);
  } finally {
    s.busy = false;
    render();
  }
}

async function loadBurnPlan(): Promise<void> {
  try {
    s.burnPlan = await getBurnPlan(s.targetId, s.signature);
    s.message = "";
  } catch (err) {
    s.burnPlan = [];
    s.message = String(err);
  }
  render();
}

function stepBurn(): Node[] {
  const t = target();
  const out: Node[] = [
    h("h2", {}, `Burn the bootloader to the ${t.name}`),
    h("p", { cls: "hint" }, "This is what will be done to the faulty board's chip. The healthy programmer board is not changed."),
  ];
  const ul = h("ul", { cls: "plan" });
  for (const l of s.burnPlan) ul.append(h("li", {}, l));
  out.push(ul);
  if (s.message) out.push(h("p", { cls: "msg" }, s.message));
  if (s.burnResult) {
    out.push(resultCard(s.burnResult));
    if (s.burnResult.success) return out;
  }
  if (s.busy) {
    out.push(busy("Do not unplug anything and do not touch the wires until this finishes."));
    out.push(logBox());
    return out;
  }
  if (s.burnPlan.length === 0) return out;
  const backup = h("input", { type: "checkbox", checked: s.backup });
  backup.addEventListener("change", () => {
    s.backup = backup.checked;
  });
  const backupLabel = h("label", { cls: "choice" }, backup, h("span", {}, "Save a backup of the chip's current contents first (recommended)"));
  backupLabel.dataset.status = "The old contents are saved in the backups folder before anything is erased.";
  out.push(backupLabel);
  if (!s.confirmBurn) {
    const b = h("button", { type: "button", cls: "primary", textContent: s.burnResult ? "Try the burn again" : "Burn bootloader" });
    b.dataset.status = "Erase the faulty board's chip and write the bootloader.";
    b.addEventListener("click", () => {
      s.confirmBurn = true;
      render();
    });
    out.push(h("div", { cls: "toolbar" }, b));
  } else {
    const yes = h("button", { type: "button", cls: "primary", textContent: "Yes, erase and burn" });
    yes.addEventListener("click", () => void burn());
    const no = h("button", { type: "button", textContent: "Cancel" });
    no.addEventListener("click", () => {
      s.confirmBurn = false;
      render();
    });
    out.push(
      h("div", { cls: "card sev-warning" },
        h("p", {}, "This erases the faulty board's chip and replaces its program. The chip is repaired by this step, so its old contents are usually not needed."),
        h("div", { cls: "toolbar" }, yes, no)),
    );
  }
  if (s.log.length) out.push(logBox());
  return out;
}

async function burn(): Promise<void> {
  s.confirmBurn = false;
  s.burnResult = null;
  s.burnResult = await job("Burning the bootloader...", (on) => runBurn(s.targetId, s.port, s.signature, s.backup, on));
  render();
}

function stepFinish(): Node[] {
  const sel = h("select", { id: "fin-port" });
  sel.dataset.status = "Choose the COM port of the repaired board. The programmer board cannot be chosen.";
  const kept = fillBoardSelect(sel, usb, s.finishPort, s.port);
  if (kept !== s.finishPort) {
    if (s.finishPort) setStatus(lostMessage(s.finishPort));
    // The chosen board was unplugged: never show its result against another port.
    s.finishPort = kept;
    s.finish = null;
  }
  sel.disabled = s.busy;
  sel.addEventListener("change", () => {
    s.finishPort = sel.value;
    s.finish = null;
    setStatus(s.finishPort ? "Press Check repaired board." : CHOOSE_PORT);
    render();
  });
  const refresh = h("button", { type: "button", textContent: "Refresh", disabled: s.busy });
  refresh.addEventListener("click", () => void loadPorts().then(render));
  const check = h("button", { type: "button", cls: "primary", textContent: "Check repaired board", disabled: s.busy || !s.finishPort });
  check.dataset.status = s.finishPort ? "Check that the repaired board shows up and its bootloader answers." : CHOOSE_PORT;
  if (!s.finishPort) check.title = CHOOSE_PORT;
  check.addEventListener("click", () => void checkRepaired());
  const out: Node[] = [
    h("h2", {}, "Check the repaired board"),
    h("p", { cls: "hint" }, "Unplug both boards, remove the programming wires, then connect the repaired board to this computer with its own USB cable. The programmer board may stay connected: it cannot be chosen here."),
    h("div", { cls: "toolbar" }, h("label", { htmlFor: "fin-port" }, "Board"), sel, refresh, check),
  ];
  if (s.busy) out.push(busy());
  const r = s.finish;
  if (r) {
    out.push(diagCard(r.diagnosis));
    const blink = blinkPanelFor(r);
    if (blink) out.push(blink);
  }
  return out;
}

async function checkRepaired(): Promise<void> {
  if (!s.finishPort || s.busy) {
    setStatus(CHOOSE_PORT);
    return;
  }
  s.busy = true;
  s.finish = null;
  s.stage = "Checking the repaired board...";
  render();
  try {
    await runDiagnosis(s.finishPort, s.port || null, (e) => {
      if (e.event === "stage") {
        s.stage = e.text;
        setStatus(e.text);
        render();
      } else if (e.event === "done") {
        s.finish = e.report;
        setStatus(e.report.diagnosis.title);
      }
    });
  } catch (err) {
    setStatus(String(err));
  } finally {
    s.busy = false;
    await loadPorts();
    render();
  }
}

let syncKnown: (applied: UsbState) => void = () => {};

async function loadPorts(): Promise<void> {
  try {
    usb = await detectUsbState();
    syncKnown(usb);
  } catch {
    usb = emptyUsb();
  }
}

export async function initWizard(): Promise<void> {
  root = document.querySelector<HTMLElement>("#wizard") as HTMLElement;
  try {
    // Boards plugged in or pulled out show up by themselves, without Refresh.
    syncKnown = watchPorts(
      (u) => {
        usb = u;
        render();
      },
      // Also paused while a Blink upload runs in the result card (a render would remove it).
      () => s.busy || root.querySelector(".busy-box") !== null,
    );
    s.targets = await listIspTargets();
    await loadPorts();
  } catch (err) {
    s.message = String(err);
  }
  render();
}
