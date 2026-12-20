# Embedding Veri

Use a path dependency on `crates/verilang-core`. A fresh session has the default units and no host tools or clock.

```rust
use verilang_core::{Limits, Session, math};

fn main() {
    let mut session = Session::new(Limits::DEFAULT);
    session.install_math(math::engine());
    let src = "answer solve x^4 - 1 = 0 for x";
    let result = session.run(src);
    println!("{}", result.to_json(src));
}
```

`Session::check` validates without execution. `Session::run` starts a fresh program each time and retains host configuration. Use `declare_unit`, `declare_tool` and `set_clock` for explicit capabilities. The [minimal host](../crates/verilang-core/examples/minimal_host.rs) omits the math engine. Use `cargo build --profile compact --locked --example minimal_host` for a size-optimised build. The [browser host](../crates/verilang-core/examples/browser_host.rs) installs mathematics.

## Document search with `lookup`

Veri has no search of its own. A host that has one, by embeddings or any other way, declares it as a tool. Programs can then look things up and calculate with what they find.

```rust
use verilang_core::host::ToolError;
use verilang_core::{Limits, Session, Value};

/// The host's own search: the matching passages, the best first.
fn search(query: &str) -> Result<Vec<String>, String> {
    let passages = ["Pump X200: The warranty is 24 months."];
    Ok(passages.iter().filter(|p| query.split(' ').all(|w| p.contains(w))).map(|p| p.to_string()).collect())
}

fn main() {
    let mut session = Session::new(Limits::DEFAULT);
    let lookup = |args: &[Value]| {
        let Some(Value::Text(query)) = args.first() else { return Err(ToolError::new("the query is not a text")) };
        let found = search(query).map_err(ToolError::new)?;
        Ok(Value::List(found.iter().map(|p| Value::Text(p.as_str().into())).collect()))
    };
    session
        .declare_tool("lookup(query: Text) gives List of Text", "passages that match the query", lookup)
        .expect("a valid signature");
    let src = "answer lookup(\"X200 warranty\")";
    println!("{}", session.run(src).to_text(src));
}
```

```
answer: ["Pump X200: The warranty is 24 months."]
evidence: observed, from lookup (1 call)
```

- The evidence says `observed`: the answer rests on the documents, and Veri did not check them.
- Return an empty list when nothing matches. The program then prints `answer: []`.
- Return a `ToolError` when the search itself fails. The program stops with `tool lookup failed:` and its message.
- The name `search` is taken: it is a Veri keyword. `Limits::tool_calls` bounds the calls of one run.
- Passages are text for the reader, usually a language model. To calculate with a number from a passage, the model writes a second program with that number.

To try a program without a host, give the tool's results in a file: `veri run ask.veri --setup ask.setup`.

```
tool lookup(query: Text) gives List of Text
  "X200 warranty" -> ["Pump X200: The warranty is 24 months."]
```

## Subprocess interface

For one program, pass UTF-8 source to `veri run --json -`. For many independent programs, keep `veri batch` open. Write a JSON string per line, escaping newlines in the source. Read one flushed JSON object before writing the next request. A malformed envelope, a line that is not UTF-8 or an empty line returns `invalid_request`. The next request is independent. `veri batch` takes `--setup`, the limit flags and the clock flags of `veri run`, `--no-clock` included, and applies them to every request. As in `veri run`, a run's native stack counts against its memory limit, with a floor of 64 MiB ([output.md](output.md) section 7, "Limits").

```python
import json, subprocess
with subprocess.Popen(["veri", "batch"], text=True, encoding="utf-8",
                      stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
    for src in ["answer 2 + 2", "let x = 3\nanswer x^2"]:
        print(json.dumps(src), file=proc.stdin, flush=True)
        print(json.loads(proc.stdout.readline())["answer"]["text"])
    proc.stdin.close()
```

Discover `schema_version` through `veri capabilities`. Version 1 describes [run reports](result.schema.json). Accept extra fields and inspect optional fields before reading them. A check response has only `ok` and `error`. Batch transport errors have their own envelope. Retain the program with the report for source locations.

## Local browser build

```sh
rustup target add wasm32-wasip1
cargo build --locked --profile compact --target wasm32-wasip1 --example browser_host
cp target/wasm32-wasip1/compact/examples/browser_host.wasm site/veri.wasm
python -m pip install -r tools/site-requirements.txt
python tools/build-site.py
node tools/check-site.mjs
python -m http.server 8000 --bind 127.0.0.1 --directory site
```

The browser host sets a call depth of 500 instead of the default 10 000. The interpreter's stack guard measures the native stack, and in a browser the WebAssembly engine keeps its own call stack, which the guard cannot see, so there only the count keeps deep recursion from overflowing it.

The manual build uses Mistune to render the Markdown files. The same build generates the puzzle programs from `examples/puzzles/`. Rerun it after editing a chapter or puzzle. Open [the local playground](http://127.0.0.1:8000/#play). A web worker runs each program in a fresh WASI instance with stdin, stdout and stderr. The page stops it after 15 seconds.

## Check the packaged editor extension on Windows

With the release CLI built, the VS Code command on PATH and the packaged VSIX available, run the following from the repository root in PowerShell.

```powershell
./tools/check-editor.ps1 -Package veri-vscode/veri-0.3.0.vsix
```

The script expands the VSIX into a new directory under `target` and launches VS Code with its own user data, extensions directory and sample workspace. The [editor test](../tools/editor-test.cjs) checks file recognition, formatting on save, the diagnostic span for an unknown name, clearing the diagnostic after a fix and the run command.
