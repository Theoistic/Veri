//! Tool declarations, `ToolFn`, the call log; host units.
//!
//! Trusted for: nothing a tool returns. A tool is the outside world; its
//! results are untrusted input that the evaluator checks against the
//! declaration, and anything resting on them is `observed` (the design
//! document's evidence table).
//!
//! - [`ToolDecl`]: what the checker needs from a host, the declaration of
//!   each tool (implementation guide section 6.10).
//! - [`Host`]: the tools a run may call, each a declaration with its
//!   [`ToolFn`], in the order declared. That order is the order of
//!   [`Host::decls`], which the checker's `Scope::tools` takes, so a checked
//!   program's `ToolId` is a position in the host.
//! - [`ToolLog`]: the calls of one run, in call order, with the count per
//!   tool in order of first use for the evidence line.

use crate::check::resolve_type;
use crate::eval::ToolCall;
use crate::library::{UnitRegistry, is_library_function};
use crate::syntax::ast::{Ident, ToolSignature};
use crate::syntax::{Diagnostic, ErrorKind, print_tool_signature};
use crate::types::Type;
use crate::value::Value;

/// A tool function: called with the checked arguments, it gives a value or
/// fails with a message (`tool … failed: …`).
pub type ToolFn = Box<dyn FnMut(&[Value]) -> Result<Value, ToolError>>;

/// Why a tool call failed: the text after `tool … failed: `.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolError {
    /// The message, as the host words it.
    pub message: String,
}

impl ToolError {
    /// A failure with this message.
    pub fn new(message: impl Into<String>) -> ToolError {
        ToolError {
            message: message.into(),
        }
    }
}

/// The tools a run may call. Between runs a session keeps it; a run only
/// calls its functions.
#[derive(Default)]
pub struct Host {
    tools: Vec<(ToolDecl, ToolFn)>,
}

impl std::fmt::Debug for Host {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.tools.iter().map(|(d, _)| d.written()))
            .finish()
    }
}

impl Host {
    /// A host with no tools.
    pub fn new() -> Host {
        Host { tools: Vec::new() }
    }

    /// Adds a tool after those already declared. The caller (the session)
    /// has refused a name taken by the library or by another tool.
    pub fn add_tool(&mut self, decl: ToolDecl, function: ToolFn) {
        self.tools.push((decl, function));
    }

    /// The declarations, in the order declared: the checker's
    /// `Scope::tools`.
    pub fn decls(&self) -> Vec<ToolDecl> {
        self.tools.iter().map(|(d, _)| d.clone()).collect()
    }

    /// The declaration of the tool at `index`.
    pub fn decl(&self, index: usize) -> Option<&ToolDecl> {
        self.tools.get(index).map(|(d, _)| d)
    }

    /// Calls the tool at `index`. `None` when there is no such tool.
    pub fn call(&mut self, index: usize, args: &[Value]) -> Option<Result<Value, ToolError>> {
        let (_, function) = self.tools.get_mut(index)?;
        Some(function(args))
    }
}

/// The tool calls of one run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolLog {
    calls: Vec<ToolCall>,
    counts: Vec<(Ident, u32)>,
}

impl ToolLog {
    /// An empty log.
    pub fn new() -> ToolLog {
        ToolLog::default()
    }

    /// Records a call of `tool` with its arguments and what it returned
    /// (`None` for a failed call).
    pub fn record(&mut self, tool: &Ident, arguments: Vec<Value>, result: Option<Value>) {
        let n = u32::try_from(self.calls.len())
            .unwrap_or(u32::MAX)
            .saturating_add(1);
        self.calls.push(ToolCall {
            n,
            tool: tool.as_str().to_string(),
            arguments,
            result,
        });
        match self.counts.iter_mut().find(|(t, _)| t == tool) {
            Some((_, c)) => *c = c.saturating_add(1),
            None => self.counts.push((tool.clone(), 1)),
        }
    }

    /// The calls, in call order.
    pub fn calls(&self) -> &[ToolCall] {
        &self.calls
    }

    /// Calls per tool, in order of first use: the tools of the evidence line.
    pub fn counts(&self) -> &[(Ident, u32)] {
        &self.counts
    }

    /// The calls, in call order, taking them out of the log.
    pub fn into_calls(self) -> Vec<ToolCall> {
        self.calls
    }
}

/// A tool the host declared: its name, typed parameters, result type and a
/// one-line description. The same declaration is shown to whoever writes the
/// program and enforced by the checker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolDecl {
    /// The signature as the host wrote it, for messages and listings.
    pub signature: ToolSignature,
    /// The parameters with their types, in order.
    pub params: Vec<(Ident, Type)>,
    /// The type of the result.
    pub result: Type,
    /// The one-line description.
    pub description: String,
}

impl ToolDecl {
    /// A declaration from a parsed `tool_signature`, its types resolved
    /// against the built-in types and the unit registry (which holds the
    /// host's units). A name the library has is `name_taken`
    /// (`… is a library function`); a type that does not resolve gives the
    /// checker's error for it, such as `unknown_type`.
    pub fn new(
        signature: ToolSignature,
        description: &str,
        units: &UnitRegistry,
    ) -> Result<ToolDecl, Diagnostic> {
        if is_library_function(signature.name.as_str()) {
            return Err(
                Diagnostic::at(ErrorKind::NameTaken, signature.name.span, &[])
                    .message(1, &[signature.name.as_str()])
                    .hint(0, &[]),
            );
        }
        let mut params = Vec::with_capacity(signature.params.len());
        for p in &signature.params {
            params.push((p.name.clone(), resolve_type(&p.ty, units)?));
        }
        let result = resolve_type(&signature.result, units)?;
        Ok(ToolDecl {
            signature,
            params,
            result,
            description: description.to_string(),
        })
    }

    /// The tool's name.
    pub fn name(&self) -> &str {
        self.signature.name.as_str()
    }

    /// The signature in canonical form: `price(item: Text) gives Number`.
    pub fn written(&self) -> String {
        print_tool_signature(&self.signature)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::parse_tool_signature;

    fn decl(text: &str) -> Result<ToolDecl, Diagnostic> {
        let units = UnitRegistry::new();
        let sig = parse_tool_signature(text, &units.unit_names()).expect("parses");
        ToolDecl::new(sig, "a tool", &units)
    }

    #[test]
    fn a_declaration_resolves_its_types() {
        let d = decl("lookup(query: Text, n: Nat) gives List of Text").expect("ok");
        assert_eq!(d.name(), "lookup");
        assert_eq!(d.params.len(), 2);
        assert_eq!(d.params[1].1, Type::Nat);
        assert_eq!(d.result, Type::list(Type::Text));
        assert_eq!(
            d.written(),
            "lookup(query: Text, n: Nat) gives List of Text"
        );
    }

    #[test]
    fn library_names_and_unknown_types_are_refused() {
        let e = decl("sum(x: Number) gives Number").expect_err("refused");
        assert_eq!(e.message, "sum is a library function");
        let e = decl("f(x: Numbr) gives Number").expect_err("refused");
        assert_eq!(e.message, "unknown type: Numbr");
        assert_eq!(e.suggestion.as_deref(), Some("did you mean: Number"));
    }
}
