// The app's own diagram code, built for the browser from crates/web. It is asked in JSON and
// answers in JSON, through its memory.
export async function engine(module) {
  // It has a few imports that nothing calls, left by a library it does not use here.
  const imports = {};
  for (const { module: from, name } of WebAssembly.Module.imports(module)) (imports[from] ??= {})[name] = () => { throw new Error(name); };
  const start = async () => (await WebAssembly.instantiate(module, imports)).exports;
  let running = await start();
  return question => {
    if (!running) throw new Error('The editor is starting again.');
    try {
      const asked = new TextEncoder().encode(JSON.stringify(question));
      // Its memory may be another after each call, as it grows.
      const room = running.room(asked.length);
      new Uint8Array(running.memory.buffer, room, asked.length).set(asked);
      const length = running.ask();
      const said = JSON.parse(new TextDecoder().decode(new Uint8Array(running.memory.buffer, running.answer(), length)));
      if (said.fault) throw new Error(said.fault);
      return said;
    } catch (error) {
      // A fault inside it leaves it in no state to go on.
      if (error instanceof WebAssembly.RuntimeError) {
        running = undefined;
        start().then(exports => { running = exports; }, () => {});
      }
      throw error;
    }
  };
}
