//! The keyword forms of grammar.md section 4.4, and binders.
//!
//! A form is a primary. Its parts are one level deeper than the form. A form
//! that ends in `expr` extends as far right as it can; one that ends in a
//! name, a `range_expr` or `digits` ends there, and the Pratt loop may go on
//! after it: `differentiate f for x * 2` is `(differentiate f for x) * 2`.

use super::super::ast::{
    Best, Binder, ChainLink, Domain, Estimate, EstimateEquation, ExprKind, Ident, Node, Quantifier,
    Repeat, RepeatControl, Search,
};
use super::super::diag::Expectation;
use super::super::keyword::POSITION_WORDS;
use super::super::token::TokenKind;
use super::expr::{P, compare_op, is_chain_op, range_level, word_level};
use super::{PResult, Parser, fail};

/// The word after `to N` in `estimate` (grammar.md section 2.4): the one
/// row of `POSITION_WORDS`.
fn digits_word() -> &'static str {
    POSITION_WORDS.first().copied().unwrap_or("")
}

/// What a form gives: its tree and the greatest height of its parts, boxed
/// so that the frames on the path of the recursion stay small.
type Form = PResult<Box<(ExprKind, u32)>>;

impl<'a> Parser<'a> {
    /// A keyword form, at its keyword.
    pub(super) fn keyword_form(&mut self) -> PResult<P> {
        let i = self.pos;
        let at = self.span(i);
        let TokenKind::Keyword(word) = self.tok(i).kind else {
            return fail(self.expected(Expectation::Expression.phrase()));
        };
        self.bump();
        self.enter(at)?;
        let form = match word {
            "if" => self.if_form(),
            "find" => self.quantified(Quantifier::Find),
            "count" => self.quantified(Quantifier::Count),
            "all" => self.quantified(Quantifier::All),
            "some" => self.quantified(Quantifier::Some),
            "repeat" => self.repeat_form(),
            "search" => self.search_form(),
            "solve" => self.solve_form(),
            "differentiate" => self.differentiate_form(),
            "estimate" => self.estimate_form(),
            _ => fail(self.expected(Expectation::Expression.phrase())),
        };
        let (kind, h) = *form?;
        self.leave();
        let h = self.height(h.saturating_add(1), at)?;
        Ok(P {
            e: Box::new(Node::new(kind, at.to(self.prev_span()))),
            h,
        })
    }

    /// `if expr then expr else expr`
    fn if_form(&mut self) -> Form {
        let cond = self.expr_bp(0)?;
        self.expect_after_value("then")?;
        let then = self.expr_bp(0)?;
        self.expect_after_value("else")?;
        let otherwise = self.expr_bp(0)?;
        let h = cond.h.max(then.h).max(otherwise.h);
        Ok(Box::new((
            ExprKind::If {
                cond: cond.e,
                then: then.e,
                otherwise: otherwise.e,
            },
            h,
        )))
    }

    /// `find`, `count`: `binders (where expr)?`; `all`, `some`: `binders :
    /// expr`. `find` may end with `lowest expr` or `highest expr`. With no
    /// `where`, a token that could start a value is reported as before.
    fn quantified(&mut self, kind: Quantifier) -> Form {
        let whereless = matches!(kind, Quantifier::Find | Quantifier::Count);
        let (binders, mut h) = self.binders_of(whereless)?;
        let word = match kind {
            Quantifier::Find | Quantifier::Count => "where",
            Quantifier::All | Quantifier::Some => ":",
        };
        let mut body = None;
        if word == ":" || self.at(word) || self.starts_value(self.pos) {
            self.expect_after_value(word)?;
            let e = self.expr_bp(0)?;
            h = h.max(e.h);
            body = Some(e.e);
        } else {
            self.whereless_end = Some(self.pos);
        }
        let mut best = None;
        if kind == Quantifier::Find {
            let which = if self.at("lowest") {
                Some(Best::Lowest)
            } else if self.at("highest") {
                Some(Best::Highest)
            } else {
                None
            };
            if let Some(which) = which {
                self.bump();
                let e = self.expr_bp(0)?;
                h = h.max(e.h);
                best = Some((which, e.e));
            }
        }
        Ok(Box::new((
            ExprKind::Quantified {
                kind,
                binders,
                body,
                best,
            },
            h,
        )))
    }

    /// `binders ::= binder_group ("," binder_group)*`, with the greatest
    /// height of a domain.
    pub(super) fn binders(&mut self) -> PResult<(Vec<Binder>, u32)> {
        self.binders_of(false)
    }

    /// The binders of a form that may end after them: a `find` or `count`
    /// with no `where` (`whereless`). There a comma starts another binder
    /// group only when names and `in` follow it, so `[count x in xs, 2]` is
    /// a list of two items.
    fn binders_of(&mut self, whereless: bool) -> PResult<(Vec<Binder>, u32)> {
        let mut binders = Vec::new();
        let mut h = 0;
        loop {
            let mut names = vec![self.declared_name()?];
            while self.eat(",") {
                names.push(self.declared_name()?);
            }
            self.expect("in")?;
            let (domain, dh) = self.domain()?;
            h = h.max(dh);
            binders.push(Binder { names, domain });
            if !self.at(",") || (whereless && !self.binder_group_at(self.pos + 1)) {
                break;
            }
            self.bump();
        }
        Ok((binders, h))
    }

    /// True when a binder group starts at token `i`: names separated by
    /// commas, then `in`.
    fn binder_group_at(&self, mut i: usize) -> bool {
        loop {
            if !matches!(self.tok(i).kind, TokenKind::Name(_)) {
                return false;
            }
            if self.tok(i + 1).is_keyword("in") {
                return true;
            }
            if !self.tok(i + 1).is_symbol(",") {
                return false;
            }
            i += 2;
        }
    }

    /// `domain ::= range_expr | TYPE_NAME`, told apart by the capital letter.
    fn domain(&mut self) -> PResult<(Domain, u32)> {
        if matches!(self.peek().kind, TokenKind::TypeName(_)) {
            let i = self.bump();
            self.last_value = i;
            return Ok((Domain::TypeName(self.ident(i)), 0));
        }
        let e = self.expr_bp(range_level())?;
        Ok((Domain::Expr(*e.e), e.h))
    }

    /// `repeat NAME from expr (for NAME in domain | until expr) : expr`
    fn repeat_form(&mut self) -> Form {
        let state = self.declared_name()?;
        self.expect("from")?;
        let start = self.expr_bp(0)?;
        let mut h = start.h;
        let control = if self.eat("for") {
            let name = self.declared_name()?;
            self.expect("in")?;
            let (domain, dh) = self.domain()?;
            h = h.max(dh);
            RepeatControl::For { name, domain }
        } else if self.eat("until") {
            let cond = self.expr_bp(0)?;
            h = h.max(cond.h);
            RepeatControl::Until(*cond.e)
        } else {
            let what = Expectation::Either.filled(&["for", "until"]);
            return fail(self.expected_after_value(&what));
        };
        self.expect_after_value(":")?;
        let step = self.expr_bp(0)?;
        h = h.max(step.h);
        let repeat = Repeat {
            state,
            start: *start.e,
            control,
            step: *step.e,
        };
        Ok(Box::new((ExprKind::Repeat(Box::new(repeat)), h)))
    }

    /// `search NAME from expr until expr (lowest expr)? : expr`
    fn search_form(&mut self) -> Form {
        let state = self.declared_name()?;
        self.expect("from")?;
        let start = self.expr_bp(0)?;
        self.expect_after_value("until")?;
        let goal = self.expr_bp(0)?;
        let mut h = start.h.max(goal.h);
        let lowest = if self.eat("lowest") {
            let e = self.expr_bp(0)?;
            h = h.max(e.h);
            Some(*e.e)
        } else {
            None
        };
        self.expect_after_value(":")?;
        let moves = self.expr_bp(0)?;
        h = h.max(moves.h);
        let search = Search {
            state,
            start: *start.e,
            goal: *goal.e,
            lowest,
            moves: *moves.e,
        };
        Ok(Box::new((ExprKind::Search(Box::new(search)), h)))
    }

    /// `solve relation for NAME`, or
    /// `solve [relation, …] for [NAME, …]`.
    fn solve_form(&mut self) -> Form {
        if !self.at("[") {
            let relation = self.relation()?;
            self.expect_after_value("for")?;
            let unknown = self.declared_name()?;
            return Ok(Box::new((
                ExprKind::Solve {
                    equations: vec![*relation.e],
                    unknowns: vec![unknown],
                    system: false,
                },
                relation.h,
            )));
        }
        self.open_bracket();
        let mut equations = Vec::new();
        let mut h = 0;
        loop {
            let r = self.relation()?;
            h = h.max(r.h);
            equations.push(*r.e);
            if !self.eat(",") {
                break;
            }
        }
        if !self.at("]") {
            let what = Expectation::Either.filled(&[",", "]"]);
            return fail(self.expected_after_value(&what));
        }
        self.close_bracket("]")?;
        self.expect("for")?;
        if !self.at("[") {
            return fail(self.expected("["));
        }
        self.open_bracket();
        let mut unknowns = vec![self.declared_name()?];
        while self.eat(",") {
            unknowns.push(self.declared_name()?);
        }
        if !self.at("]") {
            let what = Expectation::Either.filled(&[",", "]"]);
            return fail(self.expected(&what));
        }
        self.close_bracket("]")?;
        Ok(Box::new((
            ExprKind::Solve {
                equations,
                unknowns,
                system: true,
            },
            h,
        )))
    }

    /// `relation ::= word_expr ("=" | "<" | "<=" | ">" | ">=") word_expr`,
    /// as a chain of one link; it is one level, like a comparison.
    fn relation(&mut self) -> PResult<P> {
        let lhs = self.expr_bp(word_level())?;
        let i = self.pos;
        let op = if is_chain_op(self.tok(i)) {
            self.found(i)
        } else {
            String::new()
        };
        let Some(op) = compare_op(&op) else {
            return fail(self.expected_after_value(Expectation::Comparison.phrase()));
        };
        let at = self.bump_span();
        self.enter(at)?;
        let rhs = self.expr_bp(word_level())?;
        self.leave();
        let h = self.height(lhs.h.max(rhs.h).saturating_add(1), at)?;
        let span = lhs.e.span.to(rhs.e.span);
        Ok(P {
            e: Box::new(Node::new(
                ExprKind::Chain {
                    first: lhs.e,
                    rest: vec![ChainLink {
                        op: Node::new(op, at),
                        rhs: *rhs.e,
                    }],
                },
                span,
            )),
            h,
        })
    }

    /// `differentiate word_expr for NAME`
    fn differentiate_form(&mut self) -> Form {
        let formula = self.expr_bp(word_level())?;
        self.expect_after_value("for")?;
        let unknown = self.declared_name()?;
        Ok(Box::new((
            ExprKind::Differentiate {
                formula: formula.e,
                unknown,
            },
            formula.h,
        )))
    }

    /// `estimate word_expr ("=" word_expr "for" NAME "in" range_expr)?
    /// ("to" PLAIN_NUMBER "digits")?`
    fn estimate_form(&mut self) -> Form {
        let value = self.expr_bp(word_level())?;
        let mut h = value.h;
        let equation = if self.eat("=") {
            let rhs = self.expr_bp(word_level())?;
            // `estimate expr = expr` without `for` is an error.
            self.expect_after_value("for")?;
            let unknown: Ident = self.declared_name()?;
            self.expect("in")?;
            let range = self.expr_bp(range_level())?;
            h = h.max(rhs.h).max(range.h);
            Some(EstimateEquation {
                rhs: *rhs.e,
                unknown,
                range: *range.e,
            })
        } else {
            None
        };
        let digits = if self.eat("to") {
            let at = self.span(self.pos);
            let n = self.plain_number()?;
            let word = digits_word();
            if self.peek().name() != Some(word) {
                return fail(self.expected(word));
            }
            self.bump();
            Some(Node::new(n, at))
        } else {
            None
        };
        let estimate = Estimate {
            value: *value.e,
            equation,
            digits,
        };
        Ok(Box::new((ExprKind::Estimate(Box::new(estimate)), h)))
    }
}
