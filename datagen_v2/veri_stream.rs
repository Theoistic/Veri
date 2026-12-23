//! Streaming Veri text runner for data generation with per-program document fixtures.
//! Input is a pair of little-endian u32 byte lengths followed by UTF-8 program and setup.
//! Output is a little-endian u32 byte length and UTF-8 rendered result.
use std::io::{self, Read, Write};
use verilang_cli::{configure, parse_setup, stack_allowance, LimitSettings, Setup, STACK_BYTES};

fn serve() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut word = [0u8; 4];
    loop {
        if input.read(&mut word[..1])? == 0 { return Ok(()); }
        input.read_exact(&mut word[1..])?;
        let n = u32::from_le_bytes(word) as usize;
        input.read_exact(&mut word)?;
        let m = u32::from_le_bytes(word) as usize;
        assert!(n + m < 16 * 1024 * 1024);
        let mut buffer = vec![0; n + m];
        input.read_exact(&mut buffer)?;
        let program = std::str::from_utf8(&buffer[..n]).unwrap();
        let setup = if m == 0 { Setup::default() } else {
            parse_setup(std::str::from_utf8(&buffer[n..]).unwrap()).expect("invalid setup")
        };
        let mut session = configure(&setup, &LimitSettings::default()).expect("invalid session");
        session.set_stack_allowance(stack_allowance(&session.limits()));
        let text = session.run(program).to_text(program);
        output.write_all(&(text.len() as u32).to_le_bytes())?;
        output.write_all(text.as_bytes())?;
        output.flush()?;
    }
}

fn main() -> io::Result<()> {
    std::thread::Builder::new().stack_size(STACK_BYTES).spawn(serve)?.join().unwrap()
}
