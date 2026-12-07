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
