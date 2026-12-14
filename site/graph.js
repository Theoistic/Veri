// Visualize the returned record, including edits to the sample. Never
// interpolate user text into SVG markup or infer edges from source code.
export function drawGraph(container, value) {
  if (value?.type !== "record" || value.fields.length !== 2) return false;
  const get = key => value.fields.find(f => f.name === key)?.value.items;
  const edges = get("edges"), layers = get("layers");
  if (!edges || !layers?.length || layers.length > 12 || edges.length > 100 ||
      layers.some(l => !l.items?.length || l.items.length > 12)) return false;
  const nodes = new Map();
  const height = 56 * Math.max(...layers.map(l => l.items.length));
  const width = layers.length * 145;
  for (const [i, layer] of layers.entries()) {
    for (const [j, item] of layer.items.entries()) {
      const label = item.type === "text" ? item.value : item.den === "1" ? item.num : null;
      if (label == null || label.length > 14 || nodes.has(JSON.stringify(item))) return false;
      nodes.set(JSON.stringify(item), {label, i, x:72+i*145, y:(j+.5)*height/layer.items.length});
    }
  }
  const lookup = item => nodes.get(JSON.stringify(item));
  if (edges.some(e => e.items?.length !== 2 || !(lookup(e.items[0])?.i < lookup(e.items[1])?.i))) return false;
  const skips = edges.filter(e => lookup(e.items[1]).i - lookup(e.items[0]).i > 1);
  const margin = skips.length ? 10 + 6 * Math.min(skips.length, 10) : 0;
  const viewport = document.createElement("div");
  viewport.className = "diagram";
  const svg = document.createElementNS("http://www.w3.org/2000/svg","svg");
  svg.setAttribute("viewBox",`0 -${margin} ${width} ${height+margin}`);
  svg.setAttribute("aria-hidden","true");
  svg.style.minWidth = layers.length*90+"px";
  viewport.append(svg);
  container.append(viewport);
  const buttons = layers.map((_,i) => {
    const button = document.createElement("button");
    button.textContent = "Layer "+(i+1);
    button.onclick = () => select(i);
    container.append(button);
    return button;
  });
  const description = document.createElement("p");
  description.className = "layer-info";
  description.setAttribute("aria-live","polite");
  container.append(description);
  function shape(tag, attrs) {
    const el = document.createElementNS(svg.namespaceURI,tag);
    for(const [k,v] of Object.entries(attrs)) el.setAttribute(k,v);
    svg.append(el);
    return el;
  }
  function select(index) {
    buttons.forEach((b,i) => b.setAttribute("aria-pressed",i===index));
    description.textContent = "Ready in this layer · " + layers[index].items.map(item => lookup(item).label).join(", ");
    svg.replaceChildren();
    for (const edge of edges) {
      const [a,b] = edge.items.map(lookup);
      const x=a.x+49, end=b.x-49, color=b.i===index?"#7ce3c5":"#64848e";
      const span = (end-x)*.5;
      // Route edges spanning several layers above the intermediate nodes.
      const lane = -6-6*(skips.indexOf(edge)%10);
      const d = b.i > a.i+1
        ? `M${x} ${a.y}h12V${lane}H${end-12}V${b.y}H${end}`
        : `M${x} ${a.y} C${x+span} ${a.y},${end-span} ${b.y},${end} ${b.y}`;
      shape("path",{d,stroke:color});
      shape("path",{d:`M${end} ${b.y}l-7 -4v8z`,fill:color});
    }
    for (const {i,x,y,label} of nodes.values()) {
      const active = i===index;
      shape("rect",{x:x-48,y:y-17,width:96,height:34,rx:6,fill:active?"#7ce3c5":"#1a2d37",stroke:active?"#7ce3c5":"#415962"});
      shape("text",{x,y:y+5,"font-size":label.length>10?11:14,"text-anchor":"middle",fill:active?"#10252a":"#eff4ef"}).textContent = label;
    }
  }
  select(0);
  container.hidden=false;
  return true;
}
