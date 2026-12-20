# Language reference for 0.3.0

A file is one program. Use `--` for comments. Bind names with `let`, define functions with `define`, record checks with `check` and finish with `answer`. A program of checks or proofs can omit the answer.

```veri
define square(x: Number) gives Number = x^2
let sizes = [square(i) for i in 1..4]
check sum(sizes) = 30
answer sizes
```

Numbers are exact rationals by default. `/` divides exactly, `div` takes the floor and `mod` gives the corresponding remainder. `Nat` starts at zero. `Int` includes negative whole numbers. A range includes both endpoints. Units stay attached to quantities, so `answer 2 km + 30 m` gives `2.03 km`.

| Task | Example |
| --- | --- |
| Count ordered outcomes | `answer count a in 1..6, b in 1..6 where a + b = 7` |
| Find assignments | `answer find x in 1..9 where x^2 = 16` |
| Check an instance | `check 0.1 + 0.2 = 0.3` |
| Prove an implication | `prove all x, y in Int: x < y implies x + 1 <= y` |
| Solve exactly | `answer solve [x + y = 3, x^2 + y^2 = 5] for [x, y]` |
| Approximate on request | `answer estimate pi to 8 digits` |

## Algebra

Declare free symbols with `symbol x`. The variable following `for` in a solve is bound there. For `a*x^2+b*x+c=0`, declare `symbol a, b, c` first. Keep every printed condition with its solution. In particular the quadratic branch assumes `a != 0`. Solve the linear case separately if needed.

```veri
symbol x
let f = x^4 - 1
check factor(f) = f
answer partial_fractions(1 / (x^2 - 1))
```

`factor(f)` works over rational coefficients in one variable. It splits off a linear factor for each rational root it finds within its share of the steps, repeated by its multiplicity, so `factor(expand((x - 1001) * (x - 1003) * (x - 1007)))` is `(x - 1001) * (x - 1003) * (x - 1007)`; a factor of degree two or more can stay whole when it has no rational root, or when the steps run out first ([limitations](limitations.md)). `partial_fractions(f)` supports an improper fraction and repeated factors. Each transformation checks the resulting identity. Later substitutions use the written expression, retaining excluded denominator values even when a factor cancels; so do those after `simplify` and `expand` of a formula that divides by its symbols or takes `sqrt` or `log` of them.

`pi` and `exp(1)` are exact symbolic constants. `e` remains an ordinary name. Cube roots use `a^(1 / 3)`. Some nested and mixed roots remain formulas. For instance `(sqrt(2) + sqrt(3))^2` simplifies to `5 + 2 * sqrt(6)`. See [limitations](limitations.md) for unsupported operations and [the grammar](grammar.md) for full syntax.
