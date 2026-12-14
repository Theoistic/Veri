# What the evidence covers

| Evidence | What to retain |
| --- | --- |
| `computed` | The result of evaluating the program with its assumptions |
| `exhaustive` | The domain searched and the count covered |
| `solved` | Verified candidates, conditions, rejected candidates and whether the list is complete |
| `estimated` | Requested digits, bounds, range and any separate root count |
| `observed` | Host input, clock and tool provenance |
| `proved` or `refuted` | The exact claim and its method or counterexample |
| `unknown` | No supported method settled the question |

## Algebra and numerical limits

- Polynomial factoring uses bounded Kronecker interpolation over the rationals. It stops trying a degree beyond 4,096 combinations or an unsupported sample size. A remaining cofactor can be reducible. Multiplying back checks the identity, without certifying irreducibility.
- Exact solving uses rational factors, linear and quadratic formulas and selected radical forms, including isolated chains and sums or differences of two square roots against rational targets. A Sturm count gives the number of distinct real roots for supported nonzero univariate polynomials. Higher-degree solutions may be partial or unknown. The zero polynomial has infinitely many roots and gets no finite count.
- Symbolic results apply only under the printed conditions. Two-equation elimination needs a suitable linear equation. General nonlinear systems and arbitrary transcendental inverses are outside this method.
- Mixed and nested radicals, cube roots, `pi` and `exp(1)` can remain symbolic. Equality can be undecidable. Some numeric operations such as flooring a sum of unrelated radicals require an approximation or a reformulation.
- Numerical scans can miss close or touching roots. `root_count` counts each distinct root once and includes interval endpoints. `all_roots_found` records whether the scan located them all. Without an exact count a scan cannot establish absence.

## Proof, execution and hosting

Integer elimination covers conjunctions of affine comparisons implying a comparison over `Int` and `Nat`. It uses up to 12 variables, 128 rows and checked integer arithmetic. It can prove implications by contradiction. Failure to derive a contradiction leaves the result unknown. A finite claim that calls a host tool is evaluated in one pass. Claims requiring live observations across an infinite domain remain unknown.

Budgets limit work and result sizes. Inspect `ok` before relying on evidence. Check records can survive a later execution error. A host is responsible for the effects and duration of its callbacks. Give untrusted programs only the capabilities they need and apply external time and input limits.
