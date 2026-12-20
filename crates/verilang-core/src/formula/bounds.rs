//! The sign of a constant formula whose only symbol is `pi`, by interval arithmetic on
//! fractions.
//!
//! Tidying and the generalised fractions of `tidy.rs` must not treat `sqrt(pi - 4)` as a
//! number: its radicand is negative. The formula code cannot reach the mathematics library, so
//! the sign is decided here with guaranteed bounds: `pi` lies between its first 50 decimals and
//! that value plus `10^-50`, and every operation rounds its bounds outward to a multiple of
//! `10^-60`. A sign the bounds do not decide is unknown; nothing is guessed.

use super::FormulaError;
use super::repr::{Formula, Func, Kind, fold};
use crate::budget::Budget;
use crate::num::{Int, Rat};

/// The first 50 decimals of pi, truncated: a lower bound; adding `10^-50` gives an upper one.
const PI_50: &str = "3.14159265358979323846264338327950288419716939937510";

/// The grid the bounds are rounded out to: `10^-GRID`.
const GRID: u64 = 60;

/// Bounds larger than this many decimal digits are given up, which keeps every step small.
const MAX_DIGITS: u64 = 400;

/// What the sign of a formula is known to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ConstSign {
    /// The formula has a symbol other than `pi`.
    Symbolic,
    /// A constant whose bounds do not decide the sign, or which has a part the bounds do not
    /// cover (`sin`, `cos`, `exp`, `log`, a power that is not whole).
    Unknown,
    /// A constant of this sign: -1, 0 or 1.
    Sign(i8),
}

/// The sign of `f`, as the module documentation describes. One step per node.
pub(super) fn const_sign(f: &Formula, budget: &mut Budget) -> Result<ConstSign, FormulaError> {
    let (symbolic, bounds) = bounds_of(f, budget)?;
    if symbolic {
        return Ok(ConstSign::Symbolic);
    }
    Ok(match bounds {
        Some((lo, _)) if lo.signum() > 0 => ConstSign::Sign(1),
        Some((_, hi)) if hi.signum() < 0 => ConstSign::Sign(-1),
        Some((lo, hi)) if lo.is_zero() && hi.is_zero() => ConstSign::Sign(0),
        _ => ConstSign::Unknown,
    })
}

/// Whether `f` has a symbol other than `pi`, and its bounds. One step per node.
fn bounds_of(f: &Formula, budget: &mut Budget) -> Result<(bool, Option<(Rat, Rat)>), FormulaError> {
    let mut symbolic = false;
    let bounds = fold(f, budget, |node, args: Vec<Option<(Rat, Rat)>>, _| {
        Ok(node_bounds(node, &args, &mut symbolic))
    })?;
    Ok((symbolic, bounds))
}

/// Guaranteed bounds `[lo, hi]` on a constant formula whose only symbol is `pi`, as the
/// module documentation describes: `None` when it has another symbol or a part the bounds do
/// not cover. Two constants whose bounds do not meet are different values. One step per node.
pub fn const_bounds(f: &Formula, budget: &mut Budget) -> Result<Option<(Rat, Rat)>, FormulaError> {
    let (symbolic, bounds) = bounds_of(f, budget)?;
    Ok(if symbolic { None } else { bounds })
}

/// One node's entry: the node, whether it has a symbol other than `pi`, its bounds.
type Shared = (Formula, bool, Option<(Rat, Rat)>);

/// What [`const_bounds_shared`] found for each node it visited, by the node's address, with
/// the node kept alive so that no other node takes the address while the table lives: whether
/// the part has a symbol other than `pi`, and its bounds.
#[derive(Default)]
pub struct SharedBounds(crate::fixed_hash::FixedHashMap<usize, Shared>);

/// [`const_bounds`] on the coarser grid `10^-SHARED_GRID`, a part shared with a formula
/// bounded before with the same table taken from the table instead of being computed again:
/// `c * 1`, `c * 2`, … bound `c` once. One step per node computed.
pub fn const_bounds_shared(
    f: &Formula,
    budget: &mut Budget,
    table: &mut SharedBounds,
) -> Result<Option<(Rat, Rat)>, FormulaError> {
    let _grid = GridGuard(GRID_DIGITS.with(|c| c.replace(SHARED_GRID)));
    // Post-order with an explicit stack, as `fold`, a known node a leaf.
    let mut stack: Vec<(&Formula, bool)> = vec![(f, false)];
    let mut results: Vec<(bool, Option<(Rat, Rat)>)> = Vec::new();
    while let Some((node, expanded)) = stack.pop() {
        if !expanded {
            if let Some((_, sym, b)) = table.0.get(&node.address()) {
                results.push((*sym, b.clone()));
                continue;
            }
            stack.push((node, true));
            let (a, b) = node.children();
            if let Some(b) = b {
                stack.push((b, false));
            }
            if let Some(a) = a {
                stack.push((a, false));
            }
            continue;
        }
        let n = match node.children() {
            (Some(_), Some(_)) => 2,
            (Some(_), None) | (None, Some(_)) => 1,
            (None, None) => 0,
        };
        let start = results.len().checked_sub(n).ok_or(FormulaError::Internal)?;
        let args = results.split_off(start);
        budget.charge(1)?;
        let mut symbolic = args.iter().any(|(s, _)| *s);
        let bounds: Vec<Option<(Rat, Rat)>> = args.into_iter().map(|(_, b)| b).collect();
        let b = node_bounds(node, &bounds, &mut symbolic);
        table
            .0
            .insert(node.address(), (node.clone(), symbolic, b.clone()));
        results.push((symbolic, b));
    }
    match results.pop() {
        Some((false, b)) if results.is_empty() => Ok(b),
        Some((true, _)) if results.is_empty() => Ok(None),
        _ => Err(FormulaError::Internal),
    }
}

/// Whether `f` has no symbol but `pi`: a constant. Only the nodes that hold a symbol are
/// visited, each counted against the walk meter (`budget::walk`); once it is spent the answer
/// is no, and the run ends in `out_of_steps`.
pub fn only_pi(f: &Formula) -> bool {
    let mut stack = vec![f];
    while let Some(node) = stack.pop() {
        if !node.has_symbols() {
            continue;
        }
        if !crate::budget::walk::tick(1) {
            return false;
        }
        match node.kind() {
            Kind::Sym(s) if s.name() != "pi" => return false,
            _ => {
                let (a, b) = node.children();
                stack.extend(a);
                stack.extend(b);
            }
        }
    }
    true
}

std::thread_local! {
    /// The digits of the grid in use: [`GRID`], or [`SHARED_GRID`] inside
    /// [`const_bounds_shared`].
    static GRID_DIGITS: std::cell::Cell<u64> = const { std::cell::Cell::new(GRID) };
}

/// The grid of [`const_bounds_shared`], `10^-SHARED_GRID`: coarser, so that bounding many
/// values costs little time, and still fine enough to tell ordinary values apart.
const SHARED_GRID: u64 = 20;

/// Puts back the grid in use when dropped.
struct GridGuard(u64);

impl Drop for GridGuard {
    fn drop(&mut self) {
        GRID_DIGITS.with(|c| c.set(self.0));
    }
}

/// `10^GRID`, or the grid in use.
fn grid() -> Int {
    Int::from_i64(10).pow(GRID_DIGITS.with(std::cell::Cell::get))
}

/// `[lo, hi]` rounded out to the grid; `None` when a bound is too large.
fn out(lo: Rat, hi: Rat) -> Option<(Rat, Rat)> {
    if !lo.fits_digits(MAX_DIGITS) || !hi.fits_digits(MAX_DIGITS) {
        return None;
    }
    let g = Rat::from_int(grid());
    let down = |x: &Rat| Rat::new((x * &g).floor(), grid()).ok();
    let up = |x: &Rat| Rat::new((x * &g).ceil(), grid()).ok();
    Some((down(&lo)?, up(&hi)?))
}

/// The smallest and largest of some fractions.
fn hull(xs: [Rat; 4]) -> Option<(Rat, Rat)> {
    let lo = xs.iter().min()?.clone();
    let hi = xs.iter().max()?.clone();
    Some((lo, hi))
}

fn node_bounds(
    node: &Formula,
    args: &[Option<(Rat, Rat)>],
    symbolic: &mut bool,
) -> Option<(Rat, Rat)> {
    let arg = |i: usize| args.get(i).cloned().flatten();
    match node.kind() {
        Kind::Num(r) => Some((r.clone(), r.clone())),
        Kind::Sym(s) if s.name() == "pi" => {
            let lo = Rat::parse_number_text(PI_50, 100).ok()?;
            let unit = Rat::new(Int::one(), Int::from_i64(10).pow(50)).ok()?;
            let hi = &lo + &unit;
            Some((lo, hi))
        }
        Kind::Sym(_) => {
            *symbolic = true;
            None
        }
        Kind::Neg(_) => {
            let (lo, hi) = arg(0)?;
            Some((hi.neg(), lo.neg()))
        }
        Kind::Call(Func::Abs, _) => {
            let (lo, hi) = arg(0)?;
            if lo.signum() >= 0 {
                Some((lo, hi))
            } else if hi.signum() <= 0 {
                Some((hi.neg(), lo.neg()))
            } else {
                let top = lo.neg().max(hi);
                Some((Rat::zero(), top))
            }
        }
        Kind::Call(Func::Sqrt, _) => {
            let (lo, hi) = arg(0)?;
            if lo.is_negative() {
                return None;
            }
            out(sqrt_down(&lo)?, sqrt_up(&hi)?)
        }
        Kind::Call(Func::Exp, _) => {
            let (lo, hi) = arg(0)?;
            out(exp_bound(&lo, false)?, exp_bound(&hi, true)?)
        }
        // 1 - 1 / x <= log(x) <= x - 1.
        Kind::Call(Func::Log, _) => {
            let (lo, hi) = arg(0)?;
            if lo.signum() <= 0 {
                return None;
            }
            out(&Rat::one() - &lo.recip().ok()?, &hi - &Rat::one())
        }
        Kind::Call(Func::Sin | Func::Cos, _) => Some((Rat::from_i64(-1), Rat::one())),
        Kind::Add(..) | Kind::Sub(..) | Kind::Mul(..) | Kind::Div(..) => {
            let (a, b) = (arg(0)?, arg(1)?);
            let (lo, hi) = match node.kind() {
                Kind::Add(..) => (&a.0 + &b.0, &a.1 + &b.1),
                Kind::Sub(..) => (&a.0 - &b.1, &a.1 - &b.0),
                Kind::Mul(..) => hull([&a.0 * &b.0, &a.0 * &b.1, &a.1 * &b.0, &a.1 * &b.1])?,
                _ => {
                    if b.0.signum() <= 0 && b.1.signum() >= 0 {
                        return None;
                    }
                    let (r0, r1) = (b.1.recip().ok()?, b.0.recip().ok()?);
                    hull([&a.0 * &r0, &a.0 * &r1, &a.1 * &r0, &a.1 * &r1])?
                }
            };
            out(lo, hi)
        }
        Kind::Pow(..) => {
            let (a, (e, e_hi)) = (arg(0)?, arg(1)?);
            if e != e_hi || !e.is_whole() {
                return None;
            }
            let n = e.to_i64().filter(|n| n.unsigned_abs() <= 64)?;
            let (lo, hi) = if n < 0 {
                if a.0.signum() <= 0 && a.1.signum() >= 0 {
                    return None;
                }
                (a.1.recip().ok()?, a.0.recip().ok()?)
            } else {
                a
            };
            let k = n.unsigned_abs();
            let p = |x: &Rat| x.pow(&Rat::from_u64(k), 100_000).ok();
            let (pl, ph) = (p(&lo)?, p(&hi)?);
            if k % 2 == 1 || lo.signum() >= 0 {
                out(pl, ph)
            } else if hi.signum() <= 0 {
                out(ph, pl)
            } else {
                let top = pl.max(ph);
                out(Rat::zero(), top)
            }
        }
    }
}

/// A lower (`up` false) or upper bound on `exp(x)`, on the grid: the series to the term
/// `y^45 / 45!` for `y = |x| / 2^m <= 1/2`, whose remainder is below `2 y^46 / 46!`, squared `m`
/// times, every step rounded outward; `exp(-x) = 1 / exp(x)`. `None` for `|x| > 1000`.
fn exp_bound(x: &Rat, up: bool) -> Option<Rat> {
    const TERMS: i64 = 45;
    if x.abs() > Rat::from_i64(1000) {
        return None;
    }
    if x.is_negative() {
        return exp_bound(&x.neg(), !up)?.recip().ok();
    }
    let g = Rat::from_int(grid());
    let round = |v: &Rat, up: bool| {
        let s = &(v * &g);
        Rat::new(if up { s.ceil() } else { s.floor() }, grid()).ok()
    };
    let half = Rat::new(Int::one(), Int::from_i64(2)).ok()?;
    let mut y = x.clone();
    let mut m = 0u32;
    while y > half {
        y = &y * &half;
        m += 1;
    }
    let y = round(&y, up)?;
    // Horner: 1 + y (1 + y / 2 (1 + y / 3 (…))), every term positive.
    let mut t = Rat::one();
    for k in (1..=TERMS).rev() {
        t = round(
            &(&Rat::one() + &(&(&y * &t) * &Rat::new(Int::one(), Int::from_i64(k)).ok()?)),
            up,
        )?;
    }
    if up {
        let mut fact = Int::one();
        for k in 2..=TERMS + 1 {
            fact = &fact * &Int::from_i64(k);
        }
        let rest = &(&y.pow(&Rat::from_i64(TERMS + 1), 100_000).ok()? * &Rat::from_i64(2))
            * &Rat::new(Int::one(), fact).ok()?;
        t = round(&(&t + &rest), true)?;
    }
    for _ in 0..m {
        t = round(&(&t * &t), up)?;
        if !t.fits_digits(MAX_DIGITS) {
            return None;
        }
    }
    Some(t)
}

/// A lower bound on `sqrt(x)` for `x >= 0`, on the grid.
fn sqrt_down(x: &Rat) -> Option<Rat> {
    let g2 = Rat::from_int(grid().pow(2));
    let n = (x * &g2).floor().to_nat()?;
    Rat::new(Int::from(n.isqrt()), grid()).ok()
}

/// An upper bound on `sqrt(x)` for `x >= 0`, on the grid.
fn sqrt_up(x: &Rat) -> Option<Rat> {
    let g2 = Rat::from_int(grid().pow(2));
    let n = (x * &g2).ceil().to_nat()?;
    let r = Int::from(n.isqrt());
    Rat::new(&r + &Int::one(), grid()).ok()
}
