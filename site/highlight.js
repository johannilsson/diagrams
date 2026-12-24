// Colours the source blocks (and the comments in shell blocks), in place.
// The text stays exactly as it was, so the page shows the example files as they are. The
// editor colours its source with the same `highlight`.
const highlight = (() => {
  const esc = s => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  const span = (k, s) => s && `<span class="tk-${k}">${esc(s)}</span>`;
  // `->` and `..>` anywhere, a class diagram's arrows between spaces, as src/edge.rs reads them.
  const arrow = /(?<=\s)(?:<\|?|[*o])?(?:--?|\.\.)(?:\|?>|[*o])?(?=\s)|->|\.\.>/;
  const arrows = s => s.split(new RegExp(`(${arrow.source})`)).map((part, i) => (i % 2 ? span("op", part) : esc(part))).join("");
  // An edge's ends, with the texts in quotes there.
  const ends = s => s.split(/(?<=\s)('[^']*'|"[^"]*")(?=\s)/).map((part, i) => (i % 2 ? span("str", part) : arrows(part))).join("");

  const words = /^(?:title|theme|colors|background|direction|routing|tone|start|end|footer|label|tag|panel|group|note(?: +(?:on|over))?|loop|opt|alt|else)(?![\w.-])/;
  // What holds lines of its own. Under anything else, a line goes on with its text.
  const holds = what => /^(?:colors|group|panel|loop|opt|alt|else)\b/.test(what) || !(words.test(what) || arrow.test(what));
  const source = text => {
    let kind = false, within = Infinity;
    return text.split("\n").map(line => {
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

  const shell = line => { const k = line.indexOf("#"); return k < 0 ? esc(line) : esc(line.slice(0, k)) + span("com", line.slice(k)); };
  const lines = each => text => text.split("\n").map(each).join("\n");
  for (const pre of document.querySelectorAll("pre[data-source], pre[data-parse], pre.sh")) {
    pre.innerHTML = (pre.classList.contains("sh") ? lines(shell) : source)(pre.textContent);
  }
  return source;
})();
