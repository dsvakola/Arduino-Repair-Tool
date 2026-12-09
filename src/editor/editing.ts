// Text changes made by the editor's keys and menu: indent, comment, paste clean-up.
// Pure functions, so they can be checked without a window (see editing.check.ts).

/** One change: replace text[from, to) with `insert`, then select selStart..selEnd. */
export interface Edit {
  from: number;
  to: number;
  insert: string;
  selStart: number;
  selEnd: number;
}

/** The Arduino IDE indents with two spaces. */
export const INDENT = "  ";

/** Text from the clipboard as plain sketch text: Windows line ends, tabs and non-breaking
 *  spaces (common in code copied from web pages) become what the editor uses. */
export function normalizePaste(s: string): string {
  return s
    .replace(/\r\n?/g, "\n")
    .replace(/\t/g, INDENT)
    .replace(/ /g, " ")
    .replace(/[​﻿]/g, "");
}

export function lineStart(text: string, pos: number): number {
  return text.lastIndexOf("\n", pos - 1) + 1;
}

export function lineEnd(text: string, pos: number): number {
  const i = text.indexOf("\n", pos);
  return i < 0 ? text.length : i;
}

/** 1-based line and column of a position. */
export function lineCol(text: string, pos: number): { line: number; col: number } {
  let line = 1;
  for (let i = text.indexOf("\n"); i >= 0 && i < pos; i = text.indexOf("\n", i + 1)) line++;
  return { line, col: pos - lineStart(text, pos) + 1 };
}

/** Start position of a 1-based line (the end of the text when the line does not exist). */
export function lineOffset(text: string, line: number): number {
  let pos = 0;
  for (let l = 1; l < line; l++) {
    const i = text.indexOf("\n", pos);
    if (i < 0) return text.length;
    pos = i + 1;
  }
  return pos;
}

/** The whole lines a selection touches. A selection ending at the start of a line leaves
 *  that line out, as in every code editor. */
function block(text: string, start: number, end: number): { from: number; to: number; lines: string[] } {
  const from = lineStart(text, start);
  let e = end;
  if (e > start && text[e - 1] === "\n") e--;
  const to = lineEnd(text, e);
  return { from, to, lines: text.slice(from, to).split("\n") };
}

/** Builds the edit for a block whose lines were changed. With a caret (no selection) the
 *  caret moves with its line's text; a selection grows to the whole changed block. */
function blockEdit(
  start: number,
  end: number,
  b: { from: number; to: number; lines: string[] },
  out: string[],
): Edit {
  const insert = out.join("\n");
  if (start === end) {
    const shift = out[0].length - b.lines[0].length;
    const caret = Math.max(b.from, start + shift);
    return { from: b.from, to: b.to, insert, selStart: caret, selEnd: caret };
  }
  return { from: b.from, to: b.to, insert, selStart: b.from, selEnd: b.from + insert.length };
}

/** Tab with several lines selected: indent every non-empty line. */
export function indentLines(text: string, start: number, end: number): Edit {
  const b = block(text, start, end);
  return blockEdit(start, end, b, b.lines.map((l) => (l.length ? INDENT + l : l)));
}

/** Shift+Tab: remove up to one indent from every line. */
export function outdentLines(text: string, start: number, end: number): Edit {
  const b = block(text, start, end);
  const out = b.lines.map((l) => l.replace(new RegExp(`^ {1,${INDENT.length}}`), ""));
  return blockEdit(start, end, b, out);
}

/** Comment/Uncomment (Ctrl+/): when every non-empty line is a // comment the comment marks
 *  are removed, otherwise "// " is added at the indent of the least indented line. */
export function toggleComment(text: string, start: number, end: number): Edit | null {
  const b = block(text, start, end);
  const used = b.lines.filter((l) => l.trim().length > 0);
  if (used.length === 0) return null;
  let out: string[];
  if (used.every((l) => /^\s*\/\//.test(l))) {
    out = b.lines.map((l) => l.replace(/^(\s*)\/\/ ?/, "$1"));
  } else {
    const indent = Math.min(...used.map((l) => l.length - l.trimStart().length));
    out = b.lines.map((l) => (l.trim().length ? `${l.slice(0, indent)}// ${l.slice(indent)}` : l));
  }
  return blockEdit(start, end, b, out);
}

/** Enter: the new line keeps the indent of the current one, one more after "{". Between
 *  "{" and "}" the brace moves to its own line below the caret. */
export function newLine(text: string, start: number, end: number): Edit {
  const ls = lineStart(text, start);
  const before = text.slice(ls, start);
  const indent = before.slice(0, before.length - before.trimStart().length);
  const opens = before.trimEnd().endsWith("{");
  const rest = text.slice(end, lineEnd(text, end));
  if (opens && rest.trimStart().startsWith("}")) {
    const skip = rest.length - rest.trimStart().length;
    const insert = `\n${indent}${INDENT}\n${indent}`;
    const caret = start + 1 + indent.length + INDENT.length;
    return { from: start, to: end + skip, insert, selStart: caret, selEnd: caret };
  }
  const insert = `\n${indent}${opens ? INDENT : ""}`;
  const caret = start + insert.length;
  return { from: start, to: end, insert, selStart: caret, selEnd: caret };
}

/** "}" typed on a line holding only spaces: the line loses one indent first. */
export function closeBrace(text: string, start: number, end: number): Edit | null {
  if (start !== end) return null;
  const ls = lineStart(text, start);
  const before = text.slice(ls, start);
  if (before.length < INDENT.length || before.trim().length > 0) return null;
  const from = start - INDENT.length;
  return { from, to: start, insert: "}", selStart: from + 1, selEnd: from + 1 };
}

/** Applies an edit to a string (used by the checks; the editor applies edits to the text area). */
export function apply(text: string, e: Edit): string {
  return text.slice(0, e.from) + e.insert + text.slice(e.to);
}
