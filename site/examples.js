// Each entry is executable. The site check runs the whole gallery in WASM.
export const topics = {
  Algebra:'<path d="M3 8q4-4 7 2l4 7q3 5 7-1M4 17q3 4 6-2l4-7q3-5 6-1"/>',
  Proofs:'<path d="m12 2 8 3v6c0 6-5 9-8 11-3-2-8-5-8-11V5zM8 12l3 3 5-6"/>',
  Graphs:'<circle cx="12" cy="5" r="3"/><circle cx="5" cy="19" r="3"/><circle cx="19" cy="19" r="3"/><path d="M10 8 6 16M14 8l4 8M8 19h8"/>',
  Constraints:'<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M3 9h18M3 15h18M9 3v18M15 3v18"/>',
  Probability:'<rect x="3" y="3" width="18" height="18" rx="4"/><path stroke-width="3" d="M8 8h.1M16 16h.1M12 12h.1M8 16h.1M16 8h.1"/>'
};

export const samples = [
  ["factor","Algebra","Factor a polynomial","How does a fourth-degree polynomial split into factors?",
`-- Factor a polynomial
symbol x
let p = x^4 - 5 * x^2 + 4
answer factor(p)`],
  ["induction","Proofs","Sum of squares","Does the formula hold for every natural number?",
`-- The first n squares
prove all n in Nat:
  sum([i^2 for i in 1..n]) =
    n * (n + 1) * (2 * n + 1) / 6`],
  ["graphs","Graphs","Plan a release","Which tasks can run in parallel? Select a layer to highlight it.",
`let edges = [
  ["lint", "build"], ["test", "build"],
  ["test", "review"],
  ["build", "ship"], ["review", "ship"]
]
answer (edges: edges,
  layers: dependency_layers(edges))`],
  ["slots","Constraints","Schedule four jobs","Which orders leave time for review in the first two slots?",
`answer find build, test, release, review in 1..4
  where distinct(build, test, release, review)
    and build < test
    and test < release
    and review <= 2`],
  ["draw","Probability","Draw two blue balls","Four of ten balls are blue. What is the probability of drawing two blue balls without replacement?",
`-- Favourable pairs / all pairs
let blue = binomial(4, 2)
let total = binomial(10, 2)
answer blue / total`],
  ["capacity","Constraints","Twelve jobs, eight early slots","Can nine of twelve jobs fit into the first eight slots?",
`-- Each job requires a distinct slot.
answer find a,b,c,d,e,f,g,h,i,j,k,l in 1..12
  where distinct(a,b,c,d,e,f,g,h,i,j,k,l)
    and a <= 8 and b <= 8 and c <= 8
    and d <= 8 and e <= 8 and f <= 8
    and g <= 8 and h <= 8 and i <= 8`],
  ["cycle","Constraints","Circular deadlines","Can a strict cycle fit in a billion possible time slots?",
`answer count a, b, c in 1..1000000000
  where a < b and b <= c and c <= a`],
  ["roots","Algebra","Solve a quartic","Find and verify all four roots.",
`answer solve x^4 - 5 * x^2 + 4 = 0 for x`],
  ["fraction","Algebra","Partial fractions","Decompose a rational function.",
`symbol x
answer partial_fractions(1 / (x^2 - 1))`],
  ["estimate","Algebra","Estimate a root","Locate a real root and inspect the exact root count.",
`answer estimate x^5 - x - 1 = 0 for x in -10..10`],
  ["integer","Proofs","Integer bounds","Prove an implication using the spacing of integers.",
`prove all x, y in Int:
  x < y implies x + 1 <= y`],
  ["counterexample","Proofs","Find a counterexample","Is every Fermat number prime?",
`prove all n in Nat: is_prime(2^(2^n) + 1)`],
  ["path","Graphs","Trace the shortest path","Which route takes the fewest hops?",
`let edges = [[1,2],[2,3],[3,4],[1,5],[5,4]]
check reachable(edges, 1, 4)
answer shortest_path(edges, 1, 4)`],
  ["dependencies","Graphs","Find prerequisites","What has to happen before shipping?",
`let steps = [["plan","build"], ["build","ship"]]
check not has_cycle(steps)
answer dependencies(steps, "ship")`],
  ["dice","Probability","Roll a die","How likely is an even roll?",
`answer probability([i mod 2 = 0 for i in 1..6])`],
  ["letters","Constraints","Count letters","How many times does the letter r appear in strawberry?",
`answer count c in "strawberry" where c = "r"`],
].map(([id,topic,title,question,source])=>({id,topic,title,question,source}));
