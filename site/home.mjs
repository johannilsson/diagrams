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

// The cat sits on the picture that asks where it should, and sleeps while the source is wrong.
function dress() {
  const cat = canvas.classList.contains("stale") ? "#cat-sleeps" : "#cat-sits";
  annotate(image, drawn, current === "cat" ? cat : undefined);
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
  canvas.classList.toggle("catless", current !== "cat");
  $("too").hidden = current !== "cat";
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

// ---- The cat at the end of the page: it walks in when the reader gets there, lies down and dreams. ----

// What each part of #cat-walks becomes as it lies down: #cat-sleeps, seen from the other side, in
// the same commands. The tail comes down behind it before it goes around.
const LYING = {
  tail: ["M-46 -24Q-62 -22 -66 -10Q-68 -3 -58 -4", "M-44 -12Q-50 -4 -36 -4Q-20 -4 -8 -4"],
  legs: ["M-38 -10L-32 -5", "M-28 -10L-20 -5", "M16 -10L22 -5", "M30 -10L36 -5"],
  body: "M-50 -12Q-48 -30 -33.5 -38.5Q-19 -47 8 -46Q31 -43 40.5 -31.5Q50 -20 46 0Q3 0 -40 0Q-50 0 -50 -12Z",
  head: "M10 -14Q8 -26 12 -42L23 -33Q31 -36 39 -33L50 -42Q54 -26 52 -14Q46 -1 31 -1Q16 -1 10 -14Z",
  face: "M19 -19q4 5 8 0M35 -19q4 5 8 0M28 -11l3 2 3-2",
};
const NUMBER = /-?\d+(?:\.\d+)?/g;

// The path between two with the same commands.
function between(from, to, part) {
  const ends = to.match(NUMBER);
  let i = 0;
  return from.replace(NUMBER, start => +start + (ends[i++] - start) * part);
}

// How far a movement is that goes from `start` to `end`, slow at both.
function eased(now, start, end) {
  const part = Math.min(1, Math.max(0, (now - start) / (end - start)));
  return part * part * (3 - 2 * part);
}

function arrive(cat) {
  const asleep = Array.from(cat.childNodes), walks = document.createElementNS(cat.namespaceURI, "g");
  walks.append(...Array.from($("cat-walks").children, part => part.cloneNode(true)));
  const [tail, { children: legs }, body, head, face] = walks.children;
  const line = face.cloneNode();
  line.setAttribute("d", "M-44 -10Q-30 -18 -8 -7");
  walks.append(line);
  const shapes = new Map([tail, ...legs, body, head, face].map(part => [part, part.getAttribute("d")]));
  const bend = (part, to, far) => part.setAttribute("d", between(shapes.get(part), to, far));
  // Each leg's hip, and how far it has to turn to stand upright: it is drawn in mid-step.
  const hips = Array.from(legs, leg => {
    const [x, y, footX, footY] = shapes.get(leg).match(NUMBER).map(Number);
    return { x, y, upright: Math.atan2(footX - x, footY - y) * 180 / Math.PI };
  });
  const place = cat.getBoundingClientRect(), way = (document.documentElement.clientWidth - place.left) * 120 / place.width;
  // In seconds: the walk, a moment to stand, and lying down.
  const walk = Math.min(5, Math.max(2.4, way / 50)), down = walk + 0.45, end = down + 1.9;
  let began;
  function frame(time) {
    began ??= time;
    const now = (time - began) / 1000;
    if (now >= end) {
      cat.replaceChildren(...asleep);
      cat.classList.add("asleep");
      // The last arrowhead is the end of the dream coming together.
      cat.querySelector(".tip:nth-last-of-type(1)").addEventListener("animationend", () => offer(cat), { once: true });
      return;
    }
    // It slows down to stop. The legs follow the ground it covers, 18 to a step, and the last
    // step ends upright. The body dips as they spread, so that the paws stay on the line.
    const left = way * (1 - Math.min(1, now / walk)) ** 1.5, swing = Math.sin(left * Math.PI / 18);
    walks.setAttribute("transform", `translate(${53 + left} ${120 + 2 * swing * swing}) scale(-1 1)`);
    const sunk = eased(now, down, down + 1.3), bowed = eased(now, down + 0.15, down + 1.6);
    hips.forEach(({ x, y, upright }, i) => {
      bend(legs[i], LYING.legs[i], sunk);
      legs[i].setAttribute("transform", `rotate(${(upright + (i % 2 ? -24 : 24) * swing) * (1 - sunk)} ${x} ${y})`);
    });
    bend(body, LYING.body, sunk);
    bend(head, LYING.head, bowed);
    bend(face, LYING.face, bowed);
    const lowered = eased(now, down, down + 1), around = eased(now, down + 0.9, end);
    tail.setAttribute("d", between(between(shapes.get(tail), LYING.tail[0], lowered), LYING.tail[1], around));
    line.setAttribute("opacity", eased(now, down + 1.3, end));
    requestAnimationFrame(frame);
  }
  cat.replaceChildren(walks);
  cat.classList.remove("away");
  requestAnimationFrame(frame);
}

// Throws the shapes of the dream about, each its own way, and lets them fall into line again.
function scatter(cat) {
  const time = { duration: 3000 }, one = range => (Math.random() * 2 - 1) * range;
  for (const part of cat.querySelectorAll(".piece, .way, .tip")) {
    // From where it is, which is on its way back when the cat is clicked again.
    const { transform, opacity } = getComputedStyle(part);
    for (const old of part.getAnimations()) old.cancel();
    if (part.matches(".piece")) {
      const thrown = `translate(${one(16)}px, ${one(9)}px) rotate(${one(70)}deg)`;
      part.animate([
        { transform, easing: "cubic-bezier(.1, .7, .3, 1)" },
        { transform: thrown, offset: 0.25 },
        { transform: thrown, offset: 0.5, easing: "cubic-bezier(.5, 0, .2, 1)" },
        { transform: "none", offset: 0.8 },
        { transform: "none" },
      ], time);
    } else if (part.matches(".way")) {
      part.animate([
        { opacity, strokeDashoffset: 0 },
        { opacity: 0, strokeDashoffset: 0, offset: 0.04 },
        { opacity: 0, strokeDashoffset: 1, offset: 0.8 },
        { opacity: 1, strokeDashoffset: 1, offset: 0.81 },
        { opacity: 1, strokeDashoffset: 0, offset: 0.95 },
        { opacity: 1, strokeDashoffset: 0 },
      ], time);
    } else {
      part.animate([{ opacity }, { opacity: 0, offset: 0.04 }, { opacity: 0, offset: 0.93 }, { opacity: 1 }], time);
    }
  }
}

// The cat becomes a button once it has dreamt.
function offer(cat) {
  cat.removeAttribute("aria-hidden");
  for (const [name, value] of [["role", "button"], ["tabindex", "0"], ["aria-label", "Scatter the sleeping cat’s dream"]]) cat.setAttribute(name, value);
  cat.addEventListener("click", () => scatter(cat));
  cat.addEventListener("keydown", e => {
    if (e.key !== "Enter" && e.key !== " ") return;
    e.preventDefault();
    scatter(cat);
  });
}

const visitor = document.querySelector(".why .cat");
if (matchMedia("(prefers-reduced-motion: no-preference)").matches) {
  visitor.classList.add("away");
  once(visitor, () => arrive(visitor));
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
