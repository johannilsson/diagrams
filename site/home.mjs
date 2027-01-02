// The playground: draws the source as it is typed, with the renderer the editor uses.
import { pack } from "./links.mjs";
import { annotate } from "./measure.mjs";
import { load } from "./renderer.mjs";

const $ = id => document.getElementById(id);
const input = $("input"), feedback = $("feedback"), canvas = $("canvas");
const paint = document.querySelector(".demo pre"), image = canvas.querySelector("img");
// The least a picture is scaled to: smaller, its text is hard to read, and the pane scrolls.
const LEAST = 0.62;
// What is written in each example, and the last of it that could be drawn.
const drafts = new Map([["cat", paint.textContent]]), drawable = new Map();
let mode = matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
let current = "cat", render, shown, drawn;

const titleOf = text => text.match(/^title: *(.*)/m)?.[1] || "Untitled diagram";
const svgFile = svg => URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));

function say(text, wrong = false) {
  // Set only when it changes, so that a screen reader does not repeat it at every key.
  if (feedback.textContent !== text) feedback.textContent = text;
  feedback.classList.toggle("wrong", wrong);
}

// The cat sits on the picture, and sleeps while the source is wrong.
function dress() {
  annotate(image, drawn, canvas.classList.contains("stale") ? "#cat-sleeps" : "#cat-sits");
}

// Calls `then` the first time that half of `element` is in view.
function once(element, then) {
  const watch = new IntersectionObserver(entries => {
    if (!entries.some(entry => entry.isIntersecting)) return;
    watch.disconnect();
    then();
  }, { threshold: 0.5 });
  watch.observe(element);
}

function draw() {
  const text = input.value;
  const { error, line: wrong } = render(text);
  drafts.set(current, text);
  if (error === undefined) drawable.set(current, text);
  paint.innerHTML = highlight(text).split("\n").map((line, i) =>
    `<span class="line${i + 1 === wrong ? " wrong" : ""}">${line}\n</span>`).join("");
  // Only the message: the source marks the line itself.
  say(error === undefined ? "The picture is up to date" : error.split("\n")[0], error !== undefined);
  $("save").disabled = error !== undefined;
  // While the source is wrong, the last picture stays, faded.
  canvas.classList.toggle("stale", error !== undefined);
  canvas.dataset.mode = mode;
  for (const button of $("themes").children) button.setAttribute("aria-pressed", button.dataset.mode === mode);
  const last = drawable.get(current), { svg } = render(last, mode);
  const [, width, height] = svg.match(/ width="([\d.]+)" height="([\d.]+)"/);
  URL.revokeObjectURL(shown);
  image.src = shown = svgFile(svg);
  for (const [name, size] of [["--wide", width], ["--high", height]]) canvas.style.setProperty(name, `${size * LEAST}px`);
  drawn = svg;
  dress();
  image.alt = $("caption").textContent = titleOf(last);
}

for (const button of $("themes").children) button.onclick = () => {
  mode = button.dataset.mode;
  draw();
};

for (const button of $("choices").children) button.onclick = async () => {
  const { name, hint } = button.dataset;
  if (!drafts.has(name)) {
    $("choices").inert = true;
    try {
      const answer = await fetch(`examples/${name}.diagram`);
      if (!answer.ok) throw new Error(`${name}: ${answer.status}`);
      drafts.set(name, (await answer.text()).trimEnd());
    } catch {
      say("The example did not load. Choose it again.", true);
      return;
    } finally {
      $("choices").inert = false;
      button.focus();
    }
  }
  current = name;
  for (const other of $("choices").children) other.setAttribute("aria-pressed", other === button);
  $("hint").textContent = hint;
  input.value = drafts.get(name);
  canvas.scrollTo(0, 0);
  draw();
};

$("copy").onclick = async () => {
  try {
    await navigator.clipboard.writeText(input.value);
    say("Source copied");
  } catch {
    input.select();
    say("The source is selected: copy it with your device’s own command.");
  }
};

$("save").onclick = () => {
  const link = document.createElement("a");
  link.href = svgFile(render(input.value).svg);
  link.download = `${current}.svg`;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 10000);
};

// The editor opens with what is written here, not the example as it was.
$("expand").onclick = async event => {
  if (!render) return;
  event.preventDefault();
  location.assign($("expand").href.split("#")[0] + await pack(input.value));
};

// The cat at the end of the page walks in when the reader gets there, sits down and falls asleep.
const visitor = document.querySelector(".why .cat");
if (matchMedia("(prefers-reduced-motion: no-preference)").matches) {
  visitor.classList.add("away");
  once(visitor, () => {
    const asleep = Array.from(visitor.childNodes), sits = visitor.firstElementChild.cloneNode();
    sits.setAttribute("href", "#cat-sits");
    const walks = document.createElementNS(visitor.namespaceURI, "g");
    walks.append(...Array.from($("cat-walks").children, part => part.cloneNode(true)));
    walks.setAttribute("class", "walks");
    const way = document.documentElement.clientWidth - visitor.getBoundingClientRect().left;
    visitor.style.setProperty("--way", `${way}px`);
    visitor.style.setProperty("--time", `${Math.min(4, Math.max(1.8, way / 150))}s`);
    visitor.replaceChildren(walks);
    visitor.classList.replace("away", "coming");
    visitor.addEventListener("animationend", e => {
      if (e.target !== visitor) return;
      visitor.replaceChildren(sits);
      visitor.classList.replace("coming", "there");
      setTimeout(() => {
        visitor.replaceChildren(...asleep);
        visitor.classList.replace("there", "asleep");
      }, 1400);
    });
  });
}

try {
  const answer = await fetch("diagrams.wasm");
  if (!answer.ok) throw new Error(`diagrams.wasm: ${answer.status}`);
  render = await load(await answer.arrayBuffer());
  input.value = drafts.get(current);
  input.oninput = draw;
  draw();
  paint.setAttribute("aria-hidden", "true");
  new ResizeObserver(dress).observe(canvas);
  const bare = () => canvas.classList.toggle("bare", !$("measure").checked);
  $("measure").onchange = bare;
  // A browser can bring the box back as it was before a reload.
  bare();
  for (const part of document.querySelectorAll(".demo [hidden]")) part.hidden = false;
} catch (e) {
  // The example and its picture are in the page, and stay.
  say("The renderer did not load. Reload the page to try again.", true);
  console.error(e);
}

// What the layout does by itself is measured too, from the same files the page shows, when the
// reader gets to it.
for (const figure of document.querySelectorAll(".fiddly .marked img")) {
  try {
    const answer = await fetch(figure.src);
    if (!answer.ok) throw new Error(`${figure.src}: ${answer.status}`);
    const svg = await answer.text();
    once(figure, () => new ResizeObserver(() => annotate(figure, svg)).observe(figure));
  } catch (e) {
    // The picture is there without its measurements.
    console.error(e);
  }
}
