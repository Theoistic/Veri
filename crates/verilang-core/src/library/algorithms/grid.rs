//! Matrix utilities use ordinary lists, including compact integer ranges.
use super::*;

fn rectangle(name: &str, m: &[Vec<Value>]) -> Result<usize, LibError> {
    let w = m.first().map_or(0, Vec::len);
    if m.iter().any(|r| r.len() != w) {
        return Err(invalid(
            name,
            "a rectangular matrix",
            "rows of different lengths",
        ));
    }
    Ok(w)
}

fn product(name: &str, a: &[Vec<Value>], b: &[Vec<Value>], cx: &mut LibCx<'_>) -> LibResult {
    let w = rectangle(name, b)?;
    if rectangle(name, a)? != b.len() || b.is_empty() || w == 0 {
        return Err(invalid(
            name,
            "compatible nonempty matrices",
            "incompatible dimensions",
        ));
    }
    ensure_memory(
        cx,
        (a.len() as u64)
            .saturating_mul(w as u64)
            .saturating_mul(128),
    )?;
    let mut result = Vec::new();
    for row in a {
        let mut out = Vec::new();
        for j in 0..w {
            let mut sum = Rat::zero();
            for (x, r) in row.iter().zip(b) {
                let (Value::Number(x), Value::Number(y)) = (x, &r[j]) else {
                    return Err(unexpected(name));
                };
                cx.budget.charge(1)?;
                let term = x * y;
                cx.budget.charge_other_op(&[x, y, &term])?;
                cx.budget.check_digits(&term)?;
                sum = add(&sum, &term, cx)?;
            }
            out.push(Value::Number(sum));
        }
        result.push(Value::list(out));
    }
    Ok(Value::list(result))
}
pub(super) fn call(name: &str, args: &[Value], cx: &mut LibCx<'_>) -> LibResult {
    let Some((input, rest)) = args.split_first() else {
        return Err(unexpected(name));
    };
    if let ("reshape", [width]) = (name, rest) {
        let w = positive(name, width)?;
        let xs = list(name, input, cx)?;
        if !xs.len().is_multiple_of(w) {
            return Err(invalid(name, "complete rows", "a partial row"));
        }
        ensure_memory(cx, (xs.len() as u64).saturating_mul(160))?;
        return Ok(Value::list(
            xs.chunks(w).map(|r| Value::list(r.to_vec())).collect(),
        ));
    }
    let m = rows(name, input, cx)?;
    if name == "flatten" {
        return Ok(Value::list(m.into_iter().flatten().collect()));
    }
    let w = rectangle(name, &m)?;
    match (name, rest) {
        ("matmul", [right]) => product(name, &m, &rows(name, right, cx)?, cx),
        ("transpose", []) => Ok(Value::list(
            (0..w)
                .map(|j| Value::list(m.iter().map(|r| r[j].clone()).collect()))
                .collect(),
        )),
        ("blocks", [h, b]) => {
            let (h, b) = (positive(name, h)?, positive(name, b)?);
            if !m.len().is_multiple_of(h) || !w.is_multiple_of(b) {
                return Err(invalid(
                    name,
                    "blocks that tile the grid",
                    "a partial block",
                ));
            }
            let mut out = Vec::new();
            for band in m.chunks(h) {
                for x in (0..w).step_by(b) {
                    out.push(Value::list(
                        band.iter()
                            .flat_map(|r| r[x..x + b].iter().cloned())
                            .collect(),
                    ));
                }
            }
            Ok(Value::list(out))
        }
        _ => Err(unexpected(name)),
    }
}
