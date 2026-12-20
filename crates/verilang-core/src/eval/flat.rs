//! Flat chains (`CheckedKind::Flat`): a long chain of one left-grouped
//! level, `a + b + c + …` or `p and q and …`, evaluated with a loop as the
//! left-grouped tree of `Binary` nodes it stands for would be, step for
//! step: the same node steps (one per node of the tree, charged as the
//! descent into the tree's left spine charges them, before the first
//! operand), the operands in written order, the same operation and memory
//! charge per node, the same short-circuit for `and` and `or`, the same
//! evidence and the same errors at the same places. Each node of the tree
//! that an operation needs is made as a stand-in (`CheckedExpr::flat_node`).

use crate::check::{CheckedExpr, CheckedKind, FlatStep};
use crate::syntax::ast::BinaryOp;
use crate::truth::Truth;
use crate::value::Value;

use super::ops::{is_logic as is_logic_op, is_power};
use super::{Ev, Interp, Stop, internal};

/// Whether a flat chain is of `and` or `or`.
pub(super) fn is_logic(links: &[FlatStep]) -> bool {
    links.first().is_some_and(|l| is_logic_op(l.op))
}

impl Interp<'_> {
    /// The node steps of the tree's nodes below its top, whose step the
    /// caller charged: one each, as evaluating each node charges its own
    /// before its left operand.
    fn flat_steps(&mut self, links: &[FlatStep]) -> Result<(), Stop> {
        for _ in 1..links.len() {
            self.node_step()?;
        }
        Ok(())
    }

    /// An arithmetic flat chain into `dst`, its node step charged.
    #[inline(never)]
    pub(super) fn flat_to(&mut self, e: &CheckedExpr, dst: &mut Value) -> Result<Ev, Stop> {
        let CheckedKind::Flat { first, links } = &e.kind else {
            return Err(internal("a flat chain expected"));
        };
        self.flat_steps(links)?;
        let Some(link) = links.first() else {
            return Err(internal("a flat chain with no operator"));
        };
        let mut acc = Value::Bool(false);
        let mut ev = if link.op == BinaryOp::Mod && is_power(first) {
            // `(a ^ b) mod m` at the bottom of the tree: its own path, on
            // the node itself.
            let mut node = CheckedExpr::flat_node(first, links, 0)
                .ok_or_else(|| internal("a node of a flat chain"))?;
            node.kind = CheckedKind::Binary {
                op: link.op,
                op_span: link.op_span,
                lhs: Box::new((**first).clone()),
                rhs: Box::new(link.rhs.clone()),
            };
            self.power_mod_to(&node, &mut acc)?
        } else {
            let mut ev = self.eval_to(first, &mut acc)?;
            let mut r = Value::Bool(false);
            ev.combine(&self.eval_to(&link.rhs, &mut r)?);
            let node = CheckedExpr::flat_node(first, links, 0)
                .ok_or_else(|| internal("a node of a flat chain"))?;
            self.arith_to(&node, &acc, &mut r)?;
            acc = r;
            ev
        };
        for (k, link) in links.iter().enumerate().skip(1) {
            let mut r = Value::Bool(false);
            ev.combine(&self.eval_to(&link.rhs, &mut r)?);
            let node = CheckedExpr::flat_node(first, links, k)
                .ok_or_else(|| internal("a node of a flat chain"))?;
            self.arith_to(&node, &acc, &mut r)?;
            acc = r;
        }
        *dst = acc;
        Ok(ev)
    }

    /// The truth of a flat chain of `and` or `or`, its node step charged:
    /// left to right, stopping at the first operand that decides it.
    pub(super) fn flat_logic(
        &mut self,
        first: &CheckedExpr,
        links: &[FlatStep],
    ) -> Result<(Truth, Ev), Stop> {
        self.flat_steps(links)?;
        let (mut t, mut ev) = self.cond(first)?;
        for link in links {
            let known = match link.op {
                BinaryOp::And => t == Truth::False,
                BinaryOp::Or => t == Truth::True,
                _ => return Err(internal("a flat chain of another operator")),
            };
            if known {
                break;
            }
            let (r, rev) = self.cond(&link.rhs)?;
            ev.combine(&rev);
            t = if link.op == BinaryOp::And {
                t.and(r)
            } else {
                t.or(r)
            };
        }
        Ok((t, ev))
    }
}
