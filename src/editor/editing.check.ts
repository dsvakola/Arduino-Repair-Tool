// Checks of the editor's text changes. Run with: pnpm test:editor
import {
  apply,
  closeBrace,
  indentLines,
  lineCol,
  lineOffset,
  newLine,
  normalizePaste,
  outdentLines,
  toggleComment,
} from "./editing.ts";

let failed = 0;
function check(name: string, ok: boolean, detail = ""): void {
  if (!ok) {
    failed++;
    console.error(`FAIL ${name} ${detail}`);
  }
}

check("paste normalised", normalizePaste("a\r\n\tb\rc d﻿") === "a\n  b\nc d");

const src = "void loop() {\n  delay(1);\n\n  x();\n}\n";
const all = src.length - 1;

let e = toggleComment(src, 14, 30);
check("comment block", e !== null && apply(src, e).startsWith("void loop() {\n  // delay(1);\n\n  // x();\n}"));
if (e) {
  const commented = apply(src, e);
  const back = toggleComment(commented, e.selStart, e.selEnd);
  check("uncomment block", back !== null && apply(commented, back) === src, JSON.stringify(back));
}
check("comment of empty lines does nothing", toggleComment("\n\n", 0, 1) === null);

e = toggleComment(src, 16, 16);
check("comment caret moves with text", e !== null && e.selStart === 19, JSON.stringify(e));

e = indentLines(src, 0, all);
check("indent keeps empty lines empty", apply(src, e) === "  void loop() {\n    delay(1);\n\n    x();\n  }\n");
const outd = outdentLines(apply(src, e), e.selStart, e.selEnd);
check("outdent undoes indent", apply(apply(src, e), outd) === src);
check("selection ending at line start leaves that line", apply(src, indentLines(src, 0, 14)).startsWith("  void loop() {\n  delay"));

e = newLine("void setup() {}", 14, 14);
check("enter between braces", apply("void setup() {}", e) === "void setup() {\n  \n}" && e.selStart === 17, JSON.stringify(e));
e = newLine("  int a;", 8, 8);
check("enter keeps indent", apply("  int a;", e) === "  int a;\n  " && e.selStart === 11);
e = newLine("if (x) {", 8, 8);
check("enter after brace indents", apply("if (x) {", e) === "if (x) {\n  ");

const cb = closeBrace("  x;\n  ", 7, 7);
check("closing brace outdents", cb !== null && apply("  x;\n  ", cb) === "  x;\n}");
check("closing brace after code is plain", closeBrace("  x;", 4, 4) === null);

check("line and column", JSON.stringify(lineCol(src, 16)) === JSON.stringify({ line: 2, col: 3 }));
check("line offset", lineOffset(src, 2) === 14 && lineOffset(src, 99) === src.length);

if (failed) {
  throw new Error(`${failed} editor check(s) failed`);
}
console.log("editor checks passed");
