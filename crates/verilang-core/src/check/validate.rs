//! A walk over a checked program that every test runs on what the checker
//! gives: every node checked, every slot inside its frame and bound where it
//! is read, every call resolved to something that exists under its name.

use crate::library::FUNCTIONS;
use crate::types::{Accept, Type};

use super::tree::{
    Binder, Callee, CheckedExpr, CheckedKind, CheckedProgram, CheckedStmtKind, DefineBody, Domain,
    RepeatControl, RunCheck, Slot,
};

struct Walk<'a> {
    program: &'a CheckedProgram,
    frame: u32,
    bound: Vec<Slot>,
}

/// Checks the invariants of a checked program; the first broken one.
pub(super) fn validate(program: &CheckedProgram) -> Result<(), String> {
    let mut w = Walk {
        program,
        frame: program.frame_size,
        bound: Vec::new(),
    };
    for st in &program.statements {
        match &st.kind {
            CheckedStmtKind::Let { slot, value, .. } => {
                w.expr(value)?;
                w.bind(*slot)?;
            }
            CheckedStmtKind::Check { cond, .. } => {
                w.expr(cond)?;
                w.truth(cond)?;
            }
            CheckedStmtKind::Answer(e) => w.expr(e)?,
            CheckedStmtKind::Prove { claim, .. } => {
                if !matches!(
                    claim.kind,
                    CheckedKind::Quantified {
                        kind: crate::syntax::ast::Quantifier::All,
                        ..
                    }
                ) {
                    return Err("a claim that is not an all form".into());
                }
                w.expr(claim)?;
            }
            CheckedStmtKind::Define(id) => {
                if program.define(*id).is_none() {
                    return Err(format!("define statement with no definition {id:?}"));
                }
            }
            CheckedStmtKind::Tool(id) => {
                if program.tool(*id).is_none() {
                    return Err(format!("tool statement with no tool {id:?}"));
                }
            }
            CheckedStmtKind::Type(id) => {
                if program.types.get(*id).is_none() {
                    return Err(format!("type statement with no type {id:?}"));
                }
            }
            CheckedStmtKind::Unit | CheckedStmtKind::Symbol(_) => {}
        }
    }
    for d in &program.defines {
        let mut w = Walk {
            program,
            frame: d.frame_size,
            bound: Vec::new(),
        };
        for (i, p) in d.params.iter().enumerate() {
            if p.slot.index() != i {
                return Err(format!("parameter {} is not in slot {i}", p.name.as_str()));
            }
            w.bind(p.slot)?;
        }
        let returned = |w: &mut Walk<'_>, r: &super::tree::Returned| -> Result<(), String> {
            w.expr(&r.expr)?;
            w.check(&r.check)
        };
        match &d.body {
            DefineBody::Expr(r) => returned(&mut w, r)?,
            DefineBody::Clauses { whens, otherwise } => {
                for c in whens {
                    if c.param >= d.params.len() {
                        return Err("a when clause names no parameter".into());
                    }
                    returned(&mut w, &c.value)?;
                }
                if let Some(r) = otherwise {
                    returned(&mut w, r)?;
                }
            }
        }
    }
    Ok(())
}

impl Walk<'_> {
    fn bind(&mut self, slot: Slot) -> Result<(), String> {
        if slot.0 >= self.frame {
            return Err(format!("slot {} outside a frame of {}", slot.0, self.frame));
        }
        if self.bound.contains(&slot) {
            return Err(format!("slot {} bound twice", slot.0));
        }
        self.bound.push(slot);
        Ok(())
    }

    fn truth(&self, e: &CheckedExpr) -> Result<(), String> {
        if matches!(e.ty, Type::Bool | Type::Any) {
            Ok(())
        } else {
            Err(format!("a condition of type {:?}", e.ty))
        }
    }

    fn check(&self, c: &RunCheck) -> Result<(), String> {
        if c.accept == Accept::No {
            Err("a run-time check that refuses".into())
        } else {
            Ok(())
        }
    }

    fn binders(&mut self, binders: &[Binder]) -> Result<(), String> {
        for b in binders {
            match &b.domain {
                Domain::Expr(e) => self.expr(e)?,
                Domain::Type { .. } => {}
            }
            for n in &b.names {
                self.bind(n.slot)?;
            }
        }
        Ok(())
    }

    fn expr(&mut self, e: &CheckedExpr) -> Result<(), String> {
        let mark = self.bound.len();
        let result = self.expr_inner(e);
        self.bound.truncate(mark);
        result
    }

    fn expr_inner(&mut self, e: &CheckedExpr) -> Result<(), String> {
        match &e.kind {
            CheckedKind::Invalid => return Err(format!("an invalid node: {}", e.print())),
            CheckedKind::Local(s) => {
                if s.0 >= self.frame {
                    return Err(format!(
                        "slot {} read outside a frame of {}",
                        s.0, self.frame
                    ));
                }
                if !self.bound.contains(s) {
                    return Err(format!("slot {} read where it is not bound", s.0));
                }
            }
            CheckedKind::Call(call) => {
                match call.callee {
                    Callee::Library { row, overload } => {
                        let f = FUNCTIONS.get(row).ok_or("no such library row")?;
                        if f.name != call.name.as_str() {
                            return Err(format!("{} resolved to {}", call.name.as_str(), f.name));
                        }
                        let before = FUNCTIONS
                            .get(..row)
                            .map_or(0, |b| b.iter().filter(|g| g.name == f.name).count());
                        if before != overload {
                            return Err("an overload that is not the row's".into());
                        }
                    }
                    Callee::Define(id) => {
                        let d = self.program.define(id).ok_or("no such definition")?;
                        if d.name.as_str() != call.name.as_str() {
                            return Err("a call resolved to another definition".into());
                        }
                        if d.params.len() != call.args.len() {
                            return Err("a call with the wrong number of arguments".into());
                        }
                    }
                    Callee::Tool(id) => {
                        let t = self.program.tool(id).ok_or("no such tool")?;
                        if t.name() != call.name.as_str() {
                            return Err("a call resolved to another tool".into());
                        }
                    }
                }
                for a in &call.args {
                    self.check(&a.check)?;
                    self.expr(&a.expr)?;
                }
                return Ok(());
            }
            CheckedKind::If { cond, .. } => self.truth(cond)?,
            CheckedKind::Build {
                item,
                binders,
                filter,
            } => {
                self.binders(binders)?;
                if let Some(f) = filter {
                    self.truth(f)?;
                    self.expr(f)?;
                }
                return self.expr(item);
            }
            CheckedKind::Quantified {
                binders,
                body,
                best,
                ..
            } => {
                self.binders(binders)?;
                if let Some(body) = body {
                    self.truth(body)?;
                    self.expr(body)?;
                }
                if let Some((_, b)) = best {
                    self.expr(b)?;
                }
                return Ok(());
            }
            CheckedKind::Repeat(r) => {
                self.expr(&r.start)?;
                match &r.control {
                    RepeatControl::For { name, domain, .. } => {
                        if let Domain::Expr(d) = domain {
                            self.expr(d)?;
                        }
                        self.bind(r.state.slot)?;
                        self.bind(name.slot)?;
                    }
                    RepeatControl::Until(c) => {
                        self.bind(r.state.slot)?;
                        self.truth(c)?;
                        self.expr(c)?;
                    }
                }
                return self.expr(&r.step);
            }
            CheckedKind::Search(s) => {
                self.expr(&s.start)?;
                self.bind(s.state.slot)?;
                self.truth(&s.goal)?;
                self.expr(&s.goal)?;
                if let Some(l) = &s.lowest {
                    self.expr(l)?;
                }
                return self.expr(&s.moves);
            }
            CheckedKind::Estimate(est) => {
                if !(1..=1000).contains(&est.digits) {
                    return Err("digits out of range".into());
                }
                if let Some(eq) = &est.equation {
                    self.expr(&eq.range)?;
                    self.bind(eq.unknown.slot)?;
                    self.expr(&eq.rhs)?;
                }
                return self.expr(&est.value);
            }
            _ => {}
        }
        let mut result = Ok(());
        e.for_each_child(&mut |c| {
            if result.is_ok() {
                result = self.expr(c);
            }
        });
        result
    }
}
