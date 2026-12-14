const lookup = document.querySelector("#lookup");
const contents = document.querySelector("#contents");
const matches = document.querySelector("#matches");
const chapters = document.querySelector("#chapters");
const article = document.querySelector("#article");
const compact = window.matchMedia("(max-width: 780px)");
const pages = new Map(), index = [], functions = new Map();
let loading;
function link(href, text) {
  const a = document.createElement("a");
  a.href = href;
  a.textContent = text;
  return a;
}
function addFunction(name, target, row) {
  if (functions.has(name)) return;
  functions.set(name,target);
  index.push({title:name+"()", href:target, body:row.textContent.toLowerCase(), priority:2});
}
async function init() {
  const response = await fetch("./manual.json?v=0.2.0-rc2");
  if (!response.ok) throw Error("Documentation unavailable");
  const data = await response.json();
  for (const [slug,{title,html}] of Object.entries(data)) {
    const base = "#docs/"+slug;
    contents.append(link(base,title));
    const template = document.createElement("template");
    template.innerHTML = html;
    const page = template.content;
    const sections = [];
    const add = (heading,href) => {
      const entry = {title:heading,href,body:"",priority:0};
      index.push(entry);
      return entry;
    };
    let entry = add(title,base);
    for (const el of page.querySelectorAll("h2,h3,p,pre,li,tr")) {
      if (el.matches("h2,h3")) {
        const label = el.textContent;
        const id = label.toLowerCase().replace(/[^a-z0-9_]+/g,"-").replace(/^-|-$/g,"");
        let anchor = id;
        for (let i=2; sections.some(s=>s.anchor===anchor); i++) anchor = id+"-"+i;
        el.id = "doc-"+anchor;
        const href = base+"/"+anchor;
        sections.push({label,href,anchor,level:el.tagName});
        entry = add(label,href);
        el.replaceChildren(link(href,label));
      } else {
        entry.body += " "+el.textContent.toLowerCase();
      }
      if (slug === "library" && el.matches("tr")) {
        for (const code of el.querySelectorAll("td:first-child code")) {
          const name = code.textContent.match(/^([a-z_]+)\(/)?.[1];
          if (!name || functions.has(name)) continue;
          code.id = "doc-"+name;
          addFunction(name,base+"/"+name,el);
          code.replaceChildren(link(base+"/"+name,code.textContent));
        }
      }
      if (slug === "language-reference" && el.matches("p")) {
        for (const code of el.querySelectorAll("code")) {
          const name = code.textContent.match(/^(factor|partial_fractions)\(/)?.[1];
          if (!name) continue;
          code.id = "doc-"+name;
          addFunction(name,base+"/"+name,el);
        }
      }
    }
    for (const table of page.querySelectorAll("table")) {
      const labels = Array.from(table.querySelectorAll("thead th"), th=>th.textContent);
      if (labels.length) {
        table.classList.add("responsive");
        for (const row of table.querySelectorAll("tbody tr")) {
          Array.from(row.cells).forEach((cell,i)=>cell.dataset.label=labels[i] || "");
        }
      }
      const scroller = document.createElement("div");
      scroller.className = "table-scroll";
      table.replaceWith(scroller);
      scroller.append(table);
    }
    pages.set(slug,{title,page,sections});
  }
}
function search() {
  const q = lookup.value.trim().toLowerCase().replace(/\(\)$/,"").replaceAll(" ","_");
  matches.replaceChildren();
  matches.hidden = !q;
  chapters.hidden = !!q;
  if (!q) return;
  const prose = q.replaceAll("_"," ");
  const score = item => {
    const title = item.title.toLowerCase();
    if (title === q+"()") return 200;
    if (title.startsWith(q) || title.startsWith(prose)) return 100+item.priority;
    if (title.includes(q) || title.includes(prose)) return 50+item.priority;
    return item.body.includes(q) || item.body.includes(prose) ? 10+item.priority : 0;
  };
  const list = index.filter(item=>score(item)>=10).sort((a,b)=>score(b)-score(a));
  for (const {href,title} of list.slice(0,40)) matches.append(link(href,title));
  if (!matches.childElementCount) matches.textContent = "No matching pages or functions.";
}
lookup.oninput = search;
lookup.onkeydown = e => {
  if (e.key === "Enter") matches.querySelector("a")?.click();
  if (e.key === "Escape") { lookup.value=""; search(); lookup.blur(); }
};
document.addEventListener("keydown", e=>{
  if (e.key==="/" && !lookup.closest("[hidden]") && e.target !== lookup && !e.ctrlKey && !e.metaKey) {
    e.preventDefault();
    lookup.focus();
  }
});
export async function showDocs(slug,anchor) {
  try {
    await (loading ??= init());
  } catch {
    loading = null;
    article.replaceChildren("Could not load the local manual. ",link("https://github.com/Theoistic/Veri/tree/HEAD/docs","Read on GitHub ↗"));
    return;
  }
  if (!location.hash.startsWith("#docs")) return;
  lookup.value = "";
  search();
  lookup.blur();
  chapters.open = !compact.matches;
  const selected = pages.get(slug);
  if (!selected) {
    article.replaceChildren("Chapter unavailable. ", link("#docs","Return to getting started"));
    return;
  }
  document.title = selected.title+" · Veri";
  for (const a of contents.children) {
    if (a.hash==="#docs/"+slug) a.setAttribute("aria-current","page");
    else a.removeAttribute("aria-current");
  }
  article.replaceChildren(selected.page.cloneNode(true));
  const heading = article.querySelector("h1");
  if (slug === "library") {
    const list = document.createElement("div");
    list.className = "functions";
    for (const [name,url] of [...functions].sort()) list.append(link(url,name));
    heading.after(list);
  } else if (selected.sections.length>2) {
    const toc = document.createElement("details");
    const summary = document.createElement("summary");
    summary.textContent = "On this page";
    toc.append(summary);
    for (const s of selected.sections.filter(s=>s.level==="H2")) toc.append(link(s.href,s.label));
    heading.after(toc);
  }
  if (slug === "graphs") heading.after(link("#play/graphs","Open the interactive graph →"));
  if (anchor) {
    const target = document.getElementById("doc-"+anchor);
    if (target) {
      (target.closest("tr") || target).classList.add("selected");
      target.scrollIntoView({block:"center",inline:"nearest"});
    }
  }
}
