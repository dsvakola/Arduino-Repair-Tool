import {
  detectUsbState,
  getBurnPlan,
  ispProgrammerJob,
  listIspTargets,
  runAvrdude,
  runBurn,
  runDiagnosis,
  runIspTest,
  type DiagReport,
  type Diagnosis,
  type IspTarget,
  type RepairResult,
  type PortInfo,
} from "../api";
import { blinkPanel, resultCard } from "./blink";
import { showMenu } from "./contextmenu";
import { setStatus } from "./statusbar";
import { buildWiringMap, wiresFor, wiringText } from "./wiringmap";

const STEP_TITLES = ["Faulty board", "Programmer board", "Wiring", "Test connection", "Burn bootloader", "Finish"];
const LAST_STEP = STEP_TITLES.length - 1;
const NEXT_TEXT: Record<string, string> = {
  burnBootloader: "Next: continue to burn the bootloader.",
  checkWiring: "Next: correct the problem above, then test again.",
  replaceChip: "Next: replace the ATmega328P chip (guide in a later version of this tool).",
  closeOtherPrograms: "Next: close other programs using the board, then test again.",
};

interface State {
  step: number;
  targets: IspTarget[];
  targetId: string;
  port: string;
  programmerReady: boolean;
  withPower: boolean;
  wiringChecked: boolean;
  confirmFlash: boolean;
  busy: boolean;
  log: string[];
  result: { text: string; severity: string; diagnosis: Diagnosis } | null;
  message: string;
  signature: string;
  backup: boolean;
  confirmBurn: boolean;
  burnPlan: string[];
  burnResult: RepairResult | null;
  stage: string;
  finish: DiagReport | null;
}

const s: State = {
  step: 0,
  targets: [],
  targetId: "uno-r3",
  port: "",
  programmerReady: false,
  withPower: false,
  wiringChecked: false,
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
  stage: "",
  finish: null,
};
let ports: PortInfo[] = [];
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
  if (s.step === 1) return s.programmerReady && s.port !== "";
  if (s.step === 2) return s.wiringChecked;
  if (s.step === 3) return s.result?.diagnosis.next === "burnBootloader" && s.signature !== "";
  if (s.step === 4) return s.burnResult?.success === true;
  return s.step < LAST_STEP;
}

function render(): void {
  const t = target();
  const stepper = h("ol", { cls: "stepper" });
  STEP_TITLES.forEach((title, i) => {
    stepper.append(
      h("li", { cls: i === s.step ? "current" : i < s.step ? "done" : "" }, `${i + 1}. ${title}`),
    );
  });
  const body = h("div", { cls: "wiz-body" });
  if (s.step === 0) body.append(...stepTarget());
  if (s.step === 1) body.append(...stepProgrammer());
  if (s.step === 2) body.append(...stepWiring(t));
  if (s.step === 3) body.append(...stepTest());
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
  if (s.step === 4 && !s.burnResult) void loadBurnPlan();
  setStatus(`ISP repair: ${STEP_TITLES[s.step]}`);
  render();
}

function stepTarget(): Node[] {
  const list = h("div", { cls: "choices", role: "radiogroup" });
  for (const t of s.targets) {
    const input = h("input", { type: "radio", name: "target", value: t.id, checked: t.id === s.targetId });
    input.addEventListener("change", () => {
      s.targetId = t.id;
      s.result = null;
      s.wiringChecked = false;
      render();
    });
    const label = h("label", { cls: "choice" }, input, h("span", {}, t.name));
    label.dataset.status = `Repair a ${t.name}.`;
    list.append(label);
  }
  const t = target();
  const notes = h("ul", { cls: "notes" });
  for (const n of t.notes) notes.append(h("li", {}, n));
  return [
    h("h2", {}, "Which board is faulty?"),
    h("p", { cls: "hint" }, "Choose the board you want to repair. A second, healthy Arduino Uno R3 is used as the programmer."),
    list,
    notes,
  ];
}

function fillPortSelect(sel: HTMLSelectElement): void {
  sel.replaceChildren(new Option("Choose the programmer board's port", ""));
  for (const p of ports) sel.append(new Option(`${p.port} - ${p.boardGuess ?? p.name}`, p.port));
  sel.value = ports.some((p) => p.port === s.port) ? s.port : "";
}

function stepProgrammer(): Node[] {
  if (ports.length === 1 && !s.port) s.port = ports[0].port;
  const sel = h("select", { id: "wiz-port" });
  sel.dataset.status = "Choose the port of the HEALTHY board that will act as the programmer.";
  fillPortSelect(sel);
  sel.addEventListener("change", () => {
    s.port = sel.value;
    s.programmerReady = false;
    s.confirmFlash = false;
    render();
  });
  const refresh = h("button", { type: "button", textContent: "Refresh" });
  refresh.dataset.status = "Look for connected boards again.";
  refresh.addEventListener("click", () => void loadPorts().then(render));

  const out: Node[] = [
    h("h2", {}, "Prepare the programmer board"),
    h("p", { cls: "hint" }, "Connect only the healthy spare Uno R3 with a USB cable. The faulty board stays unplugged from the computer for now."),
    h("div", { cls: "toolbar" }, h("label", { htmlFor: "wiz-port" }, "Port"), sel, refresh),
  ];
  if (ports.length === 0) out.push(h("p", { cls: "warn" }, "No serial port found. Connect the healthy board and press Refresh."));
  if (ports.length > 1) out.push(h("p", { cls: "warn" }, "More than one board is connected. Make sure the port you choose is the healthy board."));

  if (s.programmerReady) {
    out.push(h("p", { cls: "okline" }, "The ISP programmer is loaded on this board."));
  } else if (s.port) {
    if (!s.confirmFlash) {
      const b = h("button", { type: "button", cls: "primary", textContent: "Load ISP programmer", disabled: s.busy });
      b.dataset.status = "Put the ISP programmer sketch on the healthy board.";
      b.addEventListener("click", () => {
        s.confirmFlash = true;
        render();
      });
      const skip = h("button", { type: "button", textContent: "Already loaded, skip", disabled: s.busy });
      skip.dataset.status = "Use this if the ISP programmer sketch is already on the board.";
      skip.addEventListener("click", () => {
        s.programmerReady = true;
        render();
      });
      out.push(h("div", { cls: "toolbar" }, b, skip));
    } else {
      const yes = h("button", { type: "button", cls: "primary", textContent: "Yes, replace the sketch", disabled: s.busy });
      yes.addEventListener("click", () => void loadProgrammer());
      const no = h("button", { type: "button", textContent: "Cancel" });
      no.addEventListener("click", () => {
        s.confirmFlash = false;
        render();
      });
      out.push(
        h("div", { cls: "card sev-warning" },
          h("p", {}, `This replaces the sketch on the board at ${s.port}. Use only a healthy spare board whose current sketch you do not need. Blink can be uploaded to it again afterwards.`),
          h("div", { cls: "toolbar" }, yes, no)),
      );
    }
  }
  if (s.message) out.push(h("p", { cls: "msg" }, s.message));
  if (s.busy) out.push(h("div", { cls: "busy" }, h("span", { cls: "spinner" }), h("span", {}, "Working...")));
  return out;
}

async function loadProgrammer(): Promise<void> {
  s.busy = true;
  s.confirmFlash = false;
  s.message = "";
  s.log = [];
  setStatus("Loading the ISP programmer...");
  render();
  try {
    await runAvrdude(ispProgrammerJob(s.port), (e) => {
      if (e.event === "line") {
        s.log.push(e.text);
        setStatus(e.text);
      } else if (e.success) {
        s.programmerReady = true;
        s.message = "";
        setStatus("ISP programmer loaded.");
      } else {
        s.message =
          e.outcome === "portError"
            ? "The port is busy. Close the Arduino IDE and Serial Monitor, then try again."
            : "The board did not accept the program. Check that it is a healthy Uno R3 and try again.";
        setStatus(s.message);
      }
    });
  } catch (err) {
    s.message = String(err);
  } finally {
    s.busy = false;
    render();
  }
}

function stepWiring(t: IspTarget): Node[] {
  const power = h("input", { type: "checkbox", checked: s.withPower });
  power.addEventListener("change", () => {
    s.withPower = power.checked;
    s.wiringChecked = false;
    render();
  });
  const powerLabel = h("label", { cls: "choice" }, power,
    h("span", {}, "Power the target from the programmer's 5 V pin (only if the target has no USB cable plugged in)"));
  powerLabel.dataset.status = "Never use the 5 V wire and the target's own USB cable together.";

  const checked = h("input", { type: "checkbox", checked: s.wiringChecked });
  checked.addEventListener("change", () => {
    s.wiringChecked = checked.checked;
    render();
  });
  const checkLabel = h("label", { cls: "choice" }, checked,
    h("span", {}, "I have connected every wire exactly as shown"));

  const mapBox = h("div", { cls: "map-box" });
  mapBox.append(buildWiringMap(t, s.withPower));
  mapBox.dataset.status = "Wiring map. Right-click to copy the wiring list.";
  mapBox.addEventListener("contextmenu", (e) =>
    showMenu(e.clientX, e.clientY, [{
      label: "Copy wiring list",
      action: () => void navigator.clipboard.writeText(wiringText(t, s.withPower)).then(() => setStatus("Wiring list copied.")),
    }]));

  const table = h("table", { cls: "wire-table" },
    h("thead", {}, h("tr", {}, h("th", {}, "Programmer"), h("th", {}, "Target"), h("th", {}, "Signal"))));
  const tb = h("tbody");
  for (const w of wiresFor(t, s.withPower)) {
    tb.append(h("tr", {}, h("td", {}, w.programmerPin), h("td", {}, w.targetPin), h("td", {}, w.signal.toUpperCase())));
  }
  table.append(tb);

  const notes = h("ul", { cls: "notes" });
  notes.append(h("li", {}, "Unplug the faulty board from USB while wiring. Make all connections with the boards unpowered where possible."));
  for (const n of t.notes) notes.append(h("li", {}, n));
  return [
    h("h2", {}, `Wire the programmer to the ${t.name}`),
    h("p", { cls: "hint" }, "Connect each pin of the programmer board to the matching pin of the faulty board."),
    mapBox, table, powerLabel, notes, checkLabel,
  ];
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

function stepTest(): Node[] {
  const out: Node[] = [
    h("h2", {}, "Test the connection"),
    h("p", { cls: "hint" }, s.withPower
      ? "Power comes from the programmer's 5 V wire. Do not plug in the faulty board's USB cable."
      : "Plug the faulty board into its own USB power source (a charger is fine), then test."),
  ];
  const btn = h("button", { type: "button", cls: "primary", textContent: s.result ? "Test again" : "Test connection", disabled: s.busy });
  btn.dataset.status = "Read the faulty board's chip through the programmer board.";
  btn.addEventListener("click", () => void testConnection());
  out.push(h("div", { cls: "toolbar" }, btn));
  if (s.busy) out.push(h("div", { cls: "busy" }, h("span", { cls: "spinner" }), h("span", {}, "Reading the target chip...")));
  if (s.result) out.push(diagCard(s.result.diagnosis));
  if (s.message) out.push(h("p", { cls: "msg" }, s.message));
  const log = h("details", { cls: "log" }, h("summary", {}, "Technical details"), h("pre", {}, s.log.join("\n")));
  log.dataset.status = "Technical output of the programmer tool. Right-click to copy.";
  log.addEventListener("contextmenu", (e) =>
    showMenu(e.clientX, e.clientY, [{
      label: "Copy log",
      disabled: s.log.length === 0,
      action: () => void navigator.clipboard.writeText(s.log.join("\n")).then(() => setStatus("Log copied.")),
    }]));
  out.push(log);
  return out;
}

async function testConnection(): Promise<void> {
  s.busy = true;
  s.result = null;
  s.message = "";
  s.log = [];
  setStatus("Reading the target chip...");
  render();
  try {
    await runIspTest(s.targetId, s.port, (e) => {
      if (e.event === "line") s.log.push(e.text);
      else {
        s.result = { text: e.result.diagnosis.title, severity: e.result.diagnosis.severity, diagnosis: e.result.diagnosis };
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
    h("p", { cls: "hint" }, "This is what will be done to the chip:"),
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
    out.push(h("div", { cls: "busy" }, h("span", { cls: "spinner" }), h("span", {}, s.stage || "Working...")));
    out.push(h("p", { cls: "hint" }, "Do not unplug anything and do not close the program until this finishes."));
    return out;
  }
  if (s.burnPlan.length === 0) return out;

  const backup = h("input", { type: "checkbox", checked: s.backup });
  backup.addEventListener("change", () => {
    s.backup = backup.checked;
  });
  const backupLabel = h("label", { cls: "choice" }, backup, h("span", {}, "Save a backup of the chip's current contents first (recommended)"));
  backupLabel.dataset.status = "The old contents are saved in the app's backups folder before anything is erased.";
  out.push(backupLabel);

  if (!s.confirmBurn) {
    const b = h("button", { type: "button", cls: "primary", textContent: s.burnResult ? "Try the burn again" : "Burn bootloader" });
    b.dataset.status = "Erase the chip and write the bootloader.";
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
        h("p", {}, "This erases the target chip and replaces its program. The chip is repaired by this step, so its old contents are usually not needed."),
        h("div", { cls: "toolbar" }, yes, no)),
    );
  }
  return out;
}

async function burn(): Promise<void> {
  s.busy = true;
  s.confirmBurn = false;
  s.message = "";
  s.burnResult = null;
  s.stage = "";
  setStatus("Burning the bootloader...");
  render();
  try {
    await runBurn(s.targetId, s.port, s.signature, s.backup, (e) => {
      if (e.event === "stage") {
        s.stage = e.text;
        setStatus(e.text);
        render();
      } else if (e.event === "done") {
        s.burnResult = e.result;
        setStatus(e.result.title);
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

function stepFinish(): Node[] {
  const sel = h("select", { id: "fin-port" });
  sel.dataset.status = "Choose the port of the repaired board.";
  sel.replaceChildren(new Option("Automatic", ""));
  for (const p of ports) sel.append(new Option(`${p.port} - ${p.boardGuess ?? p.name}`, p.port));
  const refresh = h("button", { type: "button", textContent: "Refresh" });
  refresh.addEventListener("click", () => void loadPorts().then(render));
  const check = h("button", { type: "button", cls: "primary", textContent: "Check repaired board", disabled: s.busy });
  check.dataset.status = "Check that the repaired board shows up and its bootloader answers.";
  check.addEventListener("click", () => void checkRepaired(sel.value));
  const out: Node[] = [
    h("h2", {}, "Check the repaired board"),
    h("p", { cls: "hint" }, "Remove the programming wires, then connect the repaired board to the computer with its own USB cable."),
    h("div", { cls: "toolbar" }, h("label", { htmlFor: "fin-port" }, "Port"), sel, refresh, check),
  ];
  if (s.busy) out.push(h("div", { cls: "busy" }, h("span", { cls: "spinner" }), h("span", {}, s.stage || "Working...")));
  const r = s.finish;
  if (r) {
    out.push(diagCard(r.diagnosis));
    const p = r.probe;
    if (r.diagnosis.next === "uploadTest" && r.port && p?.signature && p.programmer && p.baud && ["1E950F", "1E9307"].includes(p.signature)) {
      out.push(blinkPanel({ port: r.port.port, signature: p.signature, programmer: p.programmer, baud: p.baud }));
    }
  }
  return out;
}

async function checkRepaired(port: string): Promise<void> {
  s.busy = true;
  s.finish = null;
  s.stage = "";
  render();
  try {
    await runDiagnosis(port || null, (e) => {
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

async function loadPorts(): Promise<void> {
  try {
    const usb = await detectUsbState();
    ports = usb.kind === "ports" ? usb.ports : [];
  } catch {
    ports = [];
  }
}

export async function initWizard(): Promise<void> {
  root = document.querySelector<HTMLElement>("#wizard") as HTMLElement;
  try {
    s.targets = await listIspTargets();
    await loadPorts();
  } catch (err) {
    s.message = String(err);
  }
  render();
}
