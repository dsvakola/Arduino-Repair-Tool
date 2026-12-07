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
}

export type UsbState =
  | { kind: "noDevice" }
  | { kind: "descriptorFailed"; name: string }
  | { kind: "ports"; ports: PortInfo[] };

export type Operation =
  | { kind: "writeFuse"; name: "lfuse" | "hfuse" | "efuse" | "lock"; value: number }
  | { kind: "writeFlash"; file: string }
  | { kind: "erase" };

export interface JobSpec {
  programmer: string;
  part: string;
  port?: string;
  baud?: number;
  operations?: Operation[];
  noErase?: boolean;
  dryRun?: boolean;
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
  | "failed";

export type AvrdudeEvent =
  | { event: "line"; text: string }
  | { event: "done"; success: boolean; outcome: Outcome; signature: string | null };

export const appInfo = (): Promise<AppInfo> => invoke<AppInfo>("app_info");

export const detectUsbState = (): Promise<UsbState> => invoke<UsbState>("detect_usb_state");

export function runAvrdude(
  job: JobSpec,
  onEvent: (e: AvrdudeEvent) => void,
  expectedSignature?: string,
): Promise<void> {
  const channel = new Channel<AvrdudeEvent>();
  channel.onmessage = onEvent;
  return invoke<void>("run_avrdude", { job, expectedSignature, onEvent: channel });
}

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
  probe: ProbeResult | null;
  r4: R4Info | null;
  diagnosis: Diagnosis;
}

export type DiagEvent =
  | { event: "stage"; text: string }
  | { event: "line"; text: string }
  | { event: "done"; report: DiagReport };

export function runDiagnosis(port: string | null, onEvent: (e: DiagEvent) => void): Promise<void> {
  const channel = new Channel<DiagEvent>();
  channel.onmessage = onEvent;
  return invoke<void>("run_diagnosis", { port, onEvent: channel });
}

export interface Wire {
  signal: "sck" | "miso" | "mosi" | "reset" | "gnd" | "power";
  programmerPin: string;
  targetPin: string;
}

export interface IspTarget {
  id: string;
  name: string;
  part: string;
  wires: Wire[];
  powerWire: Wire;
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

/** Job that loads the ISP programmer sketch onto a healthy Uno-style board. */
export const ispProgrammerJob = (port: string): JobSpec => ({
  programmer: "arduino",
  part: "m328p",
  port,
  baud: 115200,
  operations: [{ kind: "writeFlash", file: "arduinoisp_uno.hex" }],
  noErase: true,
});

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
  | { event: "done"; result: RepairResult };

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

export const getNotice = (): Promise<string> => invoke<string>("get_notice");

/** Opens the Vidyasagar Academy website or e-mail address (the only links the app may open). */
export const openLink = (url: string): Promise<void> => openUrl(url);
