# Reasoning puzzles

Open the [puzzle collection](https://theoistic.github.io/Veri/#puzzles) or run a file locally with `veri run examples/puzzles/hanoi.veri`. Each puzzle page shows the question as a person would ask it, the program a model writes for it, the interpreter's result and the reply the model gives from that result. The playground runs the same source in a browser worker. Change a value and press Run. Reset restores the original. The full result includes the interpreter's evidence and all returned states.

## From a question to a model

1. Decide what one possible answer looks like. For a seating puzzle, each person has a numbered seat. For a crossing, each traveller has a bank.
2. Write the rules separately from the question. Use `find` to return choices, `count` to count them and `search` to reach a goal with the fewest moves of equal cost.
3. Check the answer against the original question. An exhaustive result concerns the rules you supplied. A missing rule can change the answer.

## Tower of Hanoi

[Replay four disks](https://theoistic.github.io/Veri/#play/hanoi). A state lists the peg of every disk, smallest first. A candidate move selects a disk and destination. A smaller disk on either the source or destination blocks it. The search returns both endpoints and every state along the way.

For three pegs, moving the largest disk requires moving the smaller tower aside and rebuilding it. That gives a minimum of `2^n - 1` moves. The [ten-disk version](https://theoistic.github.io/Veri/#play/hanoi-direct) uses this structure. Disk i moves every `2^i` turns, starting at turn `2^(i - 1)`. Its direction depends on the parity of its distance from the largest disk. Compare the two programs with four disks. Both return the same 16 states. Large inputs still require exponential output space.

The [river crossing](https://theoistic.github.io/Veri/#play/river) and [water jugs](https://theoistic.github.io/Veri/#play/jugs) use the same general search construct with different rules for legal successors.

## Sudoku and uniqueness

[Edit the board](https://theoistic.github.io/Veri/#play/sudoku). A blank cell accepts any digit. A clue fixes its domain to a single digit. The program numbers positions from 1 to 81 and groups them into rows, columns and boxes.

```veri
let cells = reshape(1..81, 9)
let groups = flatten([cells, transpose(cells), blocks(cells, 3, 3)])
```

The expression `assignments(options, groups, 2)` requires different values at the positions in each group. Zero boards means a contradiction. One board means the solver exhausted the possibilities after finding one. Two boards establish ambiguity, and more solutions may exist. A resource error leaves the question open. Try entering the same clue twice in a row or clearing the board. In a [Latin square](https://theoistic.github.io/Veri/#play/latin) the box rule disappears.

The solver removes values unsupported by a matching, propagates changes to intersecting groups and branches on a position with the fewest remaining choices. It accepts at most 64 distinct candidate values across domains. Use `find` for mixed clues such as adjacency or arithmetic. The [five houses puzzle](https://theoistic.github.io/Veri/#play/einstein) numbers houses instead of enumerating five permutations independently.

## Travel and schedules

The [road network](https://theoistic.github.io/Veri/#play/route) uses directed edges and a cost per edge. Change the last length from 110 to 45 and rerun. The direct road now wins. The [fastest trip](https://theoistic.github.io/Veri/#play/fastest) uses minutes instead, with consistent lower bounds for A*. The [stopover](https://theoistic.github.io/Veri/#play/waypoint) splits the problem at a mandatory stop. See the [graph guide](graphs.md).

Use explicit distances, speeds, fuel prices, breaks and timetable entries. The examples contain illustrative data. They do not consult traffic, maps, flight schedules or time-zone services. The [great-circle estimate](https://theoistic.github.io/Veri/#play/globe) assumes a spherical Earth and returns kilometres along its surface.

For [job dependencies](https://theoistic.github.io/Veri/#play/scheduling), layers show parallel work with equal durations and unlimited workers. With one worker and deadlines, [assign distinct slots](https://theoistic.github.io/Veri/#play/deadlines) instead.

## Limits of the examples

The knight's tour uses a greedy rule. Success on its starting board gives a checkable tour. Failure to extend a different start would leave existence unsettled. The travelling salesman example enumerates permutations and the packing example enumerates subsets. Keep inputs small and inspect the [limits](limitations.md). Visualisations use the shape of each example's result. Edits that produce a different kind of answer show the interpreter transcript.
