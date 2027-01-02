// Renders every example with the WebAssembly the editor uses, through the editor's own
// renderer.mjs, and fails unless each is the committed SVG: node web/check.mjs <site>
import { spawnSync } from "node:child_process";
import { copyFile, mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { runInNewContext } from "node:vm";
import { measure } from "../site/measure.mjs";
import { load } from "../site/renderer.mjs";

const site = process.argv[2];
if (!site) {
  console.error("usage: node web/check.mjs <the directory site/build.sh wrote>");
  process.exit(2);
}
const render = await load(await readFile(`${site}/diagrams.wasm`));
const examples = new URL("../examples/", import.meta.url);
const sources = (await readdir(examples)).filter(name => name.endsWith(".diagram"));
const wrong = [];
// A new editor must not reuse a cached parser from an earlier deployment.
const home = await readFile(`${site}/index.html`, "utf8");
const html = await readFile(`${site}/editor.html`, "utf8");
const editor = await readFile(`${site}/editor.mjs`, "utf8");
const version = html.match(/src="editor\.mjs\?v=(\d+)"/)?.[1];
if (!version || !home.includes(`href="editor.html?v=${version}#example=`) || !html.includes(`src="highlight.js?v=${version}"`) ||
    !editor.includes(`from "./renderer.mjs?v=${version}"`) || !editor.includes(`fetch("diagrams.wasm?v=${version}")`)) {
  wrong.push("the editor and its renderer must use the same build version");
}
// So must the home page's playground, which draws with the same renderer.
const playground = await readFile(`${site}/home.mjs`, "utf8");
if (!home.includes(`src="home.mjs?v=${version}"`) || !home.includes(`src="highlight.js?v=${version}"`) ||
    !["./renderer.mjs", "./links.mjs", "./measure.mjs", "diagrams.wasm"].every(file => playground.includes(`"${file}?v=${version}"`))) {
  wrong.push("the home page and its renderer must use the same build version");
}
for (const name of sources) {
  const answer = render(await readFile(new URL(name, examples), "utf8"));
  const committed = await readFile(new URL(name.replace(/diagram$/, "svg"), examples), "utf8");
  if (answer.error !== undefined) wrong.push(`${name}: ${answer.error}`);
  else if (answer.svg !== committed) wrong.push(`${name}: differs from its committed SVG`);
}
for (const scheme of ["light", "dark"]) {
  const { svg } = render("stack\ntitle: t\na: A\n", scheme);
  if (!svg?.includes(`class="diagrams-${scheme}"`)) wrong.push(`the ${scheme} colours alone gave: ${svg}`);
}
// What the project page measures is there in every picture, and is where it is drawn.
for (const name of sources) {
  const { width, height, rows, columns, gaps, seat } = measure(await readFile(new URL(name.replace(/diagram$/, "svg"), examples), "utf8"));
  const inside = [...rows.map(y => y / height), ...columns.map(x => x / width), seat?.x / width, seat?.y / height];
  if (rows.length === 0 || !inside.every(at => at > 0 && at < 1) || !gaps.every(gap => gap.size > 0)) wrong.push(`${name}: measured wrong`);
}
const branches = measure(render("flow\ntitle: t\na [diamond]: A\nb [cylinder]: B\nc: C\nd [round]: D\na -> b\na -> c\na -> d\n").svg);
if (branches.columns.length !== 2 || branches.gaps.length !== 2 || Math.abs(branches.gaps[0].size - branches.gaps[1].size) > 0.1) {
  wrong.push(`three branches measured as ${JSON.stringify(branches)}`);
}
const { error, line } = render("flow\ntitle: é\na: é\na -> zz\n");
if (!error?.startsWith("4:6: ")) wrong.push(`an edge to no node gave: ${error}`);
if (line !== 4) wrong.push(`an edge to no node on line 4 gave line ${line}`);
const placeless = render("stack\ntitle: t\n");
if (placeless.error === undefined || placeless.line !== null) wrong.push(`a stack of nothing gave: ${JSON.stringify(placeless)}`);
// The editor's colours must leave any text as it is, also one with an odd line end pasted in.
const highlighter = await readFile(new URL("../site/highlight.js", import.meta.url), "utf8");
const highlight = runInNewContext(`${highlighter}; highlight`, { document: { querySelectorAll: () => [] } });
for (const text of ["flow\ntitle: a\u2028b\u2029c\na: A\r\n  tag: x\r", "flow\n[", "flow\n\u2028a: b"]) {
  const shown = highlight(text).replace(/<[^>]*>/g, "");
  if (shown !== text) wrong.push(`the highlighter turned ${JSON.stringify(text)} into ${JSON.stringify(shown)}`);
}
// `start` is a word only in a `line`: elsewhere it is an id, with lines of its own under it.
for (const [kind, marked] of [["line", true], ["flow", false]]) {
  const shown = highlight(`${kind}\ntitle: t\nstart: Go\n  note: x\n`);
  if (shown.includes('<span class="tk-key">start</span>') !== marked) wrong.push(`in a ${kind}, the highlighter gave: ${shown}`);
  if (shown.includes('<span class="tk-key">note</span>') === marked) wrong.push(`under \`start\` in a ${kind}, the highlighter gave: ${shown}`);
}
for (const [kind, body, marked] of [["stack", "row\n  a", true], ["stack", "row clients\n  a", true],
  ["stack", "row: Old row", false], ["stack", "row\n  note: old", false], ["line", "row", false]]) {
  const shown = highlight(`${kind}\ntitle: t\n${body}`);
  if (shown.includes('<span class="tk-key">row</span>') !== marked) wrong.push(`unexpected row highlighting: ${shown}`);
}
const edge = highlight("line\ntitle: T\nrow\nb\nrow -> b: first\n  note: last");
if (!edge.includes('<span class="tk-str">  note: last</span>')) wrong.push(`lost edge continuation: ${edge}`);
// The JavaScript in docs/library.md runs as it is written, beside the two files it says to download.
const guide = await readFile(new URL("../docs/library.md", import.meta.url), "utf8");
const program = guide.match(/```js\n([^]*?)```/)?.[1];
const folder = await mkdtemp(join(tmpdir(), "diagrams-"));
for (const file of ["renderer.mjs", "diagrams.wasm"]) await copyFile(`${site}/${file}`, join(folder, file));
await writeFile(join(folder, "draw.mjs"), program ?? "");
const ran = spawnSync(process.execPath, ["draw.mjs"], { cwd: folder, encoding: "utf8" });
await rm(folder, { recursive: true });
if (!ran.stdout.startsWith("<svg")) wrong.push(`the program in docs/library.md gave: ${ran.stdout}${ran.stderr}`);
if (sources.length === 0) wrong.push("no examples found");
if (wrong.length > 0) {
  console.error(wrong.join("\n"));
  process.exit(1);
}
console.log(`${sources.length} examples render as committed`);
