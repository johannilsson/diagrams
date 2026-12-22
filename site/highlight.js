// Colours the TOML blocks (and the comments in shell blocks) in place. The
// text stays exactly as it was, so the page shows the example files as they are. The editor
// colours its source with the same `highlightToml`.
const highlightToml = (() => {
  const esc = s => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  const span = (k, s) => `<span class="tk-${k}">${esc(s)}</span>`;
  // In a string, an edge's arrow in the ink colour, so the short form shows its shape.
  const str = s => `<span class="tk-str">${esc(s).replace(/-&gt;|\.\.&gt;/g, a => `<span class="tk-op">${a}</span>`)}</span>`;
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
  const lines = each => text => text.split("\n").map(each).join("\n");
  for (const pre of document.querySelectorAll("pre[data-source], pre[data-parse], pre.sh")) {
    pre.innerHTML = lines(pre.classList.contains("sh") ? shell : toml)(pre.textContent);
  }
  return lines(toml);
})();
