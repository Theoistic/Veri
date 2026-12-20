// Views consume the interpreter's typed answer. The transcript always retains exact values.
// A visual label must round-trip as the same decimal. For a recurring
// rational or long integer, keep the interpreter's exact transcript instead.
function displayNumber({num,den}) {
  const value=Number(num)/Number(den);
  if (den==="1" && Number.isSafeInteger(value)) return value;
  if (!Number.isFinite(value) || num.length>32 || den.length>32) return;
  const [whole,frac=""]=String(value).split(".");
  if (/e/.test(String(value))) return;
  if (BigInt(whole+frac)*BigInt(den)===BigInt(num)*10n**BigInt(frac.length)) return value;
}
export function unpack(v) {
  switch (v?.type) {
    case "list": return v.items.map(unpack);
    case "record": return Object.fromEntries(v.fields.map(f=>[f.name,unpack(f.value)]));
    case "number": return displayNumber(v);
    case "quantity": return {amount:unpack(v.amount),unit:v.unit};
    case "named": return v.name;
    case "time": {
      if (v.second?.num!=="0") return;
      return [v.hour,v.minute].map(n=>String(n).padStart(2,"0")).join(":");
    }
    default: return v?.value;
  }
}
const el = (tag, text, cls) => {
  const node = document.createElement(tag);
  if (text != null) node.textContent = text;
  if (cls) node.className = cls;
  return node;
};
function svg(parent, tag, attrs, label) {
  const node = document.createElementNS("http://www.w3.org/2000/svg",tag);
  for (const [k,v] of Object.entries(attrs)) node.setAttribute(k,v);
  if (label != null) node.textContent = label;
  parent.append(node);
  return node;
}
const mint = "#7ce3c5", gold = "#ffd397", muted = "#93a6b3";
const label = (s,x,y,t,fill=muted) => svg(s,"text",{x,y,fill,"text-anchor":"middle","font-size":14},t);
const canvas = (p,h=200) => svg(p,"svg",{viewBox:"0 0 360 "+h,"aria-hidden":true});
function tower(p,pegs) {
  const s = canvas(p), heights=[0,0,0];
  for (const x of [60,180,300]) {
    svg(s,"path",{d:`M${x} 38V166m-53 0h106`,stroke:"#48616e","stroke-width":5});
    label(s,x,191,(x+60)/120);
  }
  const step = Math.min(23,125/pegs.length);
  for (let i=pegs.length-1; i>=0; i--) {
    const pole=pegs[i]-1, width=21+78*(i+1)/pegs.length;
    svg(s,"rect",{x:60+120*pole-width/2,y:164-step*++heights[pole],width,height:step-2,rx:4,
      fill:[gold,mint,"#8ebeff","#bcafff","#edaa96"][i%5]});
  }
}
function roads(p,{edges,costs,path},step) {
  const s=canvas(p,220), nodes={A:[22,110],B:[180,22],C:[180,198],D:[338,110]};
  edges.forEach(([u,v],i)=>{
    const [x,y]=nodes[u], [a,b]=nodes[v];
    const on = path.some((k,j)=>j<step && u===k && v===path[j+1]);
    const color=on ? mint : "#607986";
    svg(s,"line",{x1:x,y1:y,x2:a,y2:b,stroke:color,"stroke-width":on?4:2});
    const cx=(x+a)/2,cy=(y+b)/2;
    svg(s,"rect",{x:cx-23,y:cy-13,width:46,height:26,rx:5,fill:"#132731"});
    label(s,cx,cy+5,costs[i],on?mint:muted);
  });
  for (const [name,[cx,cy]] of Object.entries(nodes)) {
    svg(s,"circle",{cx,cy,r:18,fill:path.slice(0,step+1).includes(name)?mint:"#7892a1"});
    label(s,cx,cy+5,name,"#0c151d");
  }
}
function maze(p,{edges,path},i) {
  const s=canvas(p,282);
  const x=n=>66+76*((n-1)%4), y=n=>34+70*Math.floor((n-1)/4);
  for (const [a,b] of edges)
    svg(s,"line",{x1:x(a),y1:y(a),x2:x(b),y2:y(b),stroke:"#405662","stroke-width":8});
  svg(s,"polyline",{points:path.slice(0,i+1).map(n=>x(n)+","+y(n)).join(" "),stroke:mint,"stroke-width":6});
  for(let n=1;n<=16;n++) {
    svg(s,"circle",{cx:x(n),cy:y(n),r:19,fill:path[i]===n?gold:"#223846"});
    label(s,x(n),y(n)+5,n,path[i]===n?"#101b23":mint);
  }
}
function grid(p,n,cls="") {
  const board=el("div",null,"board "+cls);
  board.style.setProperty("--size",n);
  p.append(board);
  return board;
}
function squares(p,n,cell) {
  const board=grid(p,n,"checker");
  for(let r=0;r<n;r++) for(let c=0;c<n;c++)
    board.append(el("span",cell(r,c),(r+c)%2?"dark":""));
}

let playback;
let playingButton;
export function stopPlayback() {
  if (playingButton) playingButton.textContent="Play";
  playingButton=undefined;
  clearInterval(playback);
  playback=undefined;
}
function replay(p,count,paint,{first=0,offset=0,noun="Move"}={}) {
  const stage=el("div",null,"stage"),controls=el("div",null,"controls"),caption=el("p",null,"readout");
  const play=el("button","Play"), prev=el("button","Back"), next=el("button","Next"), range=el("input");
  range.type="range";
  range.min=0;
  range.max=count-1;
  range.setAttribute("aria-label",noun);
  caption.setAttribute("aria-live","polite");
  controls.append(play,prev,range,next);
  p.append(stage,caption,controls);
  let step;
  function pause() {
    stopPlayback();
    play.textContent="Play";
  }
  function show(i) {
    step=i;
    stage.replaceChildren();
    range.value=i;
    prev.disabled=i===0;
    next.disabled=i===count-1;
    const note=paint(stage,i);
    caption.textContent=`${noun} ${i+offset} / ${count-1+offset}`+(note?"  ·  "+note:"");
    if(next.disabled) pause();
  }
  prev.onclick=()=>{pause();show(step-1);};
  next.onclick=()=>{pause();show(step+1);};
  range.oninput=()=>{pause();show(+range.value);};
  play.onclick=()=>{
    if (playback) return pause();
    if (step===count-1) show(0);
    playingButton=play;
    play.textContent="Pause";
    playback=setInterval(()=>show(step+1),count>100?160:850);
  };
  show(first);
  controls.hidden=count===1;
}

const list=Array.isArray;
const int=(x,max,min=1)=>Number.isInteger(x)&&x>=min&&x<=max;
const boardPattern=/let board\s*=\s*(\[[\d,\s\[\]]+\])/;
export function clues(source) {
  const match=source.match(boardPattern);
  if (!match) return;
  try { return JSON.parse(match[1]); } catch { return; }
}
function sudoku(p,answers,source,sample,run) {
  const board=clues(source),n=sample.id==="latin"?3:9;
  const valid=(b,min)=>list(b)&&b.length===n&&b.every(r=>list(r)&&r.length===n&&r.every(x=>int(x,n,min)));
  if(!valid(board,0) || !list(answers) || answers.length>2 || !answers.every(b=>valid(b,1))) return;
  const cells=grid(p,n,n===9?"sudoku":"latin");
  // Draw computed digits in their own layer: browsers differ in how they align placeholders.
  const solved=[];
  const inputs=board.flat().map((digit,i)=>{
    const input=el("input"),cell=el("span",null,"cell"),shown=el("span");
    shown.setAttribute("aria-hidden","true");
    solved.push(shown);
    input.setAttribute("aria-label",`Row ${Math.floor(i/n)+1} column ${i%n+1}`);
    input.inputMode="numeric";
    input.maxLength=1;
    input.value=digit||"";
    input.className=digit?"given":"";
    input.onfocus=()=>input.select();
    input.oninput=()=>{
      if (!int(+input.value,n)) input.value="";
      input.className=input.value?"given":"";
      clearSolution();
    };
    cell.append(input,shown);
    cells.append(cell);
    return input;
  });
  const apply=el("button","Solve grid"), toggle=el("button","Hide solution"), other=el("button","Second solution");
  const note=el("p","Edit the clues, then solve. Mint digits are computed.","readout");
  let hidden=false,index=0;
  function display() {
    inputs.forEach((input,i)=>solved[i].textContent=hidden||input.value?"":answers[index]?.[Math.floor(i/n)][i%n]??"");
    toggle.textContent=hidden?"Show solution":"Hide solution";
    other.textContent=index?"First solution":"Second solution";
  }
  function clearSolution() {
    hidden=true;
    display();
    toggle.hidden=other.hidden=true;
    note.textContent="Grid changed. Solve to update the program and result.";
    p.previousElementSibling.textContent="Unsaved grid changes";
    p.querySelector("details")?.setAttribute("hidden","");
  }
  toggle.hidden=!answers.length;
  other.hidden=answers.length!==2;
  toggle.onclick=()=>{hidden=!hidden;display();};
  other.onclick=()=>{index=1-index;hidden=false;display();};
  apply.onclick=()=>{
    const rows=board.map((row,r)=>"  ["+row.map((_,c)=>+inputs[r*n+c].value).join(", ")+"]");
    run(source.replace(boardPattern,"let board = [\n"+rows.join(",\n")+"\n]"));
  };
  display();
  p.append(note,apply,toggle,other);
  if (source.replace(boardPattern,"") !== sample.source.replace(boardPattern,""))
    return answers.length+" boards returned";
  return ["No solution","Unique solution","At least two solutions"][answers.length];
}

// Only offer edits when a plain literal still drives the displayed result.
function costEditor(p,source,answer,run) {
  const pattern=/^let lengths = \[([0-9., ]+)\]$/m;
  const match=source.match(pattern);
  if (!match || match[1].split(",").map(Number).join()!==answer.costs.join()) return;
  const form=el("form",null,"costs");
  const inputs=answer.edges.map(([from,to],i)=>{
    const title=from+" → "+to;
    const label=el("label",title),input=el("input");
    input.type="number";
    input.min=0;
    input.max=99999;
    input.step="any";
    input.required=true;
    input.value=answer.costs[i];
    input.setAttribute("aria-label",title+" in km");
    label.append(input);
    form.append(label);
    return input;
  });
  form.append(el("button","Recalculate"));
  form.onsubmit=e=>{
    e.preventDefault();
    const values=inputs.map(input=>input.value);
    if(values.some(v=>!/^\d+(\.\d+)?$/.test(v))) {
      form.querySelector("small").textContent="Use whole numbers or decimals such as 2.5.";
      return;
    }
    run(source.replace(pattern,"let lengths = ["+values.join(", ")+"]"));
  };
  form.append(el("small"));
  p.append(form);
}

function crossing(p,state) {
  const names=["Farmer","Wolf","Goat","Cabbage"];
  const banks=el("div",null,"banks");
  for (const side of [0,1]) {
    const land=el("div");
    land.append(el("strong",side?"Far bank":"Near bank"));
    names.forEach((name,j)=>land.append(el("span",state[j]===side?name:"–")));
    banks.append(land);
  }
  p.append(banks);
  return "Boat on "+(state[0]?"far":"near")+" bank";
}
function pets(p,solution) {
  const names=["ana","ben","cy"], animals=["cat","dog","fish"];
  const board=grid(p,4,"pet-grid");
  for(const name of ["",...animals]) board.append(el("span",name));
  for(const name of names) {
    board.append(el("span",name));
    for(const a of animals) board.append(el("span",solution[name]===a?"✓":"×",solution[name]===a?"hit":""));
  }
}
function facts(p,entries) {
  const dl=el("dl",null,"facts");
  for (const [k,v] of entries) dl.append(el("dt",k),el("dd",v));
  p.append(dl);
}

export function drawPuzzle(p,sample,raw,source,run) {
  const id=sample.id;
  if (!["list","record"].includes(raw?.type)) return;
  const a=unpack(raw);
  if(!a) return;
  if (id==="sudoku" || id==="sudoku-hard" || id==="latin")
    return sudoku(p,a,source,sample,run);
  if (id==="route" || id==="fastest") {
    const {edges,costs,path,total}=a;
    const vertex=v=>["A","B","C","D"].includes(v);
    // The diamond diagram represents five distinct, left-to-right roads.
    // Other edited topologies fall back to the exact transcript.
    const road=e=>list(e)&&e.length===2&&e.every(vertex)&&["AB","AC","AD","BD","CD"].includes(e.join(""));
    if(!list(path)||!path.length||path.length>4||!path.every(vertex)||
       !list(edges)||edges.length>5||!edges.every(road)||
       new Set(edges.map(String)).size!==edges.length||!list(costs)||
       !costs.every(Number.isFinite)||costs.length!==edges.length||!Number.isFinite(total?.amount)) return;
    replay(p,path.length,(stage,i)=>{
      roads(stage,a,i);
      return path.slice(0,i+1).join(" → ");
    },{first:path.length-1,noun:"Leg"});
    if(id==="route") costEditor(p,source,a,run);
    return path.join(" → ")+"  ·  "+total.amount+" "+total.unit;
  }
  if (id==="maze" && list(a.path)&&a.path.length&&a.path.every(x=>int(x,16))&&
      list(a.edges)&&a.edges.length<=32&&a.edges.every(e=>list(e)&&e.length===2&&e.every(x=>int(x,16)))) {
    replay(p,a.path.length,(s,i)=>{maze(s,a,i);return "Room "+a.path[i];});
    return a.path.length-1+" moves";
  }
  if(id==="itinerary" && typeof a.arrival==="string" && [a.litres,a.cost].every(Number.isFinite)) {
    facts(p,[["Arrival",a.arrival],["Litres",a.litres],["Cost",a.cost]]);
    return "Trip summary";
  }
  if (!list(a)||!a.length) return;
  if ((id==="hanoi"||id==="hanoi-direct") && a.every(row=>list(row)&&int(row.length,12)&&
      row.length===a[0].length&&row.every(v=>int(v,3)))) {
    replay(p,a.length,(s,i)=>{
      const state=a[i];
      tower(s,state);
      if(!i) return "Start";
      const j=state.findIndex((v,k)=>v!==a[i-1][k]);
      return j<0?"":`Disk ${j+1} from ${a[i-1][j]} to ${state[j]}`;
    });
    if (/^let n = \d+$/m.test(source)) {
      const controls=el("div",null,"disk-count");
      controls.append(el("span","Disks"));
      const sizes=id==="hanoi"?[1,2,3,4,5,6]:[5,6,7,8,9,10];
      for (const n of sizes) {
        const b=el("button",n);
        b.setAttribute("aria-pressed",n===a[0].length);
        b.onclick=()=>run(source.replace(/^let n = \d+$/m,"let n = "+n));
        controls.append(b);
      }
      p.append(controls);
    }
    return a[0].length+(a[0].length===1?" disk":" disks")+"  ·  "+(a.length-1)+(a.length===2?" move":" moves");
  }
  if (id==="river" && a.every(r=>list(r)&&r.length===4&&r.every(x=>int(x,1,0)))) {
    replay(p,a.length,(s,i)=>crossing(s,a[i]),{noun:"Crossing"});
    return a.length-1+" crossings";
  }
  if (id==="jugs" && a.every(x=>int(x?.a,3,0)&&int(x?.b,5,0))) {
    replay(p,a.length,(p,i)=>{
      const s=canvas(p);
      [a[i].a,a[i].b].forEach((litres,j)=>{
        const x=63+150*j,h=30*(3+2*j);
        svg(s,"rect",{x,y:160-h,width:84,height:h,rx:5,stroke:muted,"stroke-width":2});
        svg(s,"rect",{x:x+2,y:159-30*litres,width:80,height:30*litres,rx:4,fill:mint});
        label(s,x+42,185,(3+2*j)+" L");
      });
      return a[i].a+" L and "+a[i].b+" L";
    });
    return a.length-1+" moves";
  }
  if (id==="queens" && a.every(row=>list(row)&&int(row.length,12)&&row.every(v=>int(v,row.length)))) {
    replay(p,a.length,(s,i)=>squares(s,a[i].length,(r,c)=>a[i][r]===c+1?"♛":""),{offset:1,noun:"Board"});
    return a.length+" arrangements";
  }
  if (id==="knight" && a.length<=25 && a.every(x=>int(x,25))) {
    replay(p,a.length,(s,i)=>{
      squares(s,5,(r,c)=>{
        const step=a.indexOf(5*r+c+1);
        return step===i?"♞":step>=0&&step<i?step+1:"";
      });
      return "Square "+a[i];
    },{offset:1,noun:"Visit"});
    return a.length+" squares";
  }
  if (id==="magic" && a.every(r=>"abcdefghi".split("").every(k=>int(r?.[k],9)))) {
    replay(p,a.length,(s,i)=>squares(s,3,(r,c)=>a[i]["abcdefghi"[3*r+c]]),{offset:1,noun:"Board"});
    return a.length+" squares";
  }
  if(id==="logic" && a.every(r=>["ana","ben","cy"].every(n=>["cat","dog","fish"].includes(r?.[n])))) {
    replay(p,a.length,(s,i)=>pets(s,a[i]),{offset:1,noun:"Match"});
    return a.length+" matching assignment"+(a.length===1?"":"s");
  }
  if(id==="einstein" && a.length===1 && Object.keys(a[0]??{}).length===25 &&
     Object.values(a[0]).every(v=>int(v,5)) && a[0].fish) {
    const owner=["norwegian","brit","dane","german","swede"].find(k=>a[0][k]===a[0].fish);
    if(!owner) return;
    facts(p,[1,2,3,4,5].map(i=>["House "+i,Object.keys(a[0]).filter(k=>a[0][k]===i).join(", ")]));
    return "Fish owner · "+owner;
  }
}

// Illustrations for the featured cards. Replay frames always use live results.
export function preview(parent,id,source) {
  const p=el("div",null,"preview");
  p.setAttribute("aria-hidden","true");
  if (id==="hanoi") tower(p,[2,3,3,1]);
  else if (id==="sudoku") {
    const board=grid(p,9,"sudoku");
    for (const n of clues(source).flat())
      board.append(el("b",n||""));
  } else if (id==="route") roads(p,{edges:[["A","B"],["B","D"],["A","C"],["C","D"],["A","D"]],
    costs:[40,50,30,75,110],path:["A","B","D"]},2);
  else return;
  parent.prepend(p);
}
