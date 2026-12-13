//! The smallest host: a session with the default limits and without the
//! mathematics library, one fixed program, and its text report on standard
//! output (implementation guide sections 2.3 and 10). Its release build is
//! what the 2 MB size target is measured on.

use verilang_core::{Limits, Session};

/// The design document's `following-the-money` program.
const PROGRAM: &str = "let paid = 3 * (10 - 1)  -- what the guests are out
let hotel = 30 - 5  -- what the hotel kept
let bellboy = 2
let returned = 3 * 1

check paid = hotel + bellboy  -- where the 27 went
check paid + returned = 30  -- the original 30, fully accounted for
check paid + bellboy = 30  -- the sum the puzzle invites
answer paid - hotel - bellboy  -- money unaccounted for
";

fn main() {
    let mut session = Session::new(Limits::DEFAULT);
    let result = session.run(PROGRAM);
    println!("{}", result.to_text(PROGRAM));
}
