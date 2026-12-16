import { preview } from "./replay.js?v=0.2.0-rc2";
import { programs } from "./programs.js?v=0.2.0-rc2";

// Keep the runnable files as the single source for both the CLI and the browser.
// Each puzzle pairs a question as a person would ask it with the reply a model gives
// after running the program. Replies are plain text: blank lines separate paragraphs.
const catalog = [
  {id: "hanoi", topic: "Moves", title: "Tower of Hanoi",
   question: "Move a four-disk tower from peg 1 to peg 3, never placing a larger disk on a smaller one. What is the shortest sequence?",
   ask: "I have a Tower of Hanoi with 4 disks stacked on peg 1, smallest on top, and two empty pegs, 2 and 3. I can move one top disk at a time to another peg, but never onto a smaller disk. What is the smallest number of moves to get the whole tower onto peg 3, and what are the moves?",
   reply: "It takes 15 moves. Disks are numbered by size, 1 the smallest.\n\n1. Disk 1: peg 1 to peg 2.\n2. Disk 2: peg 1 to peg 3.\n3. Disk 1: peg 2 to peg 3.\n4. Disk 3: peg 1 to peg 2.\n5. Disk 1: peg 3 to peg 1.\n6. Disk 2: peg 3 to peg 2.\n7. Disk 1: peg 1 to peg 2.\n8. Disk 4: peg 1 to peg 3.\n9. Disk 1: peg 2 to peg 3.\n10. Disk 2: peg 2 to peg 1.\n11. Disk 1: peg 3 to peg 1.\n12. Disk 3: peg 2 to peg 3.\n13. Disk 1: peg 1 to peg 2.\n14. Disk 2: peg 2 to peg 3.\n15. Disk 1: peg 2 to peg 3.\n\nI tracked each disk's peg and let Veri search every legal move. The search was exhaustive, so no shorter sequence exists under these rules."},
  {id: "sudoku", topic: "Grids", title: "Sudoku",
   question: "Does this board have exactly one solution? Edit the clues and check again.",
   ask: "Can you solve this Sudoku and tell me whether it has exactly one solution? Each row, each column and each 3x3 box must contain the digits 1 to 9 once. Blanks are shown as dots.\n\n53..7....\n6..195...\n.98....6.\n8...6...3\n4..8.3..1\n7...2...6\n.6....28.\n...419..5\n....8..79",
   reply: "Yes, the puzzle has exactly one solution.\n\n534678912\n672195348\n198342567\n859761423\n426853791\n713924856\n961537284\n287419635\n345286179\n\nI gave Veri the clues, let every blank take any digit from 1 to 9, and required distinct digits in each row, column and 3x3 box. I asked the search for up to two solutions. It found only this one, and the search covers every possibility, so no other filling of the grid satisfies the rules. Change a clue and run it again to see whether the answer stays unique."},
  {id: "route", topic: "Travel", title: "Shortest road trip",
   question: "Which route from A to D covers the fewest kilometres? Change the road lengths to compare.",
   ask: "I need to drive from town A to town D. The roads are one-way: A to B is 40 km, B to D is 50 km, A to C is 30 km, C to D is 75 km, and there is a direct road from A to D of 110 km. Which route is shortest, and how long is it?",
   reply: "The shortest route is A to B to D, 90 km in total.\n\n1. Drive from A to B (40 km).\n2. Drive from B to D (50 km).\n\nI listed the five one-way roads with their lengths and let Veri find the cheapest path with Dijkstra's algorithm. That method is guaranteed to find the shortest route when no length is negative, so no shorter route exists on these roads. The total is an exact sum of the lengths you gave."},
  {id: "river", topic: "Moves", title: "Across the river",
   question: "Ferry a wolf, goat and cabbage across. Carry one at a time and never leave a predator with its food.",
   ask: "A farmer has to get a wolf, a goat and a cabbage across a river. The boat holds the farmer and at most one of them. Left without the farmer, the wolf eats the goat and the goat eats the cabbage. What is the smallest number of crossings, and what should the farmer carry each time?",
   reply: "The farmer needs 7 crossings.\n\n1. Take the goat across.\n2. Return alone.\n3. Take the wolf across.\n4. Bring the goat back.\n5. Take the cabbage across.\n6. Return alone.\n7. Take the goat across.\n\nI recorded which bank the farmer, wolf, goat and cabbage are on and let Veri search every safe crossing. The search was exhaustive, so no plan with fewer crossings exists under these rules."},
  {id: "queens", topic: "Grids", title: "Eight queens",
   question: "How many ways can eight queens share a chessboard without attacking each other?",
   ask: "In how many ways can I place eight queens on an ordinary 8 by 8 chessboard so that no two queens attack each other? A queen attacks along its row, its column and both diagonals. Please list every arrangement too.",
   reply: "There are 92 ways to place eight queens so that none attacks another.\n\nEach arrangement has exactly one queen per row, so I describe it by the queen's column in rows 1 to 8. The first one found is 1, 5, 8, 6, 3, 7, 2, 4: column 1 in row 1, column 5 in row 2, and so on. The full list of all 92 is in the result.\n\nI placed queens one row at a time and kept only columns that share no column or diagonal with the queens above. To halve the work, row 1 used only the left half of the board, and each result was mirrored to give the right half. Veri reports an exhaustive search over 12,734 cases, so no arrangement was missed under these rules. Rotations and reflections are counted as different arrangements."},
  {id: "logic", topic: "Logic", title: "Who owns which pet?",
   question: "Ana has no cat. Ben has neither dog nor cat. Cy has no fish. Match each person to one pet.",
   ask: "Ana, Ben and Cy each own exactly one pet, and the pets are a cat, a dog and a fish, one each. Ana does not own the cat. Ben owns neither the dog nor the cat. Cy does not own the fish. Who owns which pet, and is that the only possible answer?",
   reply: "Ana owns the dog, Ben owns the fish and Cy owns the cat.\n\nBen can only have the fish, since he has neither the dog nor the cat. That leaves the cat and the dog for Ana and Cy, and Ana cannot have the cat, so she has the dog and Cy has the cat.\n\nI gave each person one of the three pets, required them to be different, and stated the three clues as rules. Veri checked all 27 ways of handing out the pets and found exactly one that fits, so this is the only answer under these clues."},
  {id: "scheduling", topic: "Planning", title: "Release dependencies",
   question: "Which jobs can run together, and when can shipping start?",
   ask: "Our release pipeline has five jobs: lint, test, build, review and ship. Build has to wait for lint and test, review has to wait for test, and ship has to wait for build and review. Any jobs whose prerequisites are done can run at the same time. Which jobs can run together, and in how many rounds can we reach ship?",
   reply: "The pipeline takes 3 rounds, and ship can start in the third.\n\n1. Run lint and test together.\n2. Run build and review together.\n3. Run ship.\n\nI listed each \"must wait for\" rule as a pair of jobs and let Veri group them into layers, where every job in a layer has all its prerequisites in earlier layers. The grouping follows directly from the rules, and with ship depending on build, which depends on lint and test, no plan can finish in fewer than 3 rounds. It assumes every job takes one round and there is no limit on how many run at once."},
  {id: "fastest", topic: "Travel", title: "Race the clock",
   question: "Which roads get you from A to D fastest? Compare minutes with the shortest trip.",
   ask: "I need to get from town A to town D as fast as possible. The one-way roads take: A to B 40 minutes, B to D 50 minutes, A to C 22 minutes, C to D 35 minutes, and A straight to D 70 minutes. From A, B and C, D is at least 50, 40 and 30 minutes away respectively, whatever road you take. Which route is fastest, and how long does it take?",
   reply: "The fastest route is A to C to D, and it takes 57 minutes.\n\n1. Drive from A to C (22 minutes).\n2. Drive from C to D (35 minutes).\n\nI gave Veri the five one-way roads with their minutes and ran an A* search, using your minimum times to D as its guide. Those minimums never overstate the real time, and no road drops them by more than the road itself takes, so the search is guaranteed to return a route with the fewest total minutes under the stated road times. It does not account for traffic or any roads you did not mention."},
  {id: "sudoku-hard", topic: "Grids", title: "Sudoku challenge",
   question: "Can the same constraints solve a sparse board and rule out a second solution?",
   ask: "Please solve this Sudoku. Fill every blank so that each row, each column and each 3x3 box contains the digits 1 to 9 exactly once. It has only 21 clues, so please also check whether the solution is unique. Blanks are shown as dots.\n\n8........\n..36.....\n.7..9.2..\n.5...7...\n....457..\n...1...3.\n..1....68\n..85...1.\n.9....4..",
   reply: "The puzzle has exactly one solution.\n\n812753649\n943682175\n675491283\n154237896\n369845721\n287169534\n521974368\n438526917\n796318452\n\nI gave each blank the options 1 to 9, kept each clue fixed, and asked Veri for up to two grids in which every row, column and 3x3 box holds distinct digits. The search is exhaustive, and it returned only one grid, so no second solution exists. The puzzle is well posed despite having so few clues."},
  {id: "itinerary", topic: "Travel", title: "Arrival and fuel",
   question: "Leave at 08:30, drive 150 km at 75 km/h and 90 km at 60 km/h with a half-hour break. When do you arrive and what does fuel cost?",
   ask: "I leave at 08:30 and drive 150 km at 75 km/h, then take a 30-minute break, then drive another 90 km at 60 km/h. My car uses 6 litres of fuel per 100 km and fuel costs 1.50 per litre. What time do I arrive, how many litres do I use, and what does the fuel cost?",
   reply: "You arrive at 12:30, using 14.4 litres of fuel that cost 21.60.\n\nThe first leg takes 2 hours and the second 1.5 hours, so with the 30-minute break the trip lasts 4 hours from 08:30. The 240 km at 6 litres per 100 km comes to 14.4 litres, and at 1.50 per litre that is 21.60.\n\nVeri divided each distance by its speed with units attached, added the break to the start time and worked out the fuel. The figures are exact. They assume the stated speeds hold for the whole of each leg, with no traffic or stops beyond the break."},
  {id: "einstein", topic: "Logic", title: "Five houses",
   question: "Use the fifteen clues to place each attribute in its house. Who keeps the fish?",
   ask: "Five houses in a row are numbered 1 to 5 from the left. Each has a different colour (blue, green, red, white, yellow), nationality (Brit, Dane, German, Norwegian, Swede), drink (beer, coffee, milk, tea, water), cigar (Blend, Bluemaster, Dunhill, Pall Mall, Prince) and pet (birds, cats, dogs, fish, horses). The Norwegian is in house 1, next to blue; house 3 drinks milk. The Brit lives in the red house, the Swede keeps dogs, the Dane drinks tea, the German smokes Prince. Green, just left of white, drinks coffee. Yellow smokes Dunhill, Pall Mall keeps birds, Bluemaster drinks beer. Blend is next to the cats and to water; horses are next to Dunhill. Who keeps the fish?",
   reply: "The German keeps the fish.\n\n1. Yellow house: Norwegian, water, Dunhill, cats.\n2. Blue house: Dane, tea, Blend, horses.\n3. Red house: Brit, milk, Pall Mall, birds.\n4. Green house: German, coffee, Prince, fish.\n5. White house: Swede, beer, Bluemaster, dogs.\n\nI gave each colour, nationality, drink, brand and pet a house number from 1 to 5, required each group to be all different, and wrote each clue as an equation. Veri checked every possible assignment and found exactly one that meets all the clues, so this answer is the only one the clues allow."},
  {id: "jugs", topic: "Moves", title: "Water jugs",
   question: "With a 3-litre jug and a 5-litre jug, measure exactly 4 litres in the fewest moves.",
   ask: "I have an empty 3-litre jug, an empty 5-litre jug and a tap. In one move I can fill a jug to the top, empty a jug, or pour one jug into the other until the first is empty or the second is full. The jugs have no markings. What is the smallest number of moves to get exactly 4 litres in the 5-litre jug, and what are the moves?",
   reply: "You need 6 moves.\n\n1. Fill the 5-litre jug.\n2. Pour from the 5-litre jug into the 3-litre jug, leaving 2 litres in the 5-litre jug.\n3. Empty the 3-litre jug.\n4. Pour the 2 litres into the 3-litre jug.\n5. Fill the 5-litre jug again.\n6. Top up the 3-litre jug from the 5-litre jug. That takes 1 litre and leaves exactly 4 litres in the 5-litre jug.\n\nI tracked how much water is in each jug and let Veri try all six moves from every state. The search was exhaustive, so no shorter sequence exists under these rules."},
  {id: "knight", topic: "Moves", title: "Knight’s tour",
   question: "Visit each square of a 5 × 5 board once. What happens if you favour moves with fewer exits?",
   ask: "A knight starts in the top-left corner of a 5 by 5 board. The squares are numbered 1 to 25, row by row from the top left. The knight must visit every square exactly once. At each move, go to the unvisited square that has the fewest onward moves to unvisited squares, and break ties by taking the lower-numbered square. Does this rule complete the tour, and what is the route?",
   reply: "Yes. Following the rule from square 1, the knight visits all 25 squares without getting stuck.\n\nThe route is 1, 8, 5, 14, 25, 18, 21, 12, 3, 6, 17, 24, 15, 4, 7, 16, 23, 20, 9, 2, 11, 22, 13, 10, 19. It ends on square 19, in the fourth row and fourth column.\n\nI listed the knight moves from each square, then built the tour one move at a time, each time choosing the unvisited square with the fewest exits. Veri checked that the 25 visits are all different squares. Its \"exhaustive\" label only means every candidate square was compared at each move. This is a greedy rule, so it shows that this one route works. It does not search all tours, and it says nothing about other starting squares or other tie-breaks."},
  {id: "maze", topic: "Moves", title: "Find the exit",
   question: "Find the shortest walk through a maze of 16 rooms, from room 1 to room 16, using only the corridors that exist.",
   ask: "A maze has 16 rooms numbered 1 to 16 in reading order on a 4 by 4 grid. Corridors, which can be walked either way, join these pairs of rooms: 1-2, 2-3, 2-6, 6-10, 10-9, 9-13, 10-11, 11-7, 7-8, 8-12 and 12-16. What is the shortest route from room 1 to room 16, and how many corridors does it use?",
   reply: "The shortest route uses 8 corridors: 1, 2, 6, 10, 11, 7, 8, 12, 16.\n\n1. Go from room 1 to room 2.\n2. Go down to room 6.\n3. Go down to room 10.\n4. Go right to room 11.\n5. Go up to room 7.\n6. Go right to room 8.\n7. Go down to room 12.\n8. Go down to room 16.\n\nI listed each corridor in both directions and let Veri run a breadth-first search from both ends, which finds the route with the fewest corridors. The side corridors to room 3 and to rooms 9 and 13 lead nowhere. No route with fewer corridors exists in this maze."},
  {id: "alphametic", topic: "Logic", title: "SEND + MORE",
   question: "Which distinct digits make SEND + MORE = MONEY with no leading zeroes?",
   ask: "In the sum SEND + MORE = MONEY, each letter stands for a different digit from 0 to 9, and neither S nor M may be 0. Which digit does each letter stand for, and is there more than one answer?",
   reply: "There is exactly one answer: 9567 + 1085 = 10652.\n\nThat gives S = 9, E = 5, N = 6, D = 7, M = 1, O = 0, R = 8 and Y = 2.\n\nI wrote the three words as place-value sums, required all eight letters to be different digits with S and M not zero, and let Veri check every assignment of digits 0 to 9 to the letters. The search was exhaustive over all 100,000,000 cases, so no other solution exists under these rules."},
  {id: "hanoi-direct", topic: "Moves", title: "Hanoi by formula",
   question: "Generate a ten-disk Hanoi solution by counting how often each disk moves.",
   ask: "I have a Tower of Hanoi with ten disks, numbered 1 (smallest) to 10 (largest), stacked on peg 1 of three pegs. I want them all on peg 3. Only one disk moves at a time, and a disk may never sit on a smaller one. Can you give me the shortest solution as the peg of every disk after each move, without searching through all the possibilities?",
   reply: "The shortest solution takes 1,023 moves, and I have listed the peg of all ten disks after each one, from the start to the finish.\n\nThe smallest disk moves on every odd turn, always round the pegs 1, 2, 3. Disk 2 first moves at turn 2 and then every 4 turns, disk 3 at turn 4 and then every 8, and so on. The largest disk moves once, at turn 512, from peg 1 to peg 3. Disks an even distance from the largest go round 1, 3, 2; the others go round 1, 2, 3.\n\nVeri computed every state directly from that counting rule, with no search. It did not check optimality itself: that rests on the known result that ten disks need at least 2^10 - 1 = 1,023 moves, which this plan meets."},
  {id: "seating", topic: "Logic", title: "Four seats",
   question: "Dan sits first, Ben immediately follows Ada and Cy sits after Ben. What is the order?",
   ask: "Ada, Ben, Cy and Dan sit in a row of four seats, numbered 1 to 4 from the left, one person per seat. Dan sits in seat 1. Ben sits immediately to the right of Ada. Cy sits somewhere to the right of Ben. In what order are they seated?",
   reply: "From left to right the order is Dan, Ada, Ben, Cy.\n\nDan is in seat 1, Ada in seat 2, Ben in seat 3 and Cy in seat 4.\n\nI gave each person a seat number from 1 to 4, required the seats to be different, and stated the three clues as rules. Veri checked all 256 combinations of seat numbers, and this was the only one that fits every clue. The check was exhaustive, so no other seating satisfies the rules."},
  {id: "waypoint", topic: "Travel", title: "Mandatory stop",
   question: "What is the shortest drive from A to D if you have to stop at B on the way?",
   ask: "I need to drive from town A to town D and must stop at town B on the way. The roads are one-way: A to B is 6 km, B to C is 8 km, A to C is 9 km, C to D is 5 km and B to D is 20 km. What is the shortest total distance?",
   reply: "The shortest drive is 19 km.\n\n1. Drive from A to B (6 km).\n2. Drive from B to C (8 km).\n3. Drive from C to D (5 km).\n\nThe direct road from B to D is 20 km, so going on through C is shorter. I split the trip at the required stop and had Veri find the shortest route for each leg, A to B and then B to D, using a shortest-path search over the one-way roads. Because each leg is the shortest possible and every trip must pass through B, no route through B is shorter than 19 km. The distances are exact whole kilometres."},
  {id: "timetable", topic: "Travel", title: "Catch a train",
   question: "You reach the station at 09:00 and need five minutes to board. Which train arrives earliest?",
   ask: "I get to the station at 09:00 and need five minutes to board a train. Which train can I catch that gets me there earliest?\nDeparts 08:45, arrives 10:30\nDeparts 09:10, arrives 10:15\nDeparts 09:25, arrives 10:10",
   reply: "Take the 09:25 train. It arrives at 10:10, the earliest arrival you can make.\n\nYou are ready to board at 09:05, so the 08:45 has already gone. The 09:10 and the 09:25 are both still possible. The 09:25 leaves later but arrives five minutes before the 09:10, which gets in at 10:15.\n\nI listed the three trains, set your ready time to 09:00 plus five minutes, and had Veri check every train that leaves at or after then and pick the lowest arrival time. It checked all three cases, so no catchable train arrives earlier on this timetable."},
  {id: "tour", topic: "Planning", title: "Round trip",
   question: "Start at town 1, visit each other town once and return. Which round trips cover the fewest kilometres?",
   ask: "I need to drive a round trip from town 1 that visits towns 2, 3 and 4 once each and then returns to town 1. The road distances are: 1 to 2 is 10 km, 1 to 3 is 15 km, 1 to 4 is 20 km, 2 to 3 is 35 km, 2 to 4 is 25 km and 3 to 4 is 30 km, the same in both directions. Which order of towns gives the shortest round trip?",
   reply: "Two round trips tie for shortest: 1, 2, 4, 3, 1 and 1, 3, 4, 2, 1.\n\nThey are the same loop driven in opposite directions. Go from town 1 to town 2, then to town 4, then to town 3, and back to town 1, or do it the other way round.\n\nI put the distances in a table and had Veri try every order of towns 2, 3 and 4, adding up the four legs of each trip. All 6 possible round trips were checked, so no shorter route exists for these distances."},
  {id: "deadlines", topic: "Planning", title: "Twelve tasks",
   question: "How many schedules meet all deadlines and dependencies with only one worker?",
   ask: "One worker has twelve jobs to do, one per time slot, in slots 1 to 12. Two chains fix the order: plan, then design, compile, test, pack and ship; and draft, then review, audit, approve, archive and report. Design and review must be done by slot 4, and test and approve by slot 8. How many different schedules meet every deadline and ordering rule?",
   reply: "There are 216 schedules that meet every deadline and ordering rule.\n\nThe deadlines split the day into three blocks of four slots. Slots 1 to 4 must hold plan, design, draft and review. Slots 5 to 8 must hold compile, test, audit and approve. Slots 9 to 12 hold pack, ship, archive and report. In each block the two chains of two jobs can be interleaved in 6 ways, and 6 x 6 x 6 = 216.\n\nI gave each job a slot, required all slots to differ, and stated each ordering rule and deadline as a comparison. Veri counted every assignment that satisfies them, so 216 is an exact count, not an estimate."},
  {id: "magic", topic: "Grids", title: "Magic square",
   question: "Place the digits 1 through 9 so every row, column and diagonal sums to 15.",
   ask: "Place the digits 1 to 9 in a 3 by 3 grid, using each digit once, so that every row, every column and both diagonals add up to 15. How many ways are there to do it, and what does one look like?",
   reply: "There are 8 ways to fill the grid. One of them is:\n\n2 7 6\n9 5 1\n4 3 8\n\nIn all 8 solutions the centre is 5. The other seven are this square turned or mirrored, so there is really one magic square in 8 orientations.\n\nI named the nine cells a to i, row by row, and asked Veri for every assignment of distinct digits 1 to 9 where the three rows, three columns and two diagonals each sum to 15. The search was exhaustive, so no other arrangement meets these rules."},
  {id: "latin", topic: "Grids", title: "Latin square",
   question: "Fill the blanks. Each row and column must contain each number from 1 to 3 once.",
   ask: "Fill in the blanks in this 3 by 3 grid so that every row and every column contains each of the numbers 1, 2 and 3 exactly once. What is the completed grid, and is it the only one?\n1 . 3\n. 3 1\n3 1 .",
   reply: "There is exactly one way to fill the grid.\n\n1 2 3\n2 3 1\n3 1 2\n\nThe three blanks all take the value 2: the middle of the top row, the start of the middle row and the end of the bottom row.\n\nI let each blank be 1, 2 or 3, kept the given numbers fixed, and asked Veri for up to two fillings in which no row or column repeats a number. It found only one, and the search covers every possibility, so this is the only solution under these rules."},
  {id: "liars", topic: "Logic", title: "Truth and lies",
   question: "Ana says Ben lies. Ben says both lie. Who is telling the truth?",
   ask: "Ana and Ben each either always tell the truth or always lie. Ana says, \"Ben is a liar.\" Ben says, \"We are both liars.\" Who is telling the truth and who is lying?",
   reply: "Ana is telling the truth and Ben is lying.\n\nBen cannot be truthful, because a truth-teller cannot say he is a liar. So Ben lies, which makes Ana's claim that Ben is a liar true. Ben's statement that they are both liars is then false, as it should be for a liar.\n\nI treated each person as either truthful or lying and required each statement to be true exactly when its speaker is truthful. Veri checked all 4 combinations and only this one fits, so the answer is unique."},
  {id: "assignment", topic: "Planning", title: "Allocate three jobs",
   question: "Assign one job per worker. Which allocation minimises the sum of the costs?",
   ask: "Three workers each take exactly one of three jobs, and every job must be done. Worker 1 charges 9, 2 and 7 for jobs 1, 2 and 3. Worker 2 charges 6, 4 and 3. Worker 3 charges 5, 8 and 1. Which allocation gives the lowest total cost?",
   reply: "Give job 2 to worker 1, job 1 to worker 2 and job 3 to worker 3.\n\nThat costs 2 + 6 + 1, so 9 in total.\n\nI treated an allocation as a permutation of the three jobs, so each worker gets one job and each job gets one worker. Veri then added up the charges for all 6 possible allocations. The search was exhaustive and this was the only allocation with the lowest total, so no cheaper allocation exists and there is no tie."},
  {id: "knapsack", topic: "Planning", title: "Pack a bag",
   question: "Which items have the highest combined value within a 7 kg weight limit?",
   ask: "I can carry at most 7 kg in my bag. There are four items: item 1 weighs 2 kg and is worth £3, item 2 weighs 3 kg and is worth £4, item 3 weighs 4 kg and is worth £5, and item 4 weighs 5 kg and is worth £8. Which items should I pack to get the highest total value without going over the weight limit?",
   reply: "Pack item 1 and item 4.\n\nTogether they weigh 2 kg plus 5 kg, exactly the 7 kg limit, and are worth £3 plus £8, so £11 in total. It is the only combination that reaches the highest value.\n\nI listed the weight and value of each item and let Veri try every one of the 16 possible selections, keeping those within 7 kg and picking the most valuable. The search was exhaustive, so no other selection within the limit is worth as much or more."},
  {id: "globe", topic: "Travel", title: "London to Paris",
   question: "Estimate the great-circle distance in kilometres between two coordinates on a spherical Earth.",
   ask: "How far is it from London to Paris along the Earth's surface? Treat the Earth as a sphere with a radius of 6371 km. London is at latitude 51.5 degrees north, Paris is at latitude 48.86 degrees north, and the two cities are 2.48 degrees of longitude apart. Give the shortest great-circle distance in kilometres.",
   reply: "London to Paris is about 342.53 km along the Earth's surface.\n\nI used the haversine formula to relate the two latitudes and the longitude gap to the arc between the cities, then had Veri solve for the arc length on a sphere of radius 6371 km. Veri gives an estimate correct to six digits, 342.530457 km. It does not rule out a second solution in the range by itself, but the left side of the equation only grows from 0 km to half the circumference, so there is just one.\n\nThe real Earth is slightly flattened, so the true distance differs a little from this spherical figure."},
  {id: "fuel", topic: "Travel", title: "Fuel budget",
   question: "At 6.5 litres per 100 km and 1.80 per litre, how much fuel and money does a 420 km drive take?",
   ask: "My car uses 6.5 litres of fuel per 100 km and fuel costs 1.80 per litre. How much fuel will a 420 km drive take, and how much will it cost?",
   reply: "The drive takes 27.3 litres of fuel and costs 49.14.\n\n420 km is 4.2 lots of 100 km, so the fuel is 4.2 times 6.5 litres, which is 27.3 litres. At 1.80 per litre that comes to 49.14.\n\nVeri kept the distance in kilometres and worked in exact fractions, so there is no rounding in either figure. The result is only as good as the inputs, though: real consumption varies with speed, load and traffic, so treat 6.5 litres per 100 km as an average rather than a guarantee."},
  {id: "transfer", topic: "Travel", title: "Make a connection",
   question: "Which is the first available service after a ten-minute transfer at 09:00?",
   ask: "My train gets in at 09:00 and I need ten minutes to change platforms. The connecting services leave at 09:05, 09:15 and 09:32. Which is the first one I can catch?",
   reply: "You can catch the 09:15 service.\n\nYou are ready to board at 09:10, once your ten-minute change is done. The 09:05 leaves before then, so the 09:15 is the earliest one still waiting.\n\nI added ten minutes to your 09:00 arrival and had Veri pick the first departure at or after that time from the three you listed. It is a direct calculation on the times you gave, so the answer is exact. It assumes the services run on time and that ten minutes is enough to make the change."},
  {id: "dicepair", topic: "Chance", title: "Two dice",
   question: "Given that two fair dice total at least seven, what is the chance of exactly eight?",
   ask: "I roll two fair six-sided dice. I am told the total is at least 7. What is the probability that the total is exactly 8?",
   reply: "The probability is 5/21, about 24%.\n\nOf the 36 equally likely rolls, 21 give a total of at least 7. Of those, 5 give exactly 8: 2 and 6, 3 and 5, 4 and 4, 5 and 3, and 6 and 2. Knowing the total is at least 7 narrows the possibilities to those 21 rolls, so the chance is 5 out of 21.\n\nI listed every total of the two dice, kept the ones of at least 7 and counted how many equal 8. The fraction is exact, not an estimate, because every outcome was counted."},
  {id: "cards", topic: "Chance", title: "Three aces",
   question: "The first card is an ace. What is the probability the next two are aces too?",
   ask: "I shuffle a standard 52-card deck, which has 4 aces, and turn over the top card. It is an ace. What is the exact probability that the next two cards are both aces as well?",
   reply: "The probability is exactly 1/425, a little under a quarter of one per cent.\n\nOnce the first ace is out, 51 cards remain and 3 of them are aces. There are 3 ways to choose two of those aces, out of 1,275 ways to choose any two of the 51 cards. That gives 3/1275, which reduces to 1/425.\n\nI wrote this as a count of combinations and let Veri do the arithmetic with exact fractions, so the result is exact rather than a rounded estimate. It assumes the deck was shuffled fairly."},
  {id: "conditional", topic: "Chance", title: "At least one ace",
   question: "You draw two cards and learn at least one is an ace. What is the probability both are aces?",
   ask: "I draw two cards at random from a standard 52-card deck, which has 4 aces. Someone looks at them and tells me that at least one of my cards is an ace. What is the probability that both cards are aces?",
   reply: "The probability is exactly 1/33, about 3%.\n\nThere are 1,326 possible pairs of cards. 1,128 of them contain no ace, so 198 pairs contain at least one ace. Only 6 of those pairs are two aces, and 6 out of 198 is 1/33.\n\nI counted unordered pairs with binomial coefficients in Veri: pairs of aces, divided by all pairs minus the pairs drawn from the 48 non-aces. The arithmetic uses exact fractions, so 1/33 is exact, not a rounded estimate. It assumes every pair is equally likely and that you were told \"at least one ace\" whatever the cards were."},
  {id: "sequence", topic: "Logic", title: "Fibonacci numbers",
   question: "Starting with zero and one, what are the first thirteen terms if each new term sums the previous two?",
   ask: "A sequence starts with 0 and then 1. Every term after that is the sum of the two terms before it. What are the first thirteen terms?",
   reply: "The first thirteen terms are 0, 1, 1, 2, 3, 5, 8, 13, 21, 34, 55, 89 and 144.\n\nThis is the Fibonacci sequence. The thirteenth term, 144, is 55 plus 89.\n\nI wrote the rule exactly as you stated it: term 0 is 0, term 1 is 1, and each later term is the sum of the previous two. Veri then worked out terms 0 to 12. It does whole-number arithmetic exactly, so there is no rounding in these values. This is a direct calculation of these thirteen terms, not a proof of anything general about the sequence."},
];
export const puzzles = catalog.map(p => ({...p,source:programs[p.id],puzzle:true}));

export function puzzleGallery(filters, gallery) {
  function filter(topic) {
    for (const item of filters.children)
      item.setAttribute("aria-pressed", item.textContent === topic);
    gallery.replaceChildren();
    for (const p of puzzles) {
      if (topic !== "All" && p.topic !== topic) continue;
      const link = document.createElement("a");
      link.href = "#play/"+p.id;
      for (const [tag, text] of [["span",p.topic],["h3",p.title],["p",p.question]]) {
        const el = document.createElement(tag);
        el.textContent = text;
        link.append(el);
      }
      preview(link,p.id,p.source);
      gallery.append(link);
    }
  }
  for (const topic of new Set(["All", ...puzzles.map(p=>p.topic)])) {
    const b = document.createElement("button");
    b.textContent = topic;
    b.onclick = () => filter(topic);
    filters.append(b);
  }
  filter("All");
}
