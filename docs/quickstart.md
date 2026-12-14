# First steps with Veri

Run `cargo install --locked --path crates/verilang-cli` from the checkout. To use a local build, run `cargo build --release --locked` and replace `veri` below with `./target/release/veri` or `.\target\release\veri.exe`.

## One question, three checks

Four of ten balls are blue. What is the probability of drawing two blue balls without replacement? The [example](../examples/draw.veri) counts the favourable pairs and divides by all possible pairs.

```veri
answer binomial(4, 2) / binomial(10, 2)
```

```sh
veri check examples/draw.veri
veri run examples/draw.veri
veri run --json examples/draw.veri
```

The checker accepts the program. The interpreter divides six by 45, giving `2/15`. In JSON the fraction has numerator and denominator strings so a host can keep every digit.

## Try algebra

```sh
veri run examples/quartic.veri
veri run examples/proof.veri
veri run examples/paths.veri
```

Change the quartic to `answer solve x^5 - x - 1 = 0 for x`. The exact solver returns `unknown`. Request `answer estimate x^5 - x - 1 = 0 for x in -10..10` to get a numerical enclosure. The answer starts with `1.167303` and the evidence confirms that this interval contains one real root.

## Editing

`veri format --check FILE` checks layout. `veri format FILE` rewrites it. The [editor extension](../veri-vscode/README.md) shows diagnostics on save. Use `veri run -` for a complete program on standard input.
