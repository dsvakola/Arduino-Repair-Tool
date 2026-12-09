// Arduino sketch syntax colouring with the colours of the Arduino IDE.

/** Arduino functions and Serial methods (orange). */
export const FUNCTIONS: ReadonlySet<string> = new Set([
  "pinMode", "digitalWrite", "digitalRead", "analogRead", "analogWrite", "analogReference",
  "analogReadResolution", "analogWriteResolution", "delay", "delayMicroseconds", "millis", "micros",
  "tone", "noTone", "pulseIn", "pulseInLong", "shiftOut", "shiftIn", "map", "constrain", "min", "max",
  "abs", "pow", "sqrt", "sq", "sin", "cos", "tan", "random", "randomSeed", "attachInterrupt",
  "detachInterrupt", "digitalPinToInterrupt", "interrupts", "noInterrupts", "bit", "bitRead",
  "bitWrite", "bitSet", "bitClear", "lowByte", "highByte", "isAlpha", "isAlphaNumeric", "isDigit",
  "isSpace", "isUpperCase", "isLowerCase", "isPunct", "isHexadecimalDigit", "Serial", "Serial1",
  "Serial2", "Serial3", "SerialUSB", "begin", "end", "print", "println", "available",
  "availableForWrite", "read", "write", "peek", "flush", "find", "findUntil", "parseInt", "parseFloat",
  "readBytes", "readBytesUntil", "readString", "readStringUntil", "setTimeout", "serialEvent",
  "Wire", "SPI", "EEPROM", "Keyboard", "Mouse", "beginTransmission", "endTransmission",
  "requestFrom", "transfer", "attach", "detach", "length", "charAt", "indexOf", "substring",
  "toInt", "toFloat", "trim", "toUpperCase", "toLowerCase", "equals", "concat", "replace",
  "startsWith", "endsWith", "sizeof", "F", "PROGMEM",
]);

/** setup and loop (olive). */
export const STRUCTURE: ReadonlySet<string> = new Set(["setup", "loop"]);

/** Built-in constants (teal). */
export const CONSTANTS: ReadonlySet<string> = new Set([
  "HIGH", "LOW", "INPUT", "OUTPUT", "INPUT_PULLUP", "LED_BUILTIN", "true", "false", "NULL",
  "PI", "HALF_PI", "TWO_PI", "DEG_TO_RAD", "RAD_TO_DEG", "LSBFIRST", "MSBFIRST", "CHANGE",
  "FALLING", "RISING", "DEC", "HEX", "OCT", "BIN", "DEFAULT", "EXTERNAL", "INTERNAL",
  "INTERNAL1V1", "INTERNAL2V56", "SERIAL_8N1",
  ...Array.from({ length: 16 }, (_, i) => `A${i}`),
]);

/** Data types and declaration words (teal). */
export const TYPES: ReadonlySet<string> = new Set([
  "void", "int", "long", "float", "double", "bool", "boolean", "char", "byte", "word", "unsigned",
  "signed", "short", "const", "static", "volatile", "String", "string", "array", "size_t",
  "int8_t", "uint8_t", "int16_t", "uint16_t", "int32_t", "uint32_t", "int64_t", "uint64_t",
  "struct", "class", "enum", "union", "typedef", "auto", "extern", "inline", "register",
  "template", "typename", "namespace", "using", "public", "private", "protected", "virtual",
  "new", "delete", "this", "operator", "constexpr", "nullptr",
]);

/** Control flow words and preprocessor directives (green). */
export const CONTROL: ReadonlySet<string> = new Set([
  "if", "else", "for", "while", "do", "switch", "case", "default", "break", "continue", "return",
  "goto", "try", "catch", "throw",
]);

export type TokenKind =
  | "comment"
  | "string"
  | "number"
  | "preproc"
  | "func"
  | "structure"
  | "constant"
  | "type"
  | "control"
  | "plain";

export interface Token {
  kind: TokenKind;
  text: string;
}

/** Arduino IDE colours of each token kind; "plain" uses the default text colour. */
export const COLOURS: Record<Exclude<TokenKind, "plain">, string> = {
  comment: "#95A5A6",
  string: "#005C5F",
  number: "#434F54",
  preproc: "#728E00",
  func: "#D35400",
  structure: "#5E6D03",
  constant: "#00979C",
  type: "#00979C",
  control: "#728E00",
};

function wordKind(w: string): TokenKind {
  if (STRUCTURE.has(w)) return "structure";
  if (CONTROL.has(w)) return "control";
  if (TYPES.has(w)) return "type";
  if (CONSTANTS.has(w)) return "constant";
  if (FUNCTIONS.has(w)) return "func";
  return "plain";
}

const isIdStart = (c: string): boolean => /[A-Za-z_]/.test(c);
const isId = (c: string): boolean => /[A-Za-z0-9_]/.test(c);
const isDigit = (c: string): boolean => c >= "0" && c <= "9";

/** Splits sketch text into coloured tokens. Joining every token's text gives the input back. */
export function tokenize(src: string): Token[] {
  const out: Token[] = [];
  const push = (kind: TokenKind, text: string): void => {
    const last = out[out.length - 1];
    if (last && last.kind === kind && kind === "plain") last.text += text;
    else out.push({ kind, text });
  };
  let i = 0;
  let lineStart = true;
  let afterInclude = false;
  const n = src.length;
  while (i < n) {
    const c = src[i];
    if (c === "\n") {
      push("plain", c);
      i++;
      lineStart = true;
      afterInclude = false;
      continue;
    }
    if (c === "/" && src[i + 1] === "/") {
      let j = src.indexOf("\n", i);
      if (j < 0) j = n;
      push("comment", src.slice(i, j));
      i = j;
      continue;
    }
    if (c === "/" && src[i + 1] === "*") {
      let j = src.indexOf("*/", i + 2);
      j = j < 0 ? n : j + 2;
      push("comment", src.slice(i, j));
      i = j;
      lineStart = false;
      continue;
    }
    if (c === '"' || c === "'") {
      let j = i + 1;
      while (j < n && src[j] !== c && src[j] !== "\n") j += src[j] === "\\" ? 2 : 1;
      j = Math.min(n, src[j] === c ? j + 1 : j);
      push("string", src.slice(i, j));
      i = j;
      lineStart = false;
      continue;
    }
    if (c === "<" && afterInclude) {
      const j = src.indexOf(">", i);
      const nl = src.indexOf("\n", i);
      if (j > 0 && (nl < 0 || j < nl)) {
        push("string", src.slice(i, j + 1));
        i = j + 1;
        afterInclude = false;
        continue;
      }
    }
    if (c === "#" && lineStart) {
      let j = i + 1;
      while (j < n && (src[j] === " " || src[j] === "\t")) j++;
      while (j < n && isId(src[j])) j++;
      const directive = src.slice(i, j);
      push("preproc", directive);
      afterInclude = /include$/.test(directive);
      i = j;
      lineStart = false;
      continue;
    }
    if (isDigit(c) || (c === "." && isDigit(src[i + 1] ?? ""))) {
      let j = i + 1;
      while (j < n && (isId(src[j]) || src[j] === ".")) j++;
      push("number", src.slice(i, j));
      i = j;
      lineStart = false;
      continue;
    }
    if (isIdStart(c)) {
      let j = i + 1;
      while (j < n && isId(src[j])) j++;
      const w = src.slice(i, j);
      push(wordKind(w), w);
      i = j;
      lineStart = false;
      continue;
    }
    if (c !== " " && c !== "\t" && c !== "\r") lineStart = false;
    push("plain", c);
    i++;
  }
  return out;
}

export function escapeHtml(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/** HTML for the highlight layer behind the text area. */
export function highlightHtml(src: string): string {
  let html = "";
  for (const t of tokenize(src)) {
    const text = escapeHtml(t.text);
    html += t.kind === "plain" ? text : `<span class="tk-${t.kind}">${text}</span>`;
  }
  // A trailing newline needs something after it, or the last empty line is not drawn.
  return `${html}\n `;
}
