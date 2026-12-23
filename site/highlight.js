// Colours the source blocks, text and TOML (and the comments in shell blocks), in place.
// The text stays exactly as it was, so the page shows the example files as they are. The
// editor colours its source with the same `highlight`.
const isToml = text => {
  // As `form` in src/source.rs tells them apart.
  const first = text.replace(/^\uFEFF/, "").split("\n").map(l => l.trim()).find(l => l && !l.startsWith("#")) ?? "";
  return /^(\[|[^:=]*=)/.test(first);
};
const highlight = (() => {
  const esc = s => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  const span = (k, s) => s && `<span class="tk-${k}">${esc(s)}</span>`;
  // `->` and `..>` anywhere, a class diagram's arrows between spaces, as src/edge.rs reads them.
  const arrow = /(?<=\s)(?:<\|?|[*o])?(?:--?|\.\.)(?:\|?>|[*o])?(?=\s)|->|\.\.>/;
  const arrows = s => s.split(new RegExp(`(${arrow.source})`)).map((part, i) => (i % 2 ? span("op", part) : esc(part))).join("");
  // An edge's ends, with the texts in quotes there.
  const ends = s => s.split(/(?<=\s)('[^']*'|"[^"]*")(?=\s)/).map((part, i) => (i % 2 ? span("str", part) : arrows(part))).join("");

  // ---- Text. ----
  const words = /^(?:title|theme|background|direction|routing|tone|end|footer|label|tag|panel|group|note(?: +(?:on|over))?|loop|opt|alt|else)(?![\w.-])/;
  // What holds lines of its own. Under anything else, a line goes on with its text.
  const holds = what => /^(?:group|panel|loop|opt|alt|else)\b/.test(what) || !(words.test(what) || arrow.test(what));
  const text = source => {
    let kind = false, within = Infinity;
    return source.split("\n").map(line => {
      const indent = line.search(/\S/);
      if (indent < 0) return esc(line);
      if (/^\s*#(\s|$)/.test(line)) return span("com", line);
      if (!kind) { kind = true; return span("head", line); }
      if (indent > within) return span("str", line);
      const [, space, what, marks = "", colon = "", rest] = line.match(/^(\s*)((?:(?<=\s)(?:'[^']*'|"[^"]*")(?=\s)|[^:[])*)(\[[^\]]*\]?\s*)?(:)?([^]*)$/);
      within = holds(what.trim()) ? Infinity : indent;
      const word = what.match(words)?.[0] ?? "";
      return space + span("key", word) + ends(what.slice(word.length)) + span("lit", marks) + colon + span("str", rest);
    }).join("\n");
  };

  // ---- TOML. ----
  // In a string, an edge's arrow in the ink colour, so an edge shows its shape.
  const str = s => `<span class="tk-str">${arrows(s)}</span>`;
  const rules = [
    ["com", /#.*/y],
    ["str", /"(?:\\.|[^"\\])*"/y],
    ["key", /[A-Za-z0-9_-]+(?=\s*=)/y],
    ["lit", /(?:true|false|-?\d+(?:\.\d+)?)\b/y],
  ];
  const toml = line => {
    const head = line.match(/^(\s*)(\[\[?[A-Za-z0-9_.-]+\]\]?)(\s*(?:#.*)?)$/);
    if (head) return esc(head[1]) + span("head", head[2]) + (head[3].trim() ? span("com", head[3]) : esc(head[3]));
    let out = "", i = 0;
    while (i < line.length) {
      const hit = rules.map(([k, re]) => { re.lastIndex = i; const m = re.exec(line); return m && [k, m[0]]; }).find(Boolean);
      if (hit) { out += hit[0] === "str" ? str(hit[1]) : span(hit[0], hit[1]); i += hit[1].length; } else { out += esc(line[i]); i += 1; }
    }
    return out;
  };

  const shell = line => { const k = line.indexOf("#"); return k < 0 ? esc(line) : esc(line.slice(0, k)) + span("com", line.slice(k)); };
  const lines = each => source => source.split("\n").map(each).join("\n");
  const source = s => (isToml(s) ? lines(toml) : text)(s);
  for (const pre of document.querySelectorAll("pre[data-source], pre[data-parse], pre.sh")) {
    pre.innerHTML = (pre.classList.contains("sh") ? lines(shell) : source)(pre.textContent);
  }
  return source;
})();
