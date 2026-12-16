import { samples, topics } from "./examples.js?v=0.2.0";
import { plot } from "./surface.js";
import { drawGraph } from "./graph.js?v=0.2.0";
import { showDocs } from "./docs.js?v=0.2.0-rc2";

import { puzzles, puzzleGallery } from "./puzzles.js?v=0.2.0-rc2";
import { drawPuzzle, stopPlayback } from "./replay.js?v=0.2.0-rc2";

const catalog = [...samples,...puzzles];
const $ = id => document.getElementById(id);
const program = $("program");
const run = $("execute");
const status = $("response");
const drafts = new Map();
let current, worker, timer, transcript;
plot($("surface"));

// Keep the native textarea (selection, undo, IME) over an inert token layer.
const tokens = /--[^\n]*|"(?:[^"\\\n]|\\.)*"?|\b[a-zA-Z_]\w*|\b\d+(?:\.\d+)?/g;
const keywords = new Set(("let define type symbol unit tool check answer prove if find all some count repeat search solve differentiate estimate in where for from until with then else when is otherwise gives of to lowest highest and or not implies div mod contains").split(" "));
function highlight() {
  const source = program.value;
  const lines = source.split("\n");
  $("lines").textContent = lines.map((_,i)=>i+1).join("\n");
  program.parentElement.style.setProperty("--rows", Math.min(14,lines.length));
  const block = document.createDocumentFragment();
  let end = 0;
  for (const m of source.matchAll(tokens)) {
    const text = m[0];
    block.append(source.slice(end,m.index));
    end = m.index + text.length;
    const token = document.createElement("span");
    token.className = text.startsWith("--") ? "comment" : /^["\d]/.test(text) ? "literal"
      : keywords.has(text) ? "kw" : source[end] === "(" ? "fn" : "";
    token.textContent = text;
    block.append(token);
  }
  block.append(source.slice(end)+"\n");
  $("highlight").replaceChildren(block);
  $("reply").classList.toggle("stale", !!current?.puzzle && source !== current.source);
  syncScroll();
}
// Questions and replies are plain text. Blank lines split paragraphs, "1. " or "- "
// lines form lists and blocks of digits and dots are grids.
function prose(body, text) {
  body.replaceChildren();
  for (const block of text.trim().split(/\n\s*\n/)) {
    const lines = block.split("\n");
    const kind = lines.every(l=>/^\d+\. /.test(l)) ? "ol" : lines.every(l=>/^- /.test(l)) ? "ul"
      : lines.every(l=>/^[\d. ]+$/.test(l)) ? "pre" : "p";
    const el = document.createElement(kind);
    if (kind === "ol" || kind === "ul") for (const line of lines) {
      const item = document.createElement("li");
      item.textContent = line.replace(/^(\d+\.|-) /,"");
      el.append(item);
    }
    else el.textContent = block;
    body.append(el);
  }
}
function showTurns(puzzle) {
  $("ask").hidden = $("reply").hidden = !puzzle?.ask;
  if (!puzzle?.ask) return;
  prose($("ask").querySelector("div"), puzzle.ask);
  prose($("reply").querySelector("div"), puzzle.reply);
  $("reply").classList.toggle("stale", program.value !== puzzle.source);
}
function syncScroll() {
  $("highlight").scrollTop = $("lines").scrollTop = program.scrollTop;
  $("highlight").scrollLeft = program.scrollLeft;
}
program.onscroll = syncScroll;
const narrow = window.matchMedia("(max-width:540px)");
function wrapEditor() {
  program.wrap = narrow.matches || $("play").classList.contains("puzzle") ? "soft" : "off";
  syncScroll();
}
narrow.addEventListener("change", wrapEditor);
wrapEditor();
// Match the scrollport even when the OS reserves space for scrollbars.
new ResizeObserver(() => {
  $("highlight").style.width = program.clientWidth+"px";
  $("highlight").style.height = program.clientHeight+"px";
  $("lines").style.height = program.clientHeight+"px";
  syncScroll();
}).observe(program);

function stop() {
  worker?.terminate();
  worker = undefined;
  clearTimeout(timer);
  run.querySelector("span").textContent = "Run";
  run.querySelector("svg").removeAttribute("hidden");
}
function clear(message) {
  stop();
  transcript = "";
  $("copy-result").disabled = true;
  stopPlayback();
  $("graph").hidden = true;
  $("graph").replaceChildren();
  $("stats").textContent = $("evidence").textContent = "";
  status.textContent = message;
}
function render({report,text,ms,error}) {
  stop();
  if (error) return clear(error);
  transcript = text.trimEnd();
  $("copy-result").disabled = false;
  const kind = report.ok ? report.evidence.kind : "error";
  $("evidence").dataset.kind = kind;
  $("evidence").textContent = kind;
  $("stats").textContent = `${report.steps_used.toLocaleString("en-US")} steps  ·  ${ms.toFixed(2)} ms`;
  $("stats").title = "Time for a fresh WASM instance and execution, excluding download and compilation";
  status.replaceChildren();
  const pane = $("graph");
  const puzzle = current.puzzle && report.ok && drawPuzzle(pane, current, report.answer?.value, program.value, source => {
    program.value = source;
    highlight();
    execute();
  });
  if (puzzle || drawGraph(pane,report.answer?.value)) {
    pane.hidden = false;
    if (puzzle) status.textContent = puzzle;
    else {
      const count = report.answer.value.fields.find(f=>f.name==="layers").value.items.length;
      status.textContent = count + (count === 1 ? " dependency layer" : " dependency layers");
    }
    const details = document.createElement("details");
    const summary = document.createElement("summary");
    summary.textContent = "Full result";
    details.append(summary,transcript);
    $("graph").append(details);
  } else {
    const lines = transcript.split("\n");
    for (const [i,line] of lines.entries()) {
      if (i) status.append("\n");
      const label = line.match(/^(answer|prove \d+|check \d+|evidence):\s*/)?.[0] ?? "";
      const prefix = document.createElement("b");
      prefix.textContent = label;
      status.append(prefix,line.slice(label.length));
    }
  }
}
function execute() {
  if (worker) return clear("Stopped.");
  clear("Running…");
  try {
    const task = worker = new Worker("./runner.js?v=0.2.0-rc2", {type:"module"});
    run.querySelector("span").textContent = "Stop";
    run.querySelector("svg").setAttribute("hidden","");
    task.onmessage = e => { if (worker === task) render(e.data); };
    task.onerror = () => { if (worker === task) clear("Could not start the interpreter. Reload and try again."); };
    timer = setTimeout(()=>clear("Stopped after 15 seconds."),15000);
    task.postMessage(program.value);
  } catch (error) {
    clear(error.message);
  }
}
run.onclick = execute;
program.oninput = () => {
  clear("Run to see the updated result.");
  highlight();
};
program.onkeydown = e => {
  if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
    e.preventDefault();
    execute();
  }
};
let notification;
async function copy(text) {
  const feedback = document.querySelector(".feedback");
  try {
    await navigator.clipboard.writeText(text);
    feedback.textContent = "Copied";
  } catch {
    feedback.textContent = "Copy blocked";
  }
  clearTimeout(notification);
  notification = setTimeout(()=>feedback.textContent="",1800);
}
$("duplicate").onclick = () => copy(program.value);
$("copy-result").onclick = () => copy(transcript);
$("restore").onclick = () => {
  drafts.delete(current.id);
  load(current);
};
function load(sample) {
  current = sample;
  program.value = drafts.get(sample.id) ?? sample.source;
  program.scrollTop = program.scrollLeft = 0;
  $("sample").value = sample.id;
  $("question").textContent = sample.question;
  for (const tab of $("tabs").children) {
    const selected = tab.dataset.topic === current.topic;
    tab.setAttribute("aria-pressed",selected);
  }
  highlight();
  clear("Run to see the updated result.");
  if (program.value === sample.source) execute();
}
function select(sample) {
  if (current === sample) return;
  if (current) drafts.set(current.id,program.value);
  load(sample);
}
function filter(topic) {
  for (const b of $("filters").children) b.setAttribute("aria-pressed",b.textContent === topic);
  $("gallery").replaceChildren();
  for (const sample of samples.filter(s=>topic === "All" || s.topic === topic)) {
    const card = document.createElement("a");
    card.href = "#play/"+sample.id;
    for (const [tag,text] of [["span",sample.topic],["h3",sample.title],["p",sample.question]]) {
      const el = document.createElement(tag);
      el.textContent = text;
      card.append(el);
    }
    $("gallery").append(card);
  }
}
for (const topic of ["All",...Object.keys(topics)]) {
  const button = document.createElement("button");
  button.textContent = topic;
  button.onclick = () => filter(topic);
  $("filters").append(button);
  if (topic === "All") continue;
  const tab = document.createElement("button");
  tab.innerHTML = `<svg aria-hidden="true" viewBox="0 0 24 24">${topics[topic]}</svg>${topic}`;
  tab.dataset.topic = topic;
  tab.onclick = () => {
    const sample = samples.find(s=>s.topic === topic);
    if ($("full-tools").hidden) select(sample);
    else location.hash = "#play/"+sample.id;
  };
  $("tabs").append(tab);
}
filter("All");
puzzleGallery($("puzzle-filters"), $("puzzle-gallery"));
for (const sample of [...catalog].sort((a,b)=>a.topic.localeCompare(b.topic))) {
  $("sample").add(new Option(sample.topic + " · " + sample.title, sample.id));
}
$("sample").onchange = () => { location.hash = "#play/"+$("sample").value; };

const menu = document.querySelector(".menu");
function toggleMenu(open) {
  menu.setAttribute("aria-expanded",open);
  $("navigation").classList.toggle("open",open);
}
menu.onclick = () => toggleMenu(menu.getAttribute("aria-expanded") !== "true");
document.addEventListener("keydown",e=>{
  if (e.key === "Escape") toggleMenu(false);
});
function activeLink(page) {
  for (const link of $("navigation").children) {
    if (link.hash === "#"+page) link.setAttribute("aria-current","page");
    else link.removeAttribute("aria-current");
  }
}
const legacy = {
  evidence:"#docs/output", models:"#docs/model-reference", embed:"#docs/embedding",
  compare:"#docs/tour/compared-with-handing-the-model-python", start:"#play"
};
async function route() {
  toggleMenu(false);
  const [path,name,anchor] = location.hash.slice(1).split("/");
  if (Object.hasOwn(legacy,path)) {
    location.replace(legacy[path]);
    return;
  }
  if (path === "main") return;
  const page = ["docs","play","examples","puzzles"].includes(path) ? path : "top";
  const home = page === "top";
  const full = page === "play";
  $("home").hidden = $("below").hidden = !home;
  $("play").hidden = !home && !full;
  $("full-tools").hidden = $("learn").hidden = !full;
  $("play").classList.toggle("full",full);
  for (const id of ["examples","docs","puzzles"]) $(id).hidden = page !== id;
  activeLink(page);
  document.title = page==="top" ? "Veri — A reasoning language for language models" :
    full ? "Playground · Veri" : page[0].toUpperCase()+page.slice(1)+" · Veri";
  if (home || full) {
    const chosen = full && catalog.find(s=>s.id===name);
    select(chosen || (current?.puzzle ? samples[0] : current) || samples[0]);
    const puzzle = full && current.puzzle;
    $("play").classList.toggle("puzzle", !!puzzle);
    wrapEditor();
    $("puzzle-back").hidden = !puzzle;
    $("tabs").hidden = !!puzzle;
    showTurns(puzzle && current);
    const heading = $("full-tools").querySelector("h1");
    const intro = $("full-tools").querySelector("p");
    heading.textContent = puzzle ? current.title : "Playground";
    intro.textContent = puzzle ? current.question : "Choose a program or write your own. Press Ctrl or ⌘ + Enter to run.";
    intro.hidden = !!(puzzle && current.ask);
    document.querySelector("label[for=program]").textContent = puzzle ? "Model’s program" : "Program";
    if (puzzle) {
      activeLink("puzzles");
      document.title = current.title + " · Veri";
    }
    syncScroll();
  }
  if (!full && !home) stopPlayback();
  window.scrollTo(0,0);
  if (page === "docs") await showDocs(name || "quickstart",anchor);
}
window.addEventListener("hashchange",route);
document.addEventListener("click",e=>{
  const link = e.target.closest("a");
  if (!link) return;
  if (link.hash === "#main") {
    e.preventDefault();
    $("main").focus();
    return;
  }
  toggleMenu(false);
  if (link.href === location.href && link.hash) route();
});
route();
