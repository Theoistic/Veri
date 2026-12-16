import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { puzzles } from "../site/puzzles.js";
import { programs } from "../site/programs.js";
import { clues, unpack } from "../site/replay.js";
import { run } from "../site/wasi.js";

function hanoi(states,n) {
  assert.equal(states.length,2**n);
  assert.deepEqual(states[0],Array(n).fill(1));
  assert.deepEqual(states.at(-1),Array(n).fill(3));
  for(let i=1;i<states.length;i++) {
    const prev=states[i-1], next=states[i];
    assert.equal(next.length,n);
    const d=next.findIndex((x,j)=>x!==prev[j]);
    assert.ok(d>=0 && [1,2,3].includes(next[d]));
    assert.ok(next.every((x,j)=>j===d || x===prev[j]));
    assert.ok(prev.slice(0,d).every(x=>x!==prev[d] && x!==next[d]));
  }
}
function latin(board,givens) {
  const n=givens.length;
  const line=row=>assert.deepEqual([...row].sort(),Array.from({length:n},(_,i)=>i+1));
  assert.equal(board.length,n);
  for(const [i,row] of board.entries()) {
    line(row);
    line(board.map(r=>r[i]));
    row.forEach((v,j)=>assert.ok(!givens[i][j]||v===givens[i][j]));
    if(n===9) {
      const col=i%3*3, start=i-i%3;
      line(board.slice(start,start+3).flatMap(r=>r.slice(col,col+3)));
    }
  }
}
export async function checkPuzzles(module,reports) {
  assert.deepEqual(puzzles.map(p=>p.id).sort(),Object.keys(programs).sort());
  const values={};
  async function execute(source) {
    const {report,text}=await run(module,source);
    assert.ok(report.ok,text.slice(0,300));
    assert.ok(report.steps_used<=1_000_000);
    return report;
  }
  for(const p of puzzles) {
    assert.ok(!reports.has(p.id),"Duplicate id "+p.id);
    assert.ok(p.question && p.ask && p.reply, "Missing question or reply for "+p.id);
    assert.doesNotMatch(p.ask+p.reply, /—|\*\*|`|^#/m, "Plain text only in "+p.id);
    const file=await readFile(new URL("../examples/puzzles/"+p.id+".veri",import.meta.url),"utf8");
    assert.equal(p.source,file.replaceAll("\r\n","\n"));
    const report=await execute(p.source);
    reports.set(p.id,report);
    values[p.id]=unpack(report.answer.value);
  }
  const change=async source=>unpack((await execute(source)).answer.value);
  hanoi(values.hanoi,4);
  hanoi(values["hanoi-direct"],10);
  for(const n of [1,2,3,5,6]) {
    const states=await change(programs.hanoi.replace("n = 4","n = "+n));
    hanoi(states,n);
    assert.deepEqual(states,await change(programs["hanoi-direct"].replace("n = 10","n = "+n)));
  }
  for(const n of [7,8,9]) hanoi(await change(programs["hanoi-direct"].replace("n = 10","n = "+n)),n);
  for(const id of ["sudoku","sudoku-hard","latin"]) {
    assert.equal(values[id].length,1);
    latin(values[id][0],clues(programs[id]));
  }
  assert.deepEqual(await change(programs.sudoku.replace("5, 3","5, 5")),[]);
  const blank=programs.sudoku.replace(/\blet board[\s\S]*?\n\]/,s=>s.replace(/[1-9]/g,"0"));
  const two=await change(blank);
  assert.equal(two.length,2);
  assert.notDeepEqual(two[0],two[1]);
  two.forEach(b=>latin(b,clues(blank)));
  assert.equal(values.queens.length,92);
  assert.equal(new Set(values.queens.map(String)).size,92);
  for(const q of values.queens) for(const slope of [-1,0,1])
    assert.equal(new Set(q.map((x,i)=>x+i*slope)).size,8);
  const tour=values.knight;
  assert.equal(new Set(tour).size,25);
  for(let i=1;i<25;i++) {
    const a=tour[i-1]-1,b=tour[i]-1;
    assert.equal(Math.abs((a%5-b%5)*(Math.floor(a/5)-Math.floor(b/5))),2);
  }
  assert.equal(values.river.length,8);
  assert.deepEqual(values.river.at(-1),[1,1,1,1]);
  values.river.forEach(([f,w,g,c],i)=>{
    assert.ok(g===f || (g!==w && g!==c));
    if(!i) return;
    const before=values.river[i-1];
    assert.notEqual(before[0],f);
    const moved=[w,g,c].filter((x,j)=>x!==before[j+1]);
    assert.ok(!moved.length || (moved.length===1 && moved[0]===f));
  });
  assert.deepEqual(values.jugs.map(({a,b})=>[a,b]),[[0,0],[0,5],[3,2],[0,2],[2,0],[2,5],[3,4]]);
  assert.deepEqual(values.maze.path,[1,2,6,10,11,7,8,12,16]);
  assert.deepEqual(values.route.path,["A","B","D"]);
  assert.deepEqual(values.route.total,{amount:90,unit:"km"});
  assert.deepEqual((await change(programs.route.replace("110","45"))).path,["A","D"]);
  assert.deepEqual(values.fastest.path,["A","C","D"]);
  assert.deepEqual(values.fastest.total,{amount:57,unit:"min"});
  assert.deepEqual(values.itinerary,{arrival:"12:30",litres:14.4,cost:21.6});
  assert.deepEqual(values.waypoint,{via:"B",km:19});
  assert.deepEqual(values.timetable,[{train:{depart:"09:25",arrive:"10:10"}}]);
  assert.deepEqual(values.fuel,{litres:27.3,cost:49.14});
  assert.equal(values.transfer,"09:15");
  assert.equal(reports.get("globe").evidence.kind,"estimated");
  const rad=Math.PI/180;
  const km=6371*Math.acos(Math.sin(51.5*rad)*Math.sin(48.86*rad)+
    Math.cos(51.5*rad)*Math.cos(48.86*rad)*Math.cos(2.48*rad));
  assert.ok(Math.abs(Number(reports.get("globe").answer.text.split(" ").at(-1))-km)<0.001);
  assert.deepEqual(values.tour.map(r=>r.trip),[[1,2,4,3,1],[1,3,4,2,1]]);
  assert.deepEqual(values.scheduling.layers,[["lint","test"],["build","review"],["ship"]]);
  assert.equal(values.deadlines,6**3);
  assert.equal(values.magic.length,8);
  for(const {a,b,c,d,e,f,g,h,i} of values.magic)
    assert.ok([a+b+c,d+e+f,g+h+i,a+d+g,b+e+h,c+f+i,a+e+i,c+e+g].every(x=>x===15));
  assert.equal(values.einstein.length,1);
  assert.equal(values.einstein[0].fish,values.einstein[0].german);
  assert.deepEqual(values.logic,[{ana:"dog",ben:"fish",cy:"cat"}]);
  assert.deepEqual(values.liars,[{ana:true,ben:false}]);
  assert.deepEqual(values.seating,[{ada:2,ben:3,cy:4,dan:1}]);
  assert.deepEqual(values.alphametic,[{s:9,e:5,n:6,d:7,m:1,o:0,r:8,y:2}]);
  assert.deepEqual(values.assignment,[{jobs:[2,1,3]}]);
  assert.deepEqual(values.knapsack,[{bag:[1,4]}]);
  assert.deepEqual(values.sequence,[0,1,1,2,3,5,8,13,21,34,55,89,144]);
  for(const [id,want] of Object.entries({cards:"1/425",conditional:"1/33",dicepair:"5/21"}))
    assert.equal(reports.get(id).answer.text,want);
  for (const [num,den] of [["1","3"],["9007199254740993","1"]])
    assert.equal(unpack({type:"number",num,den}),undefined);
  console.log("Checked",puzzles.length,"puzzles and edited inputs.");
}
