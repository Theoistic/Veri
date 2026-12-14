import { readFile } from "node:fs/promises";
import assert from "node:assert/strict";
import { run } from "../site/wasi.js";
import { checkReplay } from "./check-replay.mjs";
import { checkPuzzles } from "./check-puzzles.mjs";
import { samples } from "../site/examples.js";

// Follow the actual module entry points. The documented Python preview
// server can serve .mjs as text/plain on Windows, blocking module execution.
const site = new URL("../site/", import.meta.url);
async function moduleSource(parent, pattern) {
  const path = parent.match(pattern)?.[1];
  assert.ok(path, `Missing browser module reference for ${pattern}`);
  assert.match(path, /^\.\/[\w-]+\.js(?:\?v=[\w.-]+)?$/, "Use .js for browser modules");
  return readFile(new URL(path, site), "utf8");
}
const page = await readFile(new URL("index.html", site), "utf8");
const play = await moduleSource(page, /import\("([^"]+)"\)/);
for (const [path] of play.matchAll(/\.\/[\w-]+\.js(?=\?v=|")/g)) {
  await readFile(new URL(path, site));
}
const worker = await moduleSource(play, /new Worker\("([^"]+)"/);
await moduleSource(worker, /import \{ run \} from "([^"]+)"/);

const wasm = await readFile(new URL("../site/veri.wasm", import.meta.url));
for (const name of ["algebra/factor-quartic", "algebra/solve-fourth", "estimate/estimate-quintic",
                    "search/scheduling", "search/deadlines", "search/capacity", "search/dependency-cycle", "search/probability"]) {
  const read = async ext => (await readFile("corpus/" + name + "." + ext, "utf8")).replaceAll("\r\n", "\n");
  assert.equal((await run(wasm, await read("veri"))).text.trimEnd(), (await read("expected")).trimEnd());
}
assert.match((await run(wasm, 'answer "λ"')).text, /answer: .*λ/);
assert.match((await run(wasm, "answer missing")).text, /unknown name/);
const module = await WebAssembly.compile(wasm);
const reports = new Map();
for (const sample of samples) {
  const { report, text } = await run(module, sample.source);
  assert.equal(report.ok, true, sample.title + " failed: " + text);
  assert.ok(report.steps_used > 0);
  assert.ok(text.includes("evidence: " + report.evidence.kind));
  assert.ok(!reports.has(sample.id), "Duplicate example " + sample.id);
  reports.set(sample.id, report);
}
assert.equal(reports.get("factor").answer.text, "(x - 1) * (x - 2) * (x + 1) * (x + 2)");
assert.equal(reports.get("draw").answer.text, "2/15");
assert.equal(reports.get("counterexample").evidence.kind, "refuted");
assert.equal(reports.get("induction").evidence.kind, "proved");
assert.equal(reports.get("cycle").answer.text, "0");
const capacity = reports.get("capacity");
assert.equal(capacity.answer.text, "no solutions");
assert.equal(capacity.steps_used, 280);
assert.equal(capacity.evidence.text, "exhaustive, 8916100448256 cases");
assert.ok(page.includes(capacity.steps_used + "</strong>interpreter steps"));
assert.ok(page.includes("8,916,100,448,256"));
const graph = reports.get("graphs").answer.value.fields;
const layers = graph.find(field => field.name === "layers").value.items;
assert.deepEqual(layers.map(l => l.items.map(item => item.value)),
                 [["lint","test"],["build","review"],["ship"]]);
await checkPuzzles(module,reports);
checkReplay(reports);
const manual = JSON.parse(await readFile(new URL("manual.json",site), "utf8"));
assert.ok(manual.library.html.includes("dependency_layers("));
for (const source of [page, ...Object.values(manual).map(chapter => chapter.html)]) {
  for (const [,route,id] of source.matchAll(/href="#(docs|play)\/([\w-]+)/g)) {
    assert.ok(route === "docs" ? Object.hasOwn(manual,id) : reports.has(id), "Missing destination " + id);
  }
}
console.log("Browser interpreter passed.", samples.length, "examples and", Object.keys(manual).length, "chapters.");
