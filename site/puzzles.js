import { preview } from "./replay.js?v=0.2.0-rc2";
import { programs } from "./programs.js?v=0.2.0-rc2";

// Keep the runnable files as the single source for both the CLI and the browser.
const catalog = [
  ["hanoi", "Moves", "Tower of Hanoi", "Move the tower from peg 1 to peg 3. Can you find the shortest legal sequence?"],
  ["sudoku", "Grids", "Sudoku", "Does this board have exactly one solution? Edit the clues and check again."],
  ["route", "Travel", "Shortest road trip", "Which route from A to D covers the fewest kilometres? Change the road lengths to compare."],
  ["river", "Moves", "Across the river", "Ferry a wolf, goat and cabbage across. Carry one at a time and never leave a predator with its food."],
  ["queens", "Grids", "Eight queens", "How many ways can eight queens share a chessboard without attacking each other?"],
  ["logic", "Logic", "Who owns which pet?", "Ana has no cat. Ben has neither dog nor cat. Cy has no fish. Match each person to one pet."],
  ["scheduling", "Planning", "Release dependencies", "Which jobs can run together, and when can shipping start?"],
  ["fastest", "Travel", "Race the clock", "Which roads get you from A to D fastest? Compare minutes with the shortest trip."],
  ["sudoku-hard", "Grids", "Sudoku challenge", "Can the same constraints solve a sparse board and rule out a second solution?"],
  ["itinerary", "Travel", "Arrival and fuel", "Leave at 08:30, drive 150 km at 75 km/h and 90 km at 60 km/h with a half-hour break. When do you arrive and what does fuel cost?"],
  ["einstein", "Logic", "Five houses", "Use the fifteen clues to place each attribute in its house. Who keeps the fish?"],
  ["jugs", "Moves", "Water jugs", "With a 3-litre jug and a 5-litre jug, measure exactly 4 litres in the fewest moves."],
  ["knight", "Moves", "Knight’s tour", "Visit each square of a 5 × 5 board once. What happens if you favour moves with fewer exits?"],
  ["maze", "Moves", "Find the exit", "Trace a shortest path through the corridors from room 1 to room 16."],
  ["alphametic", "Logic", "SEND + MORE", "Which distinct digits make SEND + MORE = MONEY with no leading zeroes?"],
  ["hanoi-direct", "Moves", "Hanoi by formula", "Generate a ten-disk Hanoi solution by counting how often each disk moves."],
  ["seating", "Logic", "Four seats", "Dan sits first, Ben immediately follows Ada and Cy sits after Ben. What is the order?"],
  ["waypoint", "Travel", "Mandatory stop", "What is the minimum distance from A to D if you have to stop at B?"],
  ["timetable", "Travel", "Catch a train", "You reach the station at 09:00 and need five minutes to board. Which train arrives earliest?"],
  ["tour", "Planning", "Round trip", "Start at city 1, visit each other city once and return. Which tours minimise distance?"],
  ["deadlines", "Planning", "Twelve tasks", "How many schedules meet all deadlines and dependencies with only one worker?"],
  ["magic", "Grids", "Magic square", "Place the digits 1 through 9 so every row, column and diagonal sums to 15."],
  ["latin", "Grids", "Latin square", "Fill the blanks. Each row and column must contain each number from 1 to 3 once."],
  ["liars", "Logic", "Truth and lies", "Ana says Ben lies. Ben says both lie. Who is telling the truth?"],
  ["assignment", "Planning", "Allocate three jobs", "Assign one job per worker. Which allocation minimises the sum of the costs?"],
  ["knapsack", "Planning", "Pack a bag", "Which items have the highest combined value within a weight limit of seven?"],
  ["globe", "Travel", "London to Paris", "Estimate the great-circle distance in kilometres between two coordinates on a spherical Earth."],
  ["fuel", "Travel", "Fuel budget", "At 6.5 litres per 100 km and 1.80 per litre, how much fuel and money does a 420 km drive take?"],
  ["transfer", "Travel", "Make a connection", "Which is the first available service after a ten-minute transfer at 09:00?"],
  ["dicepair", "Chance", "Two dice", "Given that two fair dice total at least seven, what is the chance of exactly eight?"],
  ["cards", "Chance", "Three aces", "The first card is an ace. What is the probability the next two are aces too?"],
  ["conditional", "Chance", "At least one ace", "You draw two cards and learn at least one is an ace. What is the probability both are aces?"],
  ["sequence", "Logic", "Fibonacci numbers", "Starting with zero and one, what are the first thirteen terms if each new term sums the previous two?"],
];
export const puzzles = catalog.map(([id,topic,title,question]) =>
  ({id,topic,title,question,source:programs[id],puzzle:true}));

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
