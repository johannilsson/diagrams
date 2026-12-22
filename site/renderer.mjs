// The renderer, compiled to WebAssembly from web/src/lib.rs: the same code as the CLI.

// From the bytes of diagrams.wasm to a function that takes a TOML source and gives
// { svg } or, when the source is wrong, { error, line }: the line is counted from 1, and null
// when the error is about no one place.
export async function load(bytes) {
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const wasm = instance.exports;
  return source => {
    const input = new TextEncoder().encode(source);
    // The call comes first: it can grow the memory, which replaces `memory.buffer`.
    const at = wasm.source_buffer(input.length);
    new Uint8Array(wasm.memory.buffer, at, input.length).set(input);
    const drawn = wasm.render() === 1;
    const text = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, wasm.answer(), wasm.answer_len()));
    return drawn ? { svg: text } : { error: text, line: wasm.error_line() || null };
  };
}
