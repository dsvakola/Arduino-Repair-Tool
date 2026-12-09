// Every window the Rust side opens must have its page in the build and a capability.
// Run with: pnpm test:editor. After `pnpm build` it also checks the dist folder.
import { existsSync, readdirSync, readFileSync } from "node:fs";

let failed = 0;
function check(name: string, ok: boolean): void {
  if (!ok) {
    failed++;
    console.error(`FAIL: ${name}`);
  }
}

const rust = readdirSync("src-tauri/src")
  .filter((f) => f.endsWith(".rs"))
  .map((f) => readFileSync(`src-tauri/src/${f}`, "utf8"))
  .join("\n");
const pages = [...rust.matchAll(/WebviewUrl::App\("([^"]+\.html)"/g)].map((m) => m[1]);
const labels = [...rust.matchAll(/WebviewWindowBuilder::new\([^,]+,\s*(?:"([^"]+)"|([A-Z_]+))/g)].map((m) =>
  m[1] ?? new RegExp(`const ${m[2]}: &str = "([^"]+)"`).exec(rust)?.[1],
);
const vite = readFileSync("vite.config.ts", "utf8");
const caps = readdirSync("src-tauri/capabilities").flatMap(
  (f) => JSON.parse(readFileSync(`src-tauri/capabilities/${f}`, "utf8")).windows as string[],
);
const built = existsSync("dist/index.html");

check("the windows were found in the Rust code", pages.length >= 3 && labels.length === pages.length);
for (const page of ["index.html", ...pages]) {
  check(`${page}: exists`, existsSync(page));
  check(`${page}: is a Vite entry`, vite.includes(`"${page}"`));
  if (built) check(`${page}: is in dist`, existsSync(`dist/${page}`));
}
for (const label of ["main", ...labels]) check(`window "${label}": has a capability`, !!label && caps.includes(label));

if (failed) throw new Error(`${failed} window check(s) failed`);
console.log(`windows: ${pages.length + 1} pages checked${built ? " (and dist)" : ""}`);
