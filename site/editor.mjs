// The editor: draws the source as it is typed, and keeps it in the address after `#src=`,
// so a reload or a copied link brings it back. `#example=payment` opens that example.
import { load } from "./renderer.mjs";

const $ = id => document.getElementById(id);
const source = $("source"), paint = $("paint"), problem = $("problem"), examples = $("examples"), scheme = $("scheme");
// The SVG's own <style> would reach the whole page; in a shadow root it styles only itself.
const picture = $("picture").attachShadow({ mode: "open" });

// ---- The address: the source, deflated, in base64url. ----

const through = async (bytes, stream) =>
  new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(stream)).arrayBuffer());

async function pack(text) {
  const bytes = await through(new TextEncoder().encode(text), new CompressionStream("deflate-raw"));
  const binary = Array.from(bytes, b => String.fromCharCode(b)).join("");
  return "#src=" + btoa(binary).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
}

async function unpack(hash) {
  const binary = atob(hash.slice("#src=".length).replaceAll("-", "+").replaceAll("_", "/"));
  const bytes = Uint8Array.from(binary, c => c.charCodeAt(0));
  return new TextDecoder("utf-8", { fatal: true }).decode(await through(bytes, new DecompressionStream("deflate-raw")));
}

// ---- Drawing. ----

const wasm = await fetch("diagrams.wasm").then(answer => {
  if (!answer.ok) throw new Error(`diagrams.wasm: ${answer.status}`);
  return answer.arrayBuffer();
}).catch(e => {
  problem.textContent = `The renderer did not load. ${e.message}`;
  throw e;
});
let render = await load(wasm);
// Where the page shows one pane at a time, as style.css has it.
const phone = matchMedia("(max-width: 760px)");
// The SVG of the source as it is now, or null while the source is wrong.
let svg = null;

// The coloured copy under the text area: a block for each line, which numbers it, with the
// line an error is on marked.
function colour(text, wrong) {
  const lines = highlight(text).split("\n");
  // The newline gives an empty line its height.
  paint.innerHTML = lines.map((line, i) => `<span class="line${i + 1 === wrong ? " wrong" : ""}">${line}\n</span>`).join("");
  paint.parentElement.style.setProperty("--digits", Math.max(2, String(lines.length).length));
}

// An error is its message, then the line it is on with the wrong part marked, which a phone
// leaves out: there the source marks the line too, and has little room.
function complain(error) {
  const [message, ...excerpt] = error.split("\n");
  const rest = document.createElement("span");
  rest.textContent = excerpt.map(line => `\n${line}`).join("");
  problem.replaceChildren(message, ...(excerpt.length > 0 ? [rest] : []));
}

function show(text) {
  let answer;
  try {
    answer = render(text, scheme.value);
  } catch (e) {
    // A crash leaves the instance's memory in any state: the next source gets a new one.
    answer = { error: `The renderer crashed on this source, which is a bug: ${e.message}` };
    load(wasm).then(fresh => { render = fresh; });
  }
  colour(text, answer.line);
  svg = answer.svg ?? null;
  complain(answer.error ?? "");
  // One scheme's colours need its ground, whatever the page's own is.
  $("picture").dataset.scheme = scheme.value;
  // While the source is wrong the last picture stays, faded.
  $("picture").classList.toggle("stale", svg === null);
  $("copy-svg").disabled = $("save-svg").disabled = svg === null;
  if (svg === null) return;
  const drawing = document.importNode(new DOMParser().parseFromString(svg, "image/svg+xml").documentElement, true);
  // It shrinks to fit, but never past legible: then the pane scrolls. A phone shows the whole
  // picture first, however small, and its own size when asked.
  const style = document.createElement("style");
  style.textContent = `svg { display: block; margin: 0 auto; height: auto; max-width: 100%; min-width: ${0.65 * drawing.width.baseVal.value}px }
    @media (max-width: 760px) { svg { min-width: 0 } :host(.full) svg { max-width: none } }`;
  picture.replaceChildren(style, drawing);
  offerFullSize();
}

// ---- One pane at a time, on a phone. ----

function turnTo(pane) {
  $("panes").dataset.show = pane;
  $("show-source").setAttribute("aria-pressed", pane === "source");
  $("show-picture").setAttribute("aria-pressed", pane === "picture");
}

$("show-source").addEventListener("click", () => turnTo("source"));
$("show-picture").addEventListener("click", () => turnTo("picture"));

// Its own size is offered where the picture was shrunk to fit.
function offerFullSize() {
  const drawing = picture.querySelector("svg");
  const shrunk = drawing !== null && drawing.getBoundingClientRect().width < drawing.width.baseVal.value - 1;
  $("full-size").disabled = !shrunk && !$("picture").classList.contains("full");
}
new ResizeObserver(offerFullSize).observe($("picture"));

// Changes between the whole picture and its own size, which keeps the point `x` of the window in view.
function resize(x) {
  if (!phone.matches || $("full-size").disabled) return;
  const pane = $("picture"), drawing = picture.querySelector("svg");
  const before = drawing.getBoundingClientRect();
  const across = (x - before.left) / before.width;
  const full = pane.classList.toggle("full");
  $("full-size").setAttribute("aria-pressed", full);
  const after = drawing.getBoundingClientRect(), middle = pane.getBoundingClientRect().left + pane.clientWidth / 2;
  pane.scrollLeft += after.left + across * after.width - middle;
}

$("full-size").addEventListener("click", () => resize(picture.querySelector("svg").getBoundingClientRect().left));
$("picture").addEventListener("click", event => resize(event.clientX));

// A phone's keyboard covers the page without making it smaller. The page takes the height that is
// left, so the error stays in view above the source, and the line being written is scrolled to.
visualViewport.addEventListener("resize", () => {
  if (!phone.matches || visualViewport.scale > 1.01) return;
  document.documentElement.style.setProperty("--view", `${visualViewport.height}px`);
  scrollTo(0, 0);
  if (document.activeElement !== source) return;
  const line = source.value.slice(0, source.selectionStart).split("\n").length - 1;
  paint.children[line].scrollIntoView({ block: "nearest" });
});

// ---- The source, and keeping the address in step with it. ----

// Counts what changes the source, so that what was started for an older one is dropped.
let turn = 0;
let saving;

function put(text) {
  turn += 1;
  clearTimeout(saving);
  source.value = text;
  show(text);
}

async function save() {
  clearTimeout(saving);
  const now = turn;
  const hash = await pack(source.value);
  if (now === turn) history.replaceState(null, "", hash);
}

async function example(path) {
  const answer = await fetch(path);
  if (!answer.ok) throw new Error(`${path}: ${answer.status}`);
  return answer.text();
}

// The path of the example the address names, or undefined when the list has none by that name.
const named = hash => Array.from(examples.options, option => option.value)
  .find(path => path !== "" && path.split("/").pop() === `${hash.slice("#example=".length)}.diagram`);

// The source or the example in the address, or the first example when there is neither.
async function restore() {
  const now = ++turn;
  clearTimeout(saving);
  let text, path, wrong = "";
  if (location.hash.startsWith("#src=")) {
    text = await unpack(location.hash).catch(() => { wrong = "The source in this link could not be read: it may have been cut short."; });
  } else if (location.hash.startsWith("#example=")) {
    path = named(location.hash);
    if (path === undefined) wrong = "There is no example by the name in this link.";
  }
  text ??= await example(path ?? examples.options[1].value);
  if (now !== turn) return;
  put(text);
  if (wrong !== "") problem.textContent = `${wrong} This is an example instead.`;
}

source.addEventListener("input", () => {
  turn += 1;
  show(source.value);
  clearTimeout(saving);
  // Browsers limit how often the address may change, so not at every key.
  saving = setTimeout(save, 400);
});

// The colours are of the picture, not of the source: the address stays as it is.
scheme.addEventListener("change", () => show(source.value));

examples.addEventListener("change", async () => {
  const path = examples.value;
  examples.value = "";
  await save();
  const now = turn;
  try {
    const text = await example(path);
    const hash = await pack(text);
    if (now !== turn) return;
    // A new entry, so Back returns to what was being written.
    history.pushState(null, "", hash);
    put(text);
  } catch (e) {
    problem.textContent = `The example did not load. ${e.message}`;
  }
});

addEventListener("popstate", restore);

// ---- The buttons. ----

function onCopy(id, text) {
  const button = $(id), label = button.textContent;
  let back;
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(await text());
      button.textContent = "Copied";
    } catch {
      button.textContent = "Could not copy";
    }
    clearTimeout(back);
    back = setTimeout(() => { button.textContent = label; }, 1500);
  });
}

function onSave(id, name, type, text) {
  $(id).addEventListener("click", () => {
    const link = document.createElement("a");
    link.href = URL.createObjectURL(new Blob([text()], { type }));
    link.download = name();
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 10_000);
  });
}

onCopy("copy-link", async () => { await save(); return location.href; });
onCopy("copy-source", () => source.value);
onCopy("copy-svg", () => svg);
onSave("save-source", () => "untitled.diagram", "text/plain", () => source.value);
onSave("save-svg", () => "diagram.svg", "image/svg+xml", () => svg);

await restore();
