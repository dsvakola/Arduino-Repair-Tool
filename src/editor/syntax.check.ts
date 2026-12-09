// Checks of the sketch highlighter. Run with: pnpm test:syntax
import { highlightHtml, tokenize, type TokenKind } from "./syntax.ts";

let failed = 0;
function check(name: string, ok: boolean, detail = ""): void {
  if (!ok) {
    failed++;
    console.error(`FAIL ${name} ${detail}`);
  }
}

function kindsOf(src: string): [TokenKind, string][] {
  return tokenize(src)
    .filter((t) => t.kind !== "plain")
    .map((t) => [t.kind, t.text]);
}

const blink = `#include <Servo.h>
// comment with "quote" and HIGH
void setup() {
  pinMode(LED_BUILTIN, OUTPUT); /* block
  comment */
  Serial.begin(9600);
}

void loop() {
  if (digitalRead(A0) == HIGH) { delay(1000); }
  char c = 'x'; String s = "a\\"b"; float f = 1.5e3;
}
`;

check("round trip", tokenize(blink).map((t) => t.text).join("") === blink);

const k = kindsOf(blink);
const has = (kind: TokenKind, text: string): boolean => k.some(([a, b]) => a === kind && b === text);
check("include directive", has("preproc", "#include"));
check("include path", has("string", "<Servo.h>"));
check("line comment", has("comment", '// comment with "quote" and HIGH'));
check("block comment", has("comment", "/* block\n  comment */"));
check("void is a type", has("type", "void"));
check("setup", has("structure", "setup"));
check("loop", has("structure", "loop"));
check("pinMode", has("func", "pinMode"));
check("Serial", has("func", "Serial"));
check("begin", has("func", "begin"));
check("LED_BUILTIN", has("constant", "LED_BUILTIN"));
check("A0", has("constant", "A0"));
check("if", has("control", "if"));
check("char literal", has("string", "'x'"));
check("escaped string", has("string", '"a\\"b"'));
check("number", has("number", "1.5e3"));
check("String type", has("type", "String"));
check("no colour inside identifiers", !has("constant", "HIGH2") && kindsOf("HIGH2 xHIGH").length === 0);
check("unterminated string stops at line end", kindsOf('"abc\nint')[1]?.[0] === "type");
check("html escaped", highlightHtml("a < b && c > d").startsWith("a &lt; b &amp;&amp; c &gt; d"));
check("trailing line kept", highlightHtml("x\n").endsWith("\n\n "));

if (failed) {
  throw new Error(`${failed} syntax check(s) failed`);
}
console.log("syntax checks passed");
