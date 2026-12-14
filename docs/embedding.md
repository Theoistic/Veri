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

## Subprocess interface

For one program, pass UTF-8 source to `veri run --json -`. For many independent programs, keep `veri batch` open. Write a JSON string per line, escaping newlines in the source. Read one flushed JSON object before writing the next request. A malformed envelope returns `invalid_request`. The next request is independent.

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

The manual build uses Mistune to render the Markdown files. The same build generates the puzzle programs from `examples/puzzles/`. Rerun it after editing a chapter or puzzle. Open [the local playground](http://127.0.0.1:8000/#play). A web worker runs each program in a fresh WASI instance with stdin, stdout and stderr. The page stops it after 15 seconds.

## Check the packaged editor extension on Windows

With the release CLI built, the VS Code command on PATH and the packaged VSIX available, run the following from the repository root in PowerShell.

```powershell
./tools/check-editor.ps1 -Package veri-vscode/veri-0.2.0.vsix
```

The script expands the VSIX into a new directory under `target` and launches VS Code with its own user data, extensions directory and sample workspace. The [editor test](../tools/editor-test.cjs) checks file recognition, formatting on save, the diagnostic span for an unknown name, clearing the diagnostic after a fix and the run command.
