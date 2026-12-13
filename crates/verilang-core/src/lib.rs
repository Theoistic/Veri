//! Veri: the library a host embeds.
//!
//! A program is one text. This crate reads it, checks it and runs it, and
//! reports an answer with the evidence it rests on, or one short error. It
//! includes the mathematics (algebra, calculus and numerical estimation) in
//! [`math`], which a host installs with
//! `session.install_math(verilang_core::math::engine())`.
//!
//! The top-level modules follow import rules that a test enforces
//! (`module_layering` in `verilang-cli/tests/repo_rules.rs`):
//!
//! | Module | May import from |
//! | --- | --- |
//! | `unicode`, `fixed_hash` | Nothing |
//! | `num` | The two leaf modules |
//! | `syntax` | The two leaf modules |
//! | `types`, `value`, `truth`, `engine`, `check`, `eval`, `library`, `search`, `prove`, `formula`, `host`, `report`, `budget`, `evidence` | `num`, `syntax`, the leaf modules, each other |
//! | `math` | `num`, `syntax`, the leaf modules, the modules of the row above, `session` |
//! | `session`, `testkit` | Anything |
//!
//! Only `session` and `testkit` import `math`: the rest of the interpreter
//! reaches it through the [`MathEngine`] trait.

pub mod budget;
pub mod check;
pub mod engine;
pub mod eval;
pub mod evidence;
pub mod fixed_hash;
pub mod formula;
pub mod host;
pub mod library;
pub mod math;
pub mod num;
pub mod prove;
pub mod report;
pub mod search;
pub mod session;
pub mod syntax;
pub mod truth;
pub mod types;
pub mod unicode;
pub mod value;

#[cfg(any(test, feature = "testkit"))]
pub mod testkit;

pub use budget::Limits;
pub use engine::MathEngine;
pub use eval::RunResult;
pub use host::{ClockError, ClockReading};
pub use session::Session;
pub use value::Value;
