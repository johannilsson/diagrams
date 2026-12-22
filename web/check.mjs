// Renders every example with the WebAssembly the editor uses, through the editor's own
// renderer.mjs, and fails unless each is the committed SVG: node web/check.mjs <site>
import { readFile, readdir } from "node:fs/promises";
import { load } from "../site/renderer.mjs";

const site = process.argv[2];
if (!site) {
  console.error("usage: node web/check.mjs <the directory site/build.sh wrote>");
  process.exit(2);
}
const render = await load(await readFile(`${site}/diagrams.wasm`));
const examples = new URL("../examples/", import.meta.url);
const sources = (await readdir(examples)).filter(name => name.endsWith(".toml"));
const wrong = [];
for (const name of sources) {
  const answer = render(await readFile(new URL(name, examples), "utf8"));
  const committed = await readFile(new URL(name.replace(/toml$/, "svg"), examples), "utf8");
  if (answer.error !== undefined) wrong.push(`${name}: ${answer.error}`);
  else if (answer.svg !== committed) wrong.push(`${name}: differs from its committed SVG`);
}
const { error, line } = render('kind = "flow"\ntitle = "é"\nedges = ["a -> zz"]\n[nodes]\na = "A"\n');
if (!error?.startsWith("3:16: ")) wrong.push(`an edge to no node gave: ${error}`);
if (line !== 3) wrong.push(`an edge to no node on line 3 gave line ${line}`);
const placeless = render('kind = "stack"\ntitle = "t"\n');
if (placeless.error === undefined || placeless.line !== null) wrong.push(`a stack of nothing gave: ${JSON.stringify(placeless)}`);
if (sources.length === 0) wrong.push("no examples found");
if (wrong.length > 0) {
  console.error(wrong.join("\n"));
  process.exit(1);
}
console.log(`${sources.length} examples render as committed`);
