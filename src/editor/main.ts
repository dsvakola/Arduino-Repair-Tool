// Code editor window: write, verify and upload a sketch to the board checked in the main window.
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  exitApp,
  appInfo,
  cancelEditorJob,
  clipboardText,
  editorTarget,
  listBoards,
  sketchOpen,
  sketchSave,
  sketchSaveAs,
  toolchainInfo,
  uploadSketch,
  verifySketch,
  type BoardInfo,
  type EditorEvent,
  type EditorResult,
  type EditorTarget,
  type SketchFile,
  type UsbState,
} from "../api";
import { initHelpKey, openHelp } from "../help/open";
import { initContextMenus, showMenu, type MenuItem } from "../ui/contextmenu";
import { editorPortPresent, portKeys } from "../ui/portselect";
import { watchPorts } from "../ui/portwatch";
import { initStatusBar, setStatus } from "../ui/statusbar";
import {
  closeBrace,
  indentLines,
  lineCol,
  lineEnd,
  lineOffset,
  newLine,
  normalizePaste,
  outdentLines,
  toggleComment,
  type Edit,
} from "./editing";
import { highlightHtml } from "./syntax";
import { DEFAULT_SKETCH } from "./template";

const APP_TITLE = "Code Editor - Arduino Repair Tool";
const DOWNLOAD_URL = "https://www.arduino.cc/en/software";


function el<T extends HTMLElement>(sel: string): T {
  const e = document.querySelector<T>(sel);
  if (!e) throw new Error(`Missing element ${sel}`);
  return e;
}

const ta = el<HTMLTextAreaElement>("#ed-text");
const hl = el<HTMLPreElement>("#ed-hl");
const gutter = el<HTMLElement>("#ed-gutter");
const lines = el<HTMLElement>("#ed-lines");
const out = el<HTMLElement>("#ed-out");
const boardSel = el<HTMLSelectElement>("#ed-board");
const backupBox = el<HTMLInputElement>("#ed-backup");
const progress = el<HTMLProgressElement>("#ed-progress");

let filePath: string | null = null;
let fileName = "";
let savedText = "";
let target: EditorTarget | null = null;
let boards: BoardInfo[] = [];
let busy: "verify" | "upload" | null = null;
let errorLines = new Set<number>();
// Undo/redo depth, kept to enable the Undo and Redo menu items.
let undoDepth = 0;
let redoDepth = 0;

const dirty = (): boolean => ta.value !== savedText;

/** A new sketch is named like the Arduino IDE does: sketch_dec9a.ino. */
function newSketchName(): string {
  const d = new Date();
  const mon = d.toLocaleString("en", { month: "short" }).toLowerCase();
  return `sketch_${mon}${d.getDate()}a.ino`;
}

const stem = (name: string): string => name.replace(/\.(ino|pde)$/i, "");

// ---------- drawing ----------

let lastGutter = "";
let frame = 0;

function scheduleRender(): void {
  if (!frame) frame = requestAnimationFrame(render);
}

function render(): void {
  frame = 0;
  hl.innerHTML = highlightHtml(ta.value);
  renderGutter();
  fitLayers();
  syncScroll();
  updateTitle();
}

function renderGutter(): void {
  const text = ta.value;
  let count = 1;
  for (let i = text.indexOf("\n"); i >= 0; i = text.indexOf("\n", i + 1)) count++;
  const cur = lineCol(text, ta.selectionStart).line;
  const key = `${count}|${cur}|${[...errorLines].join(",")}`;
  if (key === lastGutter) return;
  lastGutter = key;
  const parts: string[] = [];
  for (let i = 1; i <= count; i++) {
    if (errorLines.has(i)) parts.push(`<span class="err">${i}</span>`);
    else if (i === cur) parts.push(`<span class="cur">${i}</span>`);
    else parts.push(String(i));
  }
  lines.innerHTML = parts.join("\n");
}

/** The highlight layer covers exactly the text area's visible part, so both scroll alike. */
function fitLayers(): void {
  const sbw = ta.offsetWidth - ta.clientWidth;
  const sbh = ta.offsetHeight - ta.clientHeight;
  hl.style.right = `${sbw}px`;
  hl.style.bottom = `${sbh}px`;
  lines.style.paddingBottom = `${sbh + 6}px`;
}

function syncScroll(): void {
  hl.scrollTop = ta.scrollTop;
  hl.scrollLeft = ta.scrollLeft;
  gutter.scrollTop = ta.scrollTop;
}

function updateTitle(): void {
  const title = `${dirty() ? "*" : ""}${fileName} - ${APP_TITLE}`;
  if (document.title !== title) {
    document.title = title;
    void getCurrentWindow()
      .setTitle(title)
      .catch(() => undefined);
  }
  const file = el<HTMLElement>("#ed-file");
  file.textContent = `${dirty() ? "*" : ""}${fileName}`;
  file.title = filePath ?? "Not saved yet";
}

function showCaret(): void {
  if (busy) return;
  const text = ta.value;
  const { line, col } = lineCol(text, ta.selectionStart);
  const sel = Math.abs(ta.selectionEnd - ta.selectionStart);
  setStatus(`Line ${line}, Column ${col}${sel ? ` (${sel} selected)` : ""}`);
  renderGutter();
}

// ---------- editing ----------

/** Applies an edit through the browser's own editing, so Undo and Redo include it. */
function applyEdit(e: Edit): void {
  ta.focus();
  ta.setSelectionRange(e.from, e.to);
  const done = e.insert
    ? document.execCommand("insertText", false, e.insert)
    : document.execCommand("delete", false);
  if (!done) {
    ta.setRangeText(e.insert, e.from, e.to, "end");
    ta.dispatchEvent(new Event("input"));
  }
  ta.setSelectionRange(e.selStart, e.selEnd);
}

function insertText(text: string): void {
  const s = ta.selectionStart;
  const caret = s + text.length;
  applyEdit({ from: s, to: ta.selectionEnd, insert: text, selStart: caret, selEnd: caret });
}

/** Replaces the whole text (new or opened file). Undo history starts again. */
function loadText(text: string, name: string, path: string | null): void {
  ta.value = text;
  savedText = text;
  fileName = name;
  filePath = path;
  undoDepth = 0;
  redoDepth = 0;
  errorLines = new Set();
  ta.setSelectionRange(0, 0);
  ta.scrollTop = 0;
  ta.scrollLeft = 0;
  render();
  ta.focus();
}

function selected(): string {
  return ta.value.slice(ta.selectionStart, ta.selectionEnd);
}

async function copySelection(cut: boolean): Promise<void> {
  const text = selected();
  if (!text) return;
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    setStatus("Could not copy to the clipboard.");
    return;
  }
  if (cut) applyEdit({ from: ta.selectionStart, to: ta.selectionEnd, insert: "", selStart: ta.selectionStart, selEnd: ta.selectionStart });
  else ta.focus();
  setStatus(cut ? "Cut to the clipboard." : "Copied to the clipboard.");
}

async function pasteFromMenu(): Promise<void> {
  try {
    const text = normalizePaste(await clipboardText());
    if (!text) {
      setStatus("The clipboard holds no text.");
      ta.focus();
      return;
    }
    insertText(text);
    setStatus(`Pasted ${text.split("\n").length} line(s).`);
  } catch (e) {
    setStatus(String(e));
  }
}

function commentSelection(): void {
  const e = toggleComment(ta.value, ta.selectionStart, ta.selectionEnd);
  if (e) applyEdit(e);
}

function history(cmd: "undo" | "redo"): void {
  ta.focus();
  document.execCommand(cmd);
}

function onKeyDown(e: KeyboardEvent): void {
  const { selectionStart: s, selectionEnd: end, value } = ta;
  const ctrl = e.ctrlKey || e.metaKey;
  if (e.key === "Tab" && !ctrl && !e.altKey) {
    e.preventDefault();
    if (e.shiftKey) applyEdit(outdentLines(value, s, end));
    else if (value.slice(s, end).includes("\n")) applyEdit(indentLines(value, s, end));
    else insertText("  ");
  } else if (e.key === "Enter" && !ctrl && !e.shiftKey && !e.altKey && !e.isComposing) {
    e.preventDefault();
    applyEdit(newLine(value, s, end));
  } else if (e.key === "}" && !ctrl) {
    const edit = closeBrace(value, s, end);
    if (edit) {
      e.preventDefault();
      applyEdit(edit);
    }
  } else if (ctrl && (e.key === "/" || e.code === "Slash")) {
    e.preventDefault();
    commentSelection();
  } else if (ctrl && !e.shiftKey && e.key.toLowerCase() === "y") {
    e.preventDefault();
    history("redo");
  }
}

// ---------- context menu ----------

function editorMenu(x: number, y: number): void {
  const hasSel = ta.selectionStart !== ta.selectionEnd;
  const empty = ta.value.length === 0;
  const items: MenuItem[] = [
    { label: "Undo", shortcut: "Ctrl+Z", disabled: undoDepth === 0, action: () => history("undo") },
    { label: "Redo", shortcut: "Ctrl+Y", disabled: redoDepth === 0, action: () => history("redo") },
    { label: "Cut", shortcut: "Ctrl+X", separator: true, disabled: !hasSel, action: () => void copySelection(true) },
    { label: "Copy", shortcut: "Ctrl+C", disabled: !hasSel, action: () => void copySelection(false) },
    { label: "Paste", shortcut: "Ctrl+V", action: () => void pasteFromMenu() },
    {
      label: "Select All",
      shortcut: "Ctrl+A",
      disabled: empty,
      action: () => {
        ta.focus();
        ta.select();
        showCaret();
      },
    },
    { label: "Comment/Uncomment", shortcut: "Ctrl+/", separator: true, disabled: empty, action: commentSelection },
    { label: "Verify", shortcut: "Ctrl+R", separator: true, disabled: busy !== null, action: () => void run("verify") },
    { label: "Upload", shortcut: "Ctrl+U", disabled: !canUpload(), action: () => void run("upload") },
  ];
  showMenu(x, y, items);
}

function outputMenu(x: number, y: number): void {
  const sel = window.getSelection()?.toString() ?? "";
  const all = out.innerText;
  const copy = (text: string, done: string): void => {
    navigator.clipboard
      .writeText(text)
      .then(() => setStatus(done))
      .catch(() => setStatus("Could not copy to the clipboard."));
  };
  showMenu(x, y, [
    { label: "Copy", shortcut: "Ctrl+C", disabled: !sel, action: () => copy(sel, "Copied to the clipboard.") },
    { label: "Copy all output", disabled: !all.trim(), action: () => copy(all, "Output copied.") },
    { label: "Clear output", separator: true, disabled: busy !== null || !all.trim(), action: clearOutput },
  ]);
}

// ---------- output ----------

function nearBottom(): boolean {
  return out.scrollHeight - out.scrollTop - out.clientHeight < 40;
}

function outLine(text: string, cls: string, line: number | null = null, col: number | null = null): void {
  const stick = nearBottom();
  const d = document.createElement("div");
  d.className = `l-${cls}`;
  d.textContent = text;
  if (line !== null) {
    d.classList.add("jump");
    d.dataset.line = String(line);
    if (col !== null) d.dataset.col = String(col);
    d.title = `Go to line ${line}`;
  }
  out.append(d);
  if (stick) out.scrollTop = out.scrollHeight;
}

function clearOutput(): void {
  out.replaceChildren();
}

function goTo(line: number, col: number | null): void {
  const text = ta.value;
  const start = lineOffset(text, line);
  const end = lineEnd(text, start);
  const pos = col === null ? start : Math.min(end, start + col - 1);
  ta.focus();
  ta.setSelectionRange(pos, col === null ? end : pos);
  const lh = parseFloat(getComputedStyle(ta).lineHeight) || 20;
  const top = (line - 1) * lh;
  if (top < ta.scrollTop || top > ta.scrollTop + ta.clientHeight - 2 * lh) {
    ta.scrollTop = Math.max(0, top - ta.clientHeight / 3);
  }
  syncScroll();
  showCaret();
}

// ---------- board and compiler ----------

/** Upload needs a board found by the check: a port, or an Uno R4 (the Minima has no port). */
const hasBoard = (t: EditorTarget | null): boolean => t !== null && (t.port !== null || t.r4Variant !== null);

/** The checked board was unplugged: no upload until it is checked again in the main window. */
let portGone = false;

function canUpload(): boolean {
  return busy === null && hasBoard(target) && !portGone && boardSel.value !== "";
}

/**
 * Turns Upload off when the checked board's port disappears. Another port is never used:
 * the board has to be checked again in the main window. (An Uno R4 changes its port on its
 * own while uploading, so it is left to the upload itself.)
 */
function checkPort(usb: UsbState): void {
  const p = target?.port ?? null;
  if (portGone || p === null || target?.r4Variant) return;
  if (editorPortPresent(p, portKeys(usb))) return;
  portGone = true;
  el<HTMLElement>("#ed-port").textContent = `Port ${p} - not connected`;
  const msg = `${p} is not connected any more. Connect the board, check it again in the main window, then upload.`;
  outLine(msg, "fail");
  setStatus(msg);
  updateButtons();
}

function applyTarget(t: EditorTarget | null): void {
  target = t;
  const port = el<HTMLElement>("#ed-port");
  if (t?.boardId && boards.some((b) => b.id === t.boardId)) boardSel.value = t.boardId;
  else if (!boardSel.value && boards.length) boardSel.value = boards[0].id;
  if (!hasBoard(t)) {
    port.textContent = "No board to upload to (Verify only)";
  } else if (t?.r4Variant === "minima" && !t.port) {
    port.textContent = "Uno R4 Minima (USB)";
  } else {
    const what = t?.boardGuess ?? t?.chip;
    port.textContent = `Port ${t?.port ?? ""}${what ? ` - ${what}` : ""}`;
  }
  const avr = boards.find((b) => b.id === boardSel.value)?.signature != null;
  backupBox.disabled = !avr;
  updateButtons();
}

function updateButtons(): void {
  const running = busy !== null;
  el<HTMLButtonElement>("#ed-verify").disabled = running;
  const upload = el<HTMLButtonElement>("#ed-upload");
  upload.disabled = !canUpload();
  upload.title = portGone ? "The board is not connected any more. Check it again in the main window." : "";
  el<HTMLButtonElement>("#ed-new").disabled = running;
  el<HTMLButtonElement>("#ed-open").disabled = running;
  boardSel.disabled = running;
  el<HTMLButtonElement>("#ed-cancel").hidden = !running;
}

async function showToolchain(): Promise<void> {
  try {
    const tc = await toolchainInfo();
    if (tc) {
      outLine(`Compiler: ${tc.description} (${tc.path})`, "info");
    } else {
      outLine("No Arduino compiler was found on this computer.", "fail");
      outLine(`Verify and Upload need the Arduino IDE or arduino-cli. Download it from ${DOWNLOAD_URL}, open it once, then try again.`, "info");
    }
  } catch (e) {
    outLine(String(e), "fail");
  }
}

function showResult(r: EditorResult): void {
  outLine(r.title, r.success ? "ok" : r.cancelled ? "info" : "fail");
  if (r.message) outLine(r.message, "info");
  r.steps.forEach((s, i) => outLine(`${i + 1}. ${s}`, "info"));
  if (r.backupPath) outLine(`Backup of the previous program: ${r.backupPath}`, "info");
  setStatus(r.success ? `${r.title}. ${r.summary[0] ?? ""}`.trim() : r.title);
}

async function run(kind: "verify" | "upload"): Promise<void> {
  if (busy) return;
  const boardId = boardSel.value;
  if (!boardId) {
    setStatus("Choose a board first.");
    boardSel.focus();
    return;
  }
  if (kind === "upload" && (!hasBoard(target) || portGone)) {
    setStatus("Check the board in the main window first.");
    return;
  }
  busy = kind;
  updateButtons();
  clearOutput();
  errorLines = new Set();
  lastGutter = "";
  renderGutter();
  progress.hidden = true;
  setStatus(kind === "verify" ? "Compiling..." : "Compiling and uploading...");
  const onEvent = (e: EditorEvent): void => {
    if (e.event === "stage") {
      outLine(e.text, "stage");
      setStatus(e.text);
    } else if (e.event === "line") {
      outLine(e.text, e.level === "plain" ? "plain" : e.level, e.line, e.col);
      if (e.level === "error" && e.line !== null) {
        errorLines.add(e.line);
        renderGutter();
      }
    } else if (e.event === "progress") {
      progress.hidden = false;
      progress.value = e.percent;
      setStatus(`${e.task} ${e.percent}%`);
    } else {
      progress.hidden = true;
      busy = null;
      showResult(e.result);
    }
  };
  const name = stem(fileName);
  try {
    if (kind === "verify") await verifySketch(boardId, name, ta.value, filePath, onEvent);
    else await uploadSketch(boardId, name, ta.value, filePath, backupBox.checked && !backupBox.disabled, onEvent);
  } catch (err) {
    outLine(String(err), "fail");
    setStatus(String(err));
  } finally {
    busy = null;
    progress.hidden = true;
    updateButtons();
  }
}

// ---------- files ----------

let asking: ((answer: "save" | "discard" | "cancel") => void) | null = null;

/** Asks whether to save unsaved changes. True when it is fine to go on. */
async function confirmDiscard(before: string): Promise<boolean> {
  if (!dirty()) return true;
  const dlg = el<HTMLDialogElement>("#ed-ask");
  el<HTMLElement>("#ed-ask-text").textContent = `Do you want to save the changes to ${fileName} before ${before}?`;
  const answer = await new Promise<"save" | "discard" | "cancel">((resolve) => {
    asking = resolve;
    dlg.showModal();
    el<HTMLButtonElement>("#ed-ask-save").focus();
  });
  asking = null;
  dlg.close();
  if (answer === "cancel") return false;
  if (answer === "discard") return true;
  return save();
}

function initAskDialog(): void {
  const dlg = el<HTMLDialogElement>("#ed-ask");
  el<HTMLButtonElement>("#ed-ask-save").addEventListener("click", () => asking?.("save"));
  el<HTMLButtonElement>("#ed-ask-discard").addEventListener("click", () => asking?.("discard"));
  el<HTMLButtonElement>("#ed-ask-cancel").addEventListener("click", () => asking?.("cancel"));
  dlg.addEventListener("cancel", (e) => {
    e.preventDefault();
    asking?.("cancel");
  });
}

async function newSketch(): Promise<void> {
  if (busy || !(await confirmDiscard("starting a new sketch"))) return;
  loadText(DEFAULT_SKETCH, newSketchName(), null);
  setStatus("New sketch.");
}

function opened(f: SketchFile): void {
  loadText(normalizePaste(f.text), f.name, f.path);
  setStatus(`Opened ${f.path}`);
}

async function openSketch(): Promise<void> {
  if (busy || !(await confirmDiscard("opening another sketch"))) return;
  try {
    const f = await sketchOpen();
    if (f) opened(f);
    else ta.focus();
  } catch (e) {
    setStatus(String(e));
  }
}

/** Saves; true when the text is now on disk. */
async function save(): Promise<boolean> {
  if (!filePath) return saveAs();
  const text = ta.value;
  try {
    await sketchSave(filePath, text);
    savedText = text;
    updateTitle();
    setStatus(`Saved ${filePath}`);
    return true;
  } catch (e) {
    setStatus(String(e));
    return false;
  }
}

async function saveAs(): Promise<boolean> {
  const text = ta.value;
  try {
    const f = await sketchSaveAs(fileName, text);
    if (!f) return false;
    filePath = f.path;
    fileName = f.name;
    savedText = text;
    updateTitle();
    setStatus(`Saved ${f.path}`);
    return true;
  } catch (e) {
    setStatus(String(e));
    return false;
  }
}

// ---------- start ----------

function onShortcut(e: KeyboardEvent): void {
  if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
  if (document.querySelector("dialog[open]")) return;
  const k = e.key.toLowerCase();
  const act: Record<string, () => void> = {
    s: () => void (e.shiftKey ? saveAs() : save()),
    o: () => void openSketch(),
    n: () => void newSketch(),
    r: () => void run("verify"),
    u: () => void run("upload"),
  };
  // Ctrl+R would reload the page and Ctrl+P print it; the editor uses or blocks them.
  if (act[k]) {
    e.preventDefault();
    act[k]();
  } else if (k === "p") {
    e.preventDefault();
  }
}

function initSplitter(): void {
  const split = el<HTMLElement>("#ed-split");
  const pane = el<HTMLElement>("#ed-output-pane");
  const main = el<HTMLElement>(".ed-main");
  split.addEventListener("pointerdown", (e) => {
    split.setPointerCapture(e.pointerId);
    split.classList.add("drag");
    setStatus("Drag to resize the output pane.");
  });
  split.addEventListener("pointermove", (e) => {
    if (!split.hasPointerCapture(e.pointerId)) return;
    const r = main.getBoundingClientRect();
    const h = Math.round(r.bottom - e.clientY - split.offsetHeight / 2);
    pane.style.height = `${Math.max(60, Math.min(r.height - 120, h))}px`;
  });
  const end = (e: PointerEvent): void => {
    if (split.hasPointerCapture(e.pointerId)) split.releasePointerCapture(e.pointerId);
    split.classList.remove("drag");
  };
  split.addEventListener("pointerup", end);
  split.addEventListener("pointercancel", end);
}

async function init(): Promise<void> {
  initStatusBar();
  initContextMenus();
  initAskDialog();
  initSplitter();

  ta.addEventListener("input", (e) => {
    const t = (e as InputEvent).inputType;
    if (t === "historyUndo") {
      undoDepth = Math.max(0, undoDepth - 1);
      redoDepth++;
    } else if (t === "historyRedo") {
      redoDepth = Math.max(0, redoDepth - 1);
      undoDepth++;
    } else {
      undoDepth++;
      redoDepth = 0;
    }
    scheduleRender();
    showCaret();
  });
  ta.addEventListener("scroll", syncScroll);
  ta.addEventListener("keydown", onKeyDown);
  ta.addEventListener("keyup", showCaret);
  ta.addEventListener("mouseup", showCaret);
  ta.addEventListener("focus", showCaret);
  ta.addEventListener("paste", (e) => {
    e.preventDefault();
    const text = normalizePaste(e.clipboardData?.getData("text/plain") ?? "");
    if (text) {
      insertText(text);
      setStatus(`Pasted ${text.split("\n").length} line(s).`);
    }
  });
  ta.addEventListener("drop", (e) => {
    // Dropped text is pasted as plain text too.
    const text = e.dataTransfer?.getData("text/plain");
    if (text) {
      e.preventDefault();
      insertText(normalizePaste(text));
    }
  });
  ta.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    e.stopPropagation();
    editorMenu(e.clientX, e.clientY);
  });
  out.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    outputMenu(e.clientX, e.clientY);
  });
  out.addEventListener("click", (e) => {
    const d = (e.target as HTMLElement).closest<HTMLElement>(".jump");
    if (d?.dataset.line) goTo(Number(d.dataset.line), d.dataset.col ? Number(d.dataset.col) : null);
  });
  document.addEventListener("keydown", onShortcut, true);
  new ResizeObserver(() => {
    fitLayers();
    syncScroll();
  }).observe(ta);

  el<HTMLButtonElement>("#ed-verify").addEventListener("click", () => void run("verify"));
  el<HTMLButtonElement>("#ed-upload").addEventListener("click", () => void run("upload"));
  el<HTMLButtonElement>("#ed-help").addEventListener("click", () => void openHelp("editor"));
  initHelpKey(() => "editor");
  el<HTMLButtonElement>("#ed-cancel").addEventListener("click", () => {
    setStatus("Cancelling...");
    void cancelEditorJob();
  });
  el<HTMLButtonElement>("#ed-new").addEventListener("click", () => void newSketch());
  el<HTMLButtonElement>("#ed-open").addEventListener("click", () => void openSketch());
  el<HTMLButtonElement>("#ed-save").addEventListener("click", () => void save());
  el<HTMLButtonElement>("#ed-saveas").addEventListener("click", () => void saveAs());
  el<HTMLButtonElement>("#ed-clear").addEventListener("click", clearOutput);
  boardSel.addEventListener("change", () => applyTarget(target));

  loadText(DEFAULT_SKETCH, newSketchName(), null);

  const win = getCurrentWindow();
  void win.onCloseRequested(async (e) => {
    if (asking) {
      // The save-changes question is already on screen: answer it first.
      e.preventDefault();
      el<HTMLButtonElement>("#ed-ask-save").focus();
      return;
    }
    if (busy) {
      e.preventDefault();
      setStatus("Wait until the compile or upload ends, or press Cancel.");
      return;
    }
    if (!(await confirmDiscard("closing the editor"))) e.preventDefault();
  });

  const [info, list, t] = await Promise.all([
    appInfo().catch(() => null),
    listBoards().catch(() => [] as BoardInfo[]),
    editorTarget().catch(() => null),
  ]);
  if (info) el<HTMLElement>("#status-ver").textContent = `Vidyasagar Academy | v${info.version}`;
  boards = list;
  boardSel.replaceChildren(new Option("Choose a board", ""));
  for (const b of boards) boardSel.append(new Option(b.name, b.id));
  applyTarget(t);
  // The main window is closing: ask about unsaved changes, then end the program.
  void listen("quit-request", async () => {
    if (asking) return;
    if (busy) {
      setStatus("Wait until the compile or upload ends, or press Cancel. Then close the main window again.");
      return;
    }
    if (await confirmDiscard("closing the program")) await exitApp();
  });
  void listen<EditorTarget>("editor-target", (e) => {
    portGone = false;
    applyTarget(e.payload);
    setStatus("Board updated from the main window.");
  });
  void showToolchain();
  watchPorts(checkPort, () => busy !== null, 1500, true);
}

window.addEventListener("DOMContentLoaded", () => void init());
