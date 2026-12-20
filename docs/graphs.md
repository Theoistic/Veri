# Graphs and scheduling

Use a list of directed edges. In a dependency graph `[u, v]` means that task `u` must finish before task `v` can start. Both entries have the same type. Text names and whole numbers work. Duplicate edges are harmless, and an edge with any length other than two is an error.

## Which jobs can run together?

```veri
let edges = [["lint", "build"], ["build", "ship"], ["test", "ship"]]
check not has_cycle(edges)
check reachable(edges, "lint", "ship")
answer dependency_layers(edges)
```

```text
check 1: true
check 2: true
answer: [["lint", "test"], ["build"], ["ship"]]
evidence: computed
```

Run [scheduling.veri](../examples/scheduling.veri) with `veri run examples/scheduling.veri`. Lint and test can begin together. Ship must wait for both its prerequisites.

| Function | Interpretation |
| --- | --- |
| `reachable(edges, a, b)` | Is there a directed path? A node reaches itself. |
| `shortest_path(edges, a, b)` | Breadth-first path with the fewest edges, including both endpoints. Returns `[]` if unreachable. Input edge order breaks ties. |
| `connected(edges)` | Are all endpoints connected when directions are ignored? The empty graph returns true. |
| `dependencies(edges, node)` | Every prerequisite once, direct ones first. The node itself is excluded even in a cycle. |
| `has_cycle(edges)` | Does a directed cycle exist anywhere, including a self-loop? |
| `topological_sort(edges)` | A flat ordering with prerequisites first. |
| `dependency_layers(edges)` | Each group consists of all jobs ready after the previous group completes. |

`connected`, `topological_sort` and `dependency_layers` accept an optional list of nodes as a second argument. Use this to include tasks with no edges. Nodes in this list are registered first, followed by endpoints in input order. Initial ties use registration order. Later ties follow the order in which the final prerequisites release their dependents. The two ordering functions report `invalid_argument` on cycles. Check `has_cycle` first if cycles are an expected outcome.

These operations assume unweighted edges. Layers assume unlimited workers and one unit of time per job. Use `search … lowest` for costed state transitions. For constrained scheduling, assign jobs to slots with `find`.

## Draw a dependency graph in the playground

The Graphs example returns both the original edges and the computed layers. Change an edge, run the program and select a layer to see which jobs are ready together. Open **Full result** for the complete report.

```veri
let edges = [["lint", "build"], ["test", "build"], ["build", "ship"]]
answer (edges: edges, layers: dependency_layers(edges))
```

The diagram supports up to 12 layers with 12 tasks per layer and 100 edges. Use text or integer labels up to 14 characters long. Larger results still appear as text.

## What if only one job fits each slot?

```veri
answer find build, test, release, review in 1..4
  where distinct(build, test, release, review)
    and build < test
    and test < release
    and review <= 2
```

The [four-job example](../examples/precedence.veri) has two schedules. Review can occupy slot 1 or 2. In both schedules, test occupies slot 3 and release occupies slot 4.

The solver tightens numeric bounds and removes occupied values until no domain changes. For `distinct` with 4–32 binders and at most 64 different values, it also checks whether a one-to-one assignment exists and removes choices belonging to no complete matching. Larger domains retain the ordinary narrowing rules. On long-running chains of difference constraints, the solver checks for contradictory cycles. Neither optimisation changes the order of surviving solutions.

## How many schedules meet the deadlines?

The [twelve-job puzzle](../corpus/search/deadlines.veri) has one worker and two chains of six jobs. Each chain must finish its second job by slot 4 and its fourth by slot 8. Run `veri run corpus/search/deadlines.veri` to count all **216** schedules.

You can check the count by hand. The deadlines force each block of four slots to contain two jobs from each chain. Choose two slots for the first chain in each block. The second chain fills the other two, and the dependencies fix the order within each chain. This gives `binomial(4, 2)^3 = 216`.

## What happens when jobs cannot fit?

The [capacity example](../examples/capacity.veri) gives twelve jobs twelve slots, then requires nine jobs to finish in the first eight slots. Veri 0.3.0 rules this out in 280 steps. Run `veri run --json examples/capacity.veri` to inspect `steps_used`. The reported 8,916,100,448,256 cases describe the full assignment space covered by the reasoning. They do not count individual assignments visited. The [cycle example](../corpus/search/dependency-cycle.veri) rules out a circular schedule across a billion possible slots per job.

Search can still grow exponentially when many assignments are valid or constraints depend on arbitrary functions. Return a count when you only need the number of solutions. Use a direct graph operation for reachability, connectivity or precedence alone.

## Costs and distances

Each pair in an edge list points from the first endpoint to the second. Include both directions for two-way roads. With equal costs, use `shortest_path` or `bidirectional_path`. Otherwise pass a parallel list of nonnegative numbers to `cheapest_path`. It uses Dijkstra's algorithm. Paths include their endpoints. An unreachable goal yields an empty list. A start equal to the goal yields a one-node path.

```veri
let roads = [[1, 2], [2, 3], [1, 3]]
let minutes = [9, 12, 30]
let path = cheapest_path(roads, minutes, 1, 3)
answer path_cost(roads, minutes, path) * 1 min
```

Check for an empty route before interpreting a cost as a journey. For parallel edges `path_cost` takes the cheapest available link. Costs use a single scale. Attach the physical unit after summing. `astar_path` takes an additional map of lower bounds to the goal. Missing entries default to zero. For each edge from u to v where the goal can be reached from v, h(u) must be at most its cost plus h(v), the bounds must be nonnegative and h(goal) must be zero. Invalid bounds produce an error. Use zero throughout if you have no useful estimate.

See [reasoning puzzles](puzzles.md) for editable examples and the difference between precedence, resource constraints and weighted routes.
