import { openUrl } from "@tauri-apps/plugin-opener";
import { Channel, invoke } from "@tauri-apps/api/core";

export interface AppInfo {
  name: string;
  version: string;
}

export interface PortInfo {
  port: string;
  name: string;
  vid: number | null;
  pid: number | null;
  boardGuess: string | null;
  /** USB serial port of a board. Built-in and Bluetooth ports are never chosen automatically. */
  usb: boolean;
}

export type OtherKind = "r4MinimaBootloader" | "usbChipDfu" | "driverProblem" | "descriptorFailed";

/** A board Windows sees that offers no usable serial port. */
export interface OtherDevice {
  key: string;
  kind: OtherKind;
  name: string;
  vid: number | null;
  pid: number | null;
  problem: number;
}

/** Everything relevant Windows sees; both lists empty means no board at all. */
export interface UsbState {
  ports: PortInfo[];
  others: OtherDevice[];
}

export type Outcome =
  | "ok"
  | "notInSync"
  | "noResponse"
  | "portError"
  | "signatureZero"
  | "signatureFF"
  | "signatureMismatch"
  | "cancelled"
  | "timedOut"
  | "failed";

export const appInfo = (): Promise<AppInfo> => invoke<AppInfo>("app_info");

export const detectUsbState = (): Promise<UsbState> => invoke<UsbState>("detect_usb_state");

export const cancelAvrdude = (): Promise<void> => invoke<void>("cancel_avrdude");

export interface ProbeResult {
  responded: boolean;
  signature: string | null;
  chip: string | null;
  outcome: Outcome;
  attempts: number;
  programmer: string | null;
  baud: number | null;
  blinkSupported: boolean;
}

export type Severity = "ok" | "warning" | "error" | "info";
export type NextAction =
  | "none"
  | "uploadTest"
  | "ispRepair"
  | "changeCable"
  | "closeOtherPrograms"
  | "checkWiring"
  | "replaceChip"
  | "burnBootloader";

export interface Diagnosis {
  severity: Severity;
  title: string;
  cause: string;
  steps: string[];
  next: NextAction;
}

export interface R4Info {
  variant: "minima" | "wifi";
  bootloaderMode: boolean;
}

export interface DiagReport {
  usb: UsbState;
  port: PortInfo | null;
  device: OtherDevice | null;
  probe: ProbeResult | null;
  r4: R4Info | null;
  diagnosis: Diagnosis;
}

export type DiagEvent =
  | { event: "stage"; text: string }
  | { event: "line"; text: string }
  | { event: "done"; report: DiagReport };

/** Checks one board. `port` is a COM port or an OtherDevice key; null means the only board present.
 *  `exclude` is a port never chosen automatically (the programmer board). */
export function runDiagnosis(
  port: string | null,
  exclude: string | null,
  onEvent: (e: DiagEvent) => void,
): Promise<void> {
  const channel = new Channel<DiagEvent>();
  channel.onmessage = onEvent;
  return invoke<void>("run_diagnosis", { port, exclude, onEvent: channel });
}

export interface Wire {
  signal: "sck" | "miso" | "mosi" | "reset" | "gnd";
  programmerPin: string;
  targetPin: string;
}

export interface IspTarget {
  id: string;
  name: string;
  part: string;
  wires: Wire[];
  notes: string[];
  chipReplaceable: boolean;
  burnSupported: boolean;
}

export interface IspTestResult {
  signature: string | null;
  chip: string | null;
  diagnosis: Diagnosis;
}

export type IspEvent =
  | { event: "line"; text: string }
  | { event: "done"; result: IspTestResult };

export const listIspTargets = (): Promise<IspTarget[]> => invoke<IspTarget[]>("list_isp_targets");

export function runIspTest(
  targetId: string,
  port: string,
  onEvent: (e: IspEvent) => void,
): Promise<void> {
  const channel = new Channel<IspEvent>();
  channel.onmessage = onEvent;
  return invoke<void>("run_isp_test", { targetId, port, onEvent: channel });
}

export interface RepairResult {
  success: boolean;
  outcome: Outcome;
  title: string;
  message: string;
  steps: string[];
  backupPath: string | null;
}

export type RepairEvent =
  | { event: "stage"; text: string }
  | { event: "line"; text: string }
  | { event: "progress"; task: string; percent: number }
  | { event: "done"; result: RepairResult };

/** Loads the ISP programmer sketch onto the healthy board through its own bootloader only. */
export function loadIspProgrammer(port: string, onEvent: (e: RepairEvent) => void): Promise<void> {
  const channel = new Channel<RepairEvent>();
  channel.onmessage = onEvent;
  return invoke<void>("load_isp_programmer", { port, onEvent: channel });
}

/** Read-only check that the board on `port` runs the ISP programmer ("ok" when it does). */
export const checkIspProgrammer = (port: string): Promise<Outcome> =>
  invoke<Outcome>("check_isp_programmer", { port });

export const openBackupsFolder = (): Promise<void> => invoke<void>("open_backups_folder");

export const getBurnPlan = (targetId: string, signature: string): Promise<string[]> =>
  invoke<string[]>("get_burn_plan", { targetId, signature });

export function runBurn(
  targetId: string,
  port: string,
  signature: string,
  backup: boolean,
  onEvent: (e: RepairEvent) => void,
): Promise<void> {
  const channel = new Channel<RepairEvent>();
  channel.onmessage = onEvent;
  return invoke<void>("run_burn", { targetId, port, signature, backup, onEvent: channel });
}

export function runBlink(
  port: string,
  signature: string,
  programmer: string,
  baud: number,
  backup: boolean,
  onEvent: (e: RepairEvent) => void,
): Promise<void> {
  const channel = new Channel<RepairEvent>();
  channel.onmessage = onEvent;
  return invoke<void>("run_blink", { port, signature, programmer, baud, backup, onEvent: channel });
}

export function runBlinkR4(
  variant: string,
  port: string | null,
  onEvent: (e: RepairEvent) => void,
): Promise<void> {
  const channel = new Channel<RepairEvent>();
  channel.onmessage = onEvent;
  return invoke<void>("run_blink_r4", { variant, port, onEvent: channel });
}

/** The diagnosed board handed to the code editor. */
export interface EditorTarget {
  port: string | null;
  signature: string | null;
  chip: string | null;
  programmer: string | null;
  baud: number | null;
  r4Variant: "minima" | "wifi" | null;
  boardGuess: string | null;
  /** Set by the back end: the board that fits the diagnosis. */
  boardId?: string | null;
}

/** Opens the code editor window (or brings it to the front) for the diagnosed board. */
export const openEditor = (target: EditorTarget): Promise<void> => invoke<void>("open_editor", { target });

export const editorTarget = (): Promise<EditorTarget | null> => invoke<EditorTarget | null>("editor_target");

export interface BoardInfo {
  id: string;
  name: string;
  fqbn: string;
  signature: string | null;
  r4Variant: "minima" | "wifi" | null;
}

export const listBoards = (): Promise<BoardInfo[]> => invoke<BoardInfo[]>("list_boards");

export interface ToolchainInfo {
  kind: "arduinoCli" | "ide2" | "ide1";
  path: string;
  description: string;
}

/** The Arduino compiler installed on this computer, or null when there is none. */
export const toolchainInfo = (): Promise<ToolchainInfo | null> => invoke<ToolchainInfo | null>("toolchain_info");

export interface SketchFile {
  path: string;
  name: string;
  text: string;
}

/** Shows the Open dialog; null when the user cancels. */
export const sketchOpen = (): Promise<SketchFile | null> => invoke<SketchFile | null>("sketch_open");

/** Saves to a file the user opened or saved before in this window. */
export const sketchSave = (path: string, text: string): Promise<void> => invoke<void>("sketch_save", { path, text });

/** Shows the Save As dialog and saves; null when the user cancels. */
export const sketchSaveAs = (suggested: string, text: string): Promise<SketchFile | null> =>
  invoke<SketchFile | null>("sketch_save_as", { suggested, text });

export const clipboardText = (): Promise<string> => invoke<string>("clipboard_text");

export type Level = "error" | "warning" | "note" | "plain";

export interface EditorResult {
  success: boolean;
  cancelled: boolean;
  title: string;
  message: string;
  summary: string[];
  steps: string[];
  backupPath: string | null;
}

export type EditorEvent =
  | { event: "stage"; text: string }
  | { event: "line"; text: string; level: Level; line: number | null; col: number | null }
  | { event: "progress"; task: string; percent: number }
  | { event: "done"; result: EditorResult };

function editorChannel(onEvent: (e: EditorEvent) => void): Channel<EditorEvent> {
  const channel = new Channel<EditorEvent>();
  channel.onmessage = onEvent;
  return channel;
}

/** Compiles the sketch with the installed Arduino compiler. */
export const verifySketch = (
  boardId: string,
  name: string,
  text: string,
  path: string | null,
  onEvent: (e: EditorEvent) => void,
): Promise<void> => invoke<void>("verify_sketch", { boardId, name, text, path, onEvent: editorChannel(onEvent) });

/** Compiles the sketch, then uploads it to the diagnosed board. */
export const uploadSketch = (
  boardId: string,
  name: string,
  text: string,
  path: string | null,
  backup: boolean,
  onEvent: (e: EditorEvent) => void,
): Promise<void> =>
  invoke<void>("upload_sketch", { boardId, name, text, path, backup, onEvent: editorChannel(onEvent) });

export const cancelEditorJob = (): Promise<void> => invoke<void>("cancel_editor_job");

export const getNotice = (): Promise<string> => invoke<string>("get_notice");

/** Opens the Vidyasagar Academy website or e-mail address (the only links the app may open). */
export const openLink = (url: string): Promise<void> => openUrl(url);

// ------------------------------------------------------------------ windows

/** Opens About as a modal window over the calling window. */
export const openAbout = (): Promise<void> => invoke<void>("open_about");

/** Opens (or brings forward) the Help window at a section. */
export const openHelpWindow = (section?: string): Promise<void> => invoke<void>("open_help", { section: section ?? null });

/** The section the Help window was asked to open at, once. */
export const helpSection = (): Promise<string | null> => invoke<string | null>("help_section");

/** Asked when the main window closes: true when it may close now. */
export const requestQuit = (): Promise<boolean> => invoke<boolean>("request_quit");

/** Ends the program (after the editor asked about unsaved changes). */
export const exitApp = (): Promise<void> => invoke<void>("exit_app");

/** The About window asks for the height its content needs. */
export const aboutFit = (content: number, viewport: number): Promise<void> =>
  invoke<void>("about_fit", { content, viewport });
