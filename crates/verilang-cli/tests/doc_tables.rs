//! The keyword, error, library and unit tables compared with their documents.
//!
//! Each table in `verilang-core` is the single source in code for a part of
//! a document in `docs/`. These tests read the documents and fail when the
//! two differ, so neither can change alone. They compare what the documents
//! state: names, signatures, spellings, kinds, messages and hints.

#[path = "doc_tables/markdown.rs"]
mod markdown;

#[path = "doc_tables/errors.rs"]
mod errors;
#[path = "doc_tables/keywords.rs"]
mod keywords;
#[path = "doc_tables/library.rs"]
mod library;
#[path = "doc_tables/units.rs"]
mod units;
