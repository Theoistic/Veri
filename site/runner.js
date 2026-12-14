import { run } from "./wasi.js";

self.onmessage = async ({data}) => {
  try {
    const response = await fetch("./veri.wasm?v=0.2.0-rc2");
    if (!response.ok) throw Error("The interpreter could not be loaded.");
    const module = await WebAssembly.compile(await response.arrayBuffer());
    const start = performance.now();
    const result = await run(module, data);
    self.postMessage({...result, ms: performance.now() - start});
  } catch (error) {
    self.postMessage({error: "Run failed. " + error.message});
  }
};
