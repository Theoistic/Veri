"""Render the checked-in manual for the browser. No runtime Markdown parser."""
import json
import re
from pathlib import Path
from urllib.parse import urlsplit

import mistune

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / "docs"
OUTPUT = ROOT / "site" / "manual.json"
REPO = "https://github.com/Theoistic/Veri/blob/HEAD/"
CHAPTERS = {
    "quickstart": "Getting started",
    "puzzles": "Reasoning puzzles",
    "tour": "Annotated examples",
    "language-reference": "Language reference",
    "library": "Function library",
    "graphs": "Graphs and scheduling",
    "units": "Units",
    "output": "Results and evidence",
    "limitations": "Limits",
    "model-reference": "For models",
    "embedding": "Embedding",
    "grammar": "Grammar",
    "language-design": "Language design",
    "implementation-guide": "Implementation guide",
    "evaluation": "Evaluation and benchmarks",
    "release-notes": "Release notes",
    "roadmap": "0.3.0 roadmap",
}


class Renderer(mistune.HTMLRenderer):
    def link(self, text, url, title=None):
        path = urlsplit(url)
        if url.startswith("https://theoistic.github.io/Veri/#"):
            return super().link(text, "#" + path.fragment, title)
        if url == "http://127.0.0.1:8000/#play":
            return super().link(text, "#play", title)
        if not path.scheme and path.path:
            file = (DOCS / path.path).resolve()
            if not file.exists():
                raise ValueError(f"Missing documentation target: {url}")
            if file.parent == DOCS and file.suffix == ".md":
                if file.stem not in CHAPTERS:
                    raise ValueError(f"Missing chapter: {url}")
                url = "#docs/" + file.stem
                if path.fragment:
                    url += "/" + path.fragment
            else:
                repo = REPO.replace("/blob/", "/tree/") if file.is_dir() else REPO
                url = repo + file.relative_to(ROOT).as_posix()
                if path.fragment:
                    url += "#" + path.fragment
        return super().link(text, url, title)


def build():
    programs = {p.stem: p.read_text(encoding="utf8")
                for p in sorted((ROOT / "examples/puzzles").glob("*.veri"))}
    OUTPUT.with_name("programs.js").write_text(
        "export const programs = " + json.dumps(programs, indent=2) + ";\n", encoding="utf8")
    render = mistune.create_markdown(renderer=Renderer(escape=True), plugins=["table", "task_lists"])
    chapters = {}
    for slug, title in CHAPTERS.items():
        if slug == "tour":
            html = (ROOT / "tools/tour.html").read_text(encoding="utf8")
            html = "<h1>Annotated examples</h1>" + html.replace('class="wrap"', 'class="chapter"')
            html = html.replace('id="examples"', 'id="walkthrough"')
        else:
            html = render((DOCS / f"{slug}.md").read_text(encoding="utf8"))
        chapters[slug] = {"title": title, "html": html}
    # Check signatures, including functions sharing the same row.
    names = set()
    for row in re.findall(r"<tr>\s*<td>(.*?)</td>", chapters["library"]["html"]):
        names.update(re.findall(r"<code>([a-z_]+)\(", row))
    if not {"binomial", "dependencies", "dependency_layers", "shortest_path"} <= names:
        raise ValueError("Incomplete function table")
    OUTPUT.write_text(json.dumps(chapters, ensure_ascii=False), encoding="utf8")
    print(f"Built {len(chapters)} chapters with {len(names)} library functions.")


if __name__ == "__main__":
    build()
