//! Veri: the library a host embeds.
//!
//! A program is one text. This crate reads it, checks it and runs it, and
//! reports an answer with the evidence it rests on, or one short error.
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
//! | `session`, `testkit` | Anything |

pub mod budget;
pub mod library;
pub mod syntax;

mod check;
mod engine;
mod eval;
mod evidence;
mod fixed_hash;
mod formula;
mod host;
mod num;
mod prove;
mod report;
mod search;
mod session;
mod truth;
mod types;
mod unicode;
mod value;

#[cfg(feature = "testkit")]
pub mod testkit;
