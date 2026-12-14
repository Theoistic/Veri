// A minimal in-memory element tree for exercising the replay event handlers
// in the same Node job as WASM. Browser layout is checked separately.
import assert from "node:assert/strict";
import { puzzles } from "../site/puzzles.js";
import { drawPuzzle } from "../site/replay.js";

class Element {
  constructor(tag) {
    this.tag=tag;
    this.children=[];
    this.style={setProperty(){}};
  }
  append(...nodes) { this.children.push(...nodes); }
  replaceChildren(...nodes) { this.children=nodes; }
  setAttribute(name,value) { this[name]=String(value); }
  all() { return [this,...this.children.flatMap(n=>n.all())]; }
  querySelector(tag) { return this.all().find(n=>n.tag===tag); }
  named(label) { return this.all().find(n=>n.textContent===label || n["aria-label"]===label); }
}

export function checkReplay(reports) {
  globalThis.document={
    createElement:tag=>new Element(tag),
    createElementNS:(_,tag)=>new Element(tag),
  };
  try {
    const expected={
      hanoi:"15 moves", "hanoi-direct":"1023 moves", sudoku:"Unique", "sudoku-hard":"Unique",
      latin:"Unique", river:"7 crossings", jugs:"6 moves", queens:"92 arrangements",
      knight:"25 squares", maze:"8 moves", route:"90 km", fastest:"57 min", itinerary:"Trip summary",
      magic:"8 squares", logic:"1 matching", einstein:"german",
    };
    for(const sample of puzzles) {
      const pane=new Element("div");
      pane.previousElementSibling=new Element("div");
      const value=reports.get(sample.id).answer.value;
      let edited;
      const label=drawPuzzle(pane,sample,value,sample.source,newProgram=>edited=newProgram);
      if (expected[sample.id]) assert.ok(label.includes(expected[sample.id]),sample.id);
      else assert.equal(label,undefined);
      const next=pane.named("Next");
      if (next && !next.disabled) {
        const range=pane.querySelector("input");
        next.onclick();
        assert.equal(range.value,1);
        pane.named("Back").onclick();
        assert.equal(range.value,0);
        range.value=range.max;
        range.oninput();
        assert.ok(next.disabled);
      }
      if (sample.id==="hanoi") {
        pane.named(5).onclick();
        assert.ok(edited.includes("let n = 5"));
      }
      if (sample.id==="sudoku") {
        pane.named("Hide solution").onclick();
        const input=pane.named("Row 1 column 2");
        input.value="5";
        input.oninput();
        pane.named("Solve grid").onclick();
        assert.ok(edited.includes("[5, 5, 0"));
        assert.equal(edited.split("let cells")[1],sample.source.split("let cells")[1]);
      }
      if (sample.id==="route") {
        pane.named("A → D in km").value="45";
        pane.querySelector("form").onsubmit({preventDefault(){}});
        assert.ok(edited.includes("75, 45]"));
      }
      // Replacing a puzzle with a scalar answer should use the ordinary transcript.
      assert.equal(drawPuzzle(new Element("div"),sample,{type:"number",num:"42",den:"1"},"answer 42"),undefined);
    }
  } finally {
    delete globalThis.document;
  }
}
