//! A single stdin program, with no clock, tools or filesystem access.
//! The browser starts a fresh WebAssembly instance for each run.
use std::io::{self, Read};
use verilang_core::{Limits, Session, math};

fn main() -> io::Result<()> {
    let mut source = String::new();
    io::stdin().read_to_string(&mut source)?;
    let mut session = Session::new(Limits::DEFAULT);
    session.install_math(math::engine());
    let result = session.run(&source);
    // A single JSON line for the interactive view, then the CLI transcript.
    println!("{}", result.to_json(&source));
    println!("{}", result.to_text(&source));
    Ok(())
}
