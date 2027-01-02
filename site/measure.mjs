// What a drawn picture lines up, read from its SVG: the lines through its boxes, the gaps between
// them, and where a cat can sit. The project page draws these over its pictures; no SVG has them.

const NS = "http://www.w3.org/2000/svg";
const each = (svg, pattern) => [...svg.matchAll(pattern)];
const number = (tag, name) => Number(tag.match(new RegExp(` ${name}="([-\\d.]+)"`))[1]);

function bounds(left, top, right, bottom) {
  return { left, top, right, bottom, x: (left + right) / 2, y: (top + bottom) / 2 };
}

function rect(tag) {
  const x = number(tag, "x"), y = number(tag, "y");
  return bounds(x, y, x + number(tag, "width"), y + number(tag, "height"));
}

// A diamond is four points; a cylinder is two arcs, which reach past their ends by their own height.
function outline(d) {
  const arc = d.match(/^M([\d.]+) ([\d.]+)A[\d.]+ ([\d.]+) 0 0 1 ([\d.]+) [\d.]+V([\d.]+)/)?.slice(1).map(Number);
  if (arc) {
    const [left, top, over, right, bottom] = arc;
    return bounds(left, top - over, right, bottom + over);
  }
  const points = d.match(/[\d.]+/g).map(Number);
  const xs = points.filter((_, i) => i % 2 === 0), ys = points.filter((_, i) => i % 2 === 1);
  return bounds(Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys));
}

// Boxes that share a middle, within what rounding can move it.
function shared(boxes, side) {
  const lines = [];
  for (const box of boxes) {
    const line = lines.find(line => Math.abs(line.at - box[side]) < 0.2);
    if (line) line.boxes.push(box);
    else lines.push({ at: box[side], boxes: [box] });
  }
  return lines;
}

export function measure(svg) {
  const [, width, height] = svg.match(/ viewBox="0 0 ([\d.]+) ([\d.]+)"/).map(Number);
  let boxes = each(svg, /<(rect|path) class="box [^>]*>/g).filter(([tag]) => !tag.includes(" style=")).map(([tag, shape]) =>
    shape === "rect" ? rect(tag) : outline(tag.match(/ d="([^"]*)"/)[1]));
  const stops = each(svg, /<circle class="stop [^>]*>/g).map(([tag]) => {
    const x = number(tag, "cx"), y = number(tag, "cy"), r = number(tag, "r");
    return bounds(x - r, y - r, x + r, y + r);
  });
  // A stack draws its layers in blocks, and only the blocks stand apart.
  if (boxes.length + stops.length === 0) boxes = each(svg, /<rect class="ko ground" [^>]* rx="6"\/>/g).map(([tag]) => rect(tag));
  const all = [...boxes, ...stops];
  const columns = shared(all, "x");
  const gaps = [];
  for (const { boxes: column } of columns) {
    column.sort((a, b) => a.top - b.top);
    for (let i = 1; i < column.length; i++) {
      const above = column[i - 1], below = column[i], size = below.top - above.bottom;
      // Further apart, something else is between them, and the gap is not one that was chosen.
      if (size > 0 && size <= 60) gaps.push({ x: Math.min(above.right, below.right) - 9, top: above.bottom, bottom: below.top, size });
    }
  }
  return { width, height, rows: shared(all, "y").map(l => l.at), columns: columns.map(l => l.at), gaps, seat: seat(svg, boxes, stops) };
}

// The highest place to sit: a box, the group around it, or the track between two stops.
function seat(svg, boxes, stops) {
  if (stops.length > 1) return { x: (stops[0].x + stops[1].x) / 2, y: stops[0].y - 4 };
  const groups = each(svg, /<rect class="grp [^>]*>/g).map(([tag]) => rect(tag));
  const places = [...boxes, ...groups].sort((a, b) => a.top - b.top || b.x - a.x);
  return places.length > 0 ? { x: places[0].x, y: places[0].top } : null;
}

function draw(name, attributes, text) {
  const shape = document.createElementNS(NS, name);
  for (const key in attributes) shape.setAttribute(key, attributes[key]);
  if (text !== undefined) shape.textContent = text;
  return shape;
}

// Draws the measurements of `svg` around `image`, which shows it: the lines under the picture, and the
// numbers, and the cat if there is one, over it. Both are laid out as the image is, by the same rules.
export function annotate(image, svg, cat) {
  const { width, height, rows, columns, gaps, seat } = measure(svg);
  // Each layer is made once and filled again: it fades in when it is new, and not at every key.
  const layer = name => {
    const made = image.parentElement.querySelector(`:scope > .${name}`) ?? draw("svg", { class: name, "aria-hidden": "true" });
    made.setAttribute("viewBox", `0 0 ${width} ${height}`);
    made.replaceChildren();
    return made;
  };
  const under = layer("guides"), over = layer("sizes");
  for (const y of rows) under.append(draw("path", { d: `M-4000 ${y}H4000` }));
  for (const x of columns) under.append(draw("path", { d: `M${x} -4000V4000` }));
  // No line runs through a text that stands outside a box: the ground is laid around it first.
  for (const text of new DOMParser().parseFromString(svg, "image/svg+xml").querySelectorAll("text")) {
    const quiet = document.importNode(text, true);
    quiet.setAttribute("class", "quiet");
    under.append(quiet);
  }
  // Put in its place again, a layer would fade in again.
  if (!under.isConnected) image.before(under);
  if (!over.isConnected) image.parentElement.append(over);
  // A number, and the cat, have one size on the page, whatever the scale of the picture.
  const shown = image.getBoundingClientRect(), scale = Math.min(shown.width / width, shown.height / height) || 1;
  for (const { x, top, bottom, size } of gaps) {
    over.append(draw("path", { d: `M${x} ${top}V${bottom}` }));
    const high = Math.min(12 / scale, size);
    over.append(draw("text", { x: x - 4 / scale, y: (top + bottom) / 2 + high * 0.36, "font-size": high }, Math.round(size * 10) / 10));
  }
  if (cat && seat) {
    const size = Math.min(64, shown.width * 0.14) / scale;
    over.append(draw("use", { href: cat, x: seat.x - size / 2, y: seat.y - size, width: size, height: size }));
  }
}
