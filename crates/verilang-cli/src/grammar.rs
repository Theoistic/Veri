//! `veri grammar`: the core grammar in GBNF, W3C EBNF or TextMate form
//! (output.md section 7), with the built-in unit spellings.
//!
//! The three outputs are committed, and the rule test `grammar_is_current`
//! (`tests/repo_rules.rs`) fails when a committed file differs from what the
//! tables generate; `VERI_BLESS=1` rewrites them. They live at
//! [`committed`]: the GBNF and EBNF in `grammar/` at the repository root, and
//! the TextMate grammar where the VS Code extension reads it.

use verilang_core::library::UnitRegistry;
use verilang_core::syntax::{FILE_EXTENSION, Grammar};

use crate::args::GrammarForm;

/// Each form and the path of its committed copy, from the repository root:
/// `grammar/veri.gbnf`, `grammar/veri.ebnf` and
/// `veri-vscode/syntaxes/veri.tmLanguage.json`.
pub fn committed() -> [(GrammarForm, String); 3] {
    let ext = FILE_EXTENSION;
    [
        (GrammarForm::Gbnf, format!("grammar/{ext}.gbnf")),
        (GrammarForm::Ebnf, format!("grammar/{ext}.ebnf")),
        (
            GrammarForm::TextMate,
            format!("{ext}-vscode/syntaxes/{ext}.tmLanguage.json"),
        ),
    ]
}

/// The grammar in `form`, as `veri grammar` prints it.
pub fn grammar_text(form: GrammarForm) -> String {
    let grammar = Grammar::core(&UnitRegistry::new().unit_names());
    match form {
        GrammarForm::Gbnf => grammar.gbnf(),
        GrammarForm::Ebnf => grammar.ebnf(),
        GrammarForm::TextMate => grammar.textmate(),
        GrammarForm::Model => grammar.gbnf_model(),
    }
}
