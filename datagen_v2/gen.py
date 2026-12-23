"""Write computational conversations for training a small model to answer with Veri, with a local model for wording.

Who does what:
  - The problem families (families/*.py) draw the numbers, write the Veri program and work the answer out in Python.
  - Veri runs every program (`veri run -`). A problem is kept only when Veri prints the answer the family worked out.
  - A local model behind llama.cpp's server rewords a share of the user's opening questions, in the kinds where that
    is safe (REWORD_KINDS), and nothing else. A rewording is kept only when it holds the same numbers, names and
    words, asks for the same thing, and the same model, asked again, judges it the same question; otherwise the
    family's own wording is used. Follow-up questions and the assistant's side are never the model's.

A conversation is one to four exchanges: a question, then follow-ups that change it or build on it ("and if he were
20?"), or a new question. Now and then the user leaves a number out and the assistant asks for it first. Now and then
the user comes back to an answer (the step `check`, see CHECK_HOW): doubts it, calls it wrong, gives another one,
corrects a number they gave, asks how it was reached, says they were misunderstood, or says stop. The assistant checks
by using a second method when available, explains with what was printed, asks
what was off, or writes the program again for the corrected number or for the question that was meant. It never takes
a number it did not compute, and every program in such a turn is as right as any other (`unsound`). A record is
ShareGPT, as the first datagen wrote it:
    {"id", "voice": false, "strand": "compute", "spec": {...},
     "conversations": [{"from": "system", "value"}, {"from": "human", "value"}, {"from": "gpt", "value"}, ...]}
and an assistant turn that computes is  [lead ]<|veri|>program<|/veri|><|result|>what Veri prints<|/result|>reply.
A turn that searches the user's documents first (`answer lookup("X200 warranty")`) and then calculates with what it read
has two such blocks, one after the other.

Where the user says how the reply must look ("just the number", "reply "over" if it is above 50, otherwise "under"",
"from now on in capitals"), the turn has no lead, the reply is held to rules (`core.RULES`), and `spec.rules` gives
them for each exchange, so that `lint` or anyone else can check the finished set again.

    python datagen_v2/gen.py check                      # every family against Veri, no model needed
    python datagen_v2/gen.py sample --count 5           # print a few conversations (--no-llm for the plain wordings)
    python datagen_v2/gen.py run --name big --count 200000 --model path/to/LFM.gguf
    python datagen_v2/gen.py stats --name big
    python datagen_v2/gen.py lint --name big            # wording faults in a finished set, by family, with examples

`run` is resumable: stop it and run it again. With --model it starts llama-server itself when none answers at --url
(the program is found on PATH, in LLAMA_SERVER, or in LM Studio's backends). Output is data/generated/<name>/:
scripts.jsonl (the set), rejects.jsonl (problems that failed their check: a family to fix).
"""

from __future__ import annotations

import argparse
from fractions import Fraction
import atexit
import glob
import importlib
import json
import os
import random
import re
import subprocess
import sys
import threading
import time
import urllib.request
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE / "families"))
import core  # noqa: E402
from core import Problem, draw, numbers, run_veri, verify  # noqa: E402

BROKEN: list[str] = []

for _f in sorted(glob.glob(str(HERE / "families" / "*.py"))):
    try:
        importlib.import_module(Path(_f).stem)
    except Exception as _e:  # one broken file doesn't stop the others; `check` says so and fails
        BROKEN.append(f"{Path(_f).name}: {type(_e).__name__}: {_e}")
        print("not loaded:", BROKEN[-1], file=sys.stderr)

DATA = HERE / "data" / "generated"
SYSTEM = "You are Bantam, made by Theoistic. You are warm, direct and a little playful, and you keep your replies short."
VERI_OPEN, VERI_CLOSE, RESULT_OPEN, RESULT_CLOSE = "<|veri|>", "<|/veri|>", "<|result|>", "<|/result|>"

EXCHANGES = ([1, 2, 3, 4], [30, 35, 22, 13])
FOLLOW = 0.75       # a later exchange follows up on the question just answered, when it has a follow-up
CLARIFY = 0.12      # a problem that can be asked with a number missing is asked that way
LEADS = ["One moment.", "Let me work that out.", "Let me check.", "One second.", "Let me see.", "Working it out.",
         "Just a moment.", "Let me do the sum.", "Let me calculate that.", "Give me a second."]
SEARCH_LEADS = ["Let me check every case.", "Let me try the possibilities.", "Let me work through it.",
                "Let me go through the options.", "One moment, checking each case."]
LOOKUP_LEADS = ["Let me look that up.", "Let me check your documents.", "One moment, I'll look.", "Let me look.",
                "Checking your documents.", "Let me find that.", "One second, let me look that up.", "Let me check."]
LEAD = 0.25
BRIDGES = ["Another one.", "OK, next question.", "Different question.", "Now something else.", "One more.",
           "Next one.", "Something different now.", "And another thing.", "New question.", "OK, now this.",
           "While I have you.", "Unrelated question.", "Thanks. Next:", "Got it. Another:", "", "", "", "", ""]
# a few words before or after an opening question; they change nothing about it
OPENERS = ["Quick question.", "Hi!", "Hey.", "Hello.", "Can you help me with something?", "I need help with this.",
           "Question for you.", "Help me settle something.", "I'm trying to work something out.",
           "Can you check something for me?", "Homework question.", "I'm stuck on this one.", "Here's one for you.",
           "Can you work this out?", "I can't do this in my head.", "Maths question.", "OK so.", "Right.",
           "Good morning.", "Puzzle for you.", "Something I've been wondering."]
CLOSERS = ["Thanks!", "Thanks in advance.", "Any idea?", "Can you work it out?", "I keep getting different answers.",
           "No rush.", "Please.", "I want to be sure.", "Thank you."]
OPENER, CLOSER = 0.16, 0.07
THANKS = [("Thanks!", "You're welcome!"), ("great, thank you", "Anytime."), ("Perfect, thanks.", "Glad to help."),
          ("ok cool thanks", "You're welcome!"), ("That's all, thank you.", "Anytime."), ("thx", "Anytime."),
          ("Thank you, that helps.", "Glad to help."), ("Great, that's what I needed.", "Glad to help."),
          ("cheers", "You're welcome!"), ("Brilliant, thanks a lot.", "You're welcome!"),
          ("ok thanks bye", "Bye!"), ("That's everything. Bye!", "Bye!")]
THANK = 0.1
CHECK_DRAWS = 40    # `check`: on so many draws of a family every kind of check is made, and must be sound
# The step `check`: after an answer the user comes back to it. About one conversation in twenty has one.
#   sure       "Are you sure?"             the calculation explained, or a verified second method
#   wrong      "No, that's wrong."         the same, how the question was read, and a question back: what is off?
#   other      "I get 45."                 review the calculation when the proposed integer differs
#   corrected  "Sorry, I meant 6 bags."    the program with that number, and the new answer
#   explain    "How did you get that?"     the relationship in words and the sum, with no program: all of it was printed
#   misread    "You misunderstood me."     a question back with no program; the user then gives a number (corrected)
#   meant        or the question they wanted ("I meant: how much more can it hold?"), which is answered
#   stop       "No, stop."                 "Okay.", and the conversation ends
# After `wrong` the user often says what was off (corrected, meant); after a reply that stood, the user now and then
# takes it (`accept`: "Oh, you're right.") or says stop. Every program in these turns is run by Veri and held to what
# `unsound` asks: nothing in such a turn is worked out in the head, and no answer changes because the user said so.
CHECK = 0.025       # the chance after each answer; once in a conversation
CHECK_HOW = (["sure", "wrong", "other", "corrected", "explain", "misread", "stop"], [20, 20, 15, 20, 15, 5, 5])
CHECK_ELSE = {"corrected": "misread", "misread": "wrong", "explain": "sure", "other": "wrong", "wrong": "sure"}  # when one does not fit
MEANT = 0.3         # where a family knows what else the user may have wanted, how often the check is `misread`
SURE = ("<Are you sure?|Really?|Is that right?|You sure about that?|Can you double check?|Double check that, please.|"
        "Check that again.|Hmm, are you sure?|Sure about that?|Is that correct?|Can you check it again?|"
        "That seems off, are you sure?|Really? Are you sure?|Hm. Is that right?|Is that really right?|Positive?|"
        "Can you check that?|That sounds like a lot. Are you sure?|That seems low. Are you sure?|Hmm. Really?>")
WRONG = ("<That's wrong.|That is wrong.|No, that's not right.|That can't be right.|Wrong.|Nope, that's wrong.|"
         "I don't think that's right.|That doesn't look right.|No.|That's not correct.|Hmm, no, that's wrong.|"
         "That is not right.|No, wrong.|That's not it.|No, that is wrong.|I think you made a mistake.|"
         "That's a mistake.|No way.|That doesn't sound right.|Incorrect.>")
EXPLAIN = ("<How did you get that?|How did you work that out?|How do you get that?|Why?|Why is that?|Can you explain?|"
           "Explain that, please.|Show me how you got that.|What did you calculate?|How come?|Where does that come from?|"
           "I don't follow. How did you get there?|Can you show the sum?|What was the calculation?|How so?|"
           "Walk me through it.|How did you get there?|What sum did you do?|Explain how you got that.|"
           "Can you show your working?|I don't understand. Can you explain?|What do you mean?|How does that work?>")
MISREAD = ("<You misunderstood me.|That's not what I meant.|You got me wrong.|No, you misunderstood.|"
           "That's not what I asked.|I meant something else.|Not what I meant.|No, that's not what I was asking.|"
           "You misunderstood the question.|I think you misunderstood.|That isn't what I meant.|"
           "No, I meant something else.|That's not my question.>")
ASK_BACK = ("<Sorry about that.|Sorry.|Okay.|Sorry, let me fix that.|All right.|I see.> "
            "<What did I get wrong: one of the numbers, or what you wanted to know?|Which part did I get wrong?|"
            "Tell me what you meant and I'll redo it.|What should I change?|"
            "Did I use a wrong number, or answer the wrong question?|What did you mean?|What did you want to know?>")
WHAT_IS_OFF = ("<Which number should I change?|Tell me which number is off and I'll redo it.|"
               "If one of the numbers is different, tell me which.|Is one of the numbers different?|"
               "Did I get one of your numbers wrong?|Did you mean something else?|Did I misread the question?|"
               "Tell me what I got wrong and I'll redo it.|Did I misunderstand something?>")
STOP = ("<Stop.|Never mind.|Forget it.|No, stop.|Leave it.|Cancel that.|OK stop.|Nvm.|Stop, never mind.|"
        "Actually, forget it.|No stop.|Never mind then.|Stop it.|That's enough.|Enough.|OK, enough.|Please stop.|"
        "Stop, please.|Drop it.|No more.|Just stop.>")
STOPPED = "<Okay.|No problem.|Sure, leaving it there.|Okay, stopped.|All right.|Sure.|Okay, I'll leave it.|No worries.>"
ACCEPT = ("<Oh, you're right.|Ah, my mistake.|OK, I see it now.|Right, I misread it.|Oh yes, I had it wrong.|"
          "Ah OK, you're right.|My bad, you're right.|OK, that makes sense.|Got it, thanks.|Ah, I see.|"
          "Oh I see, my mistake.|Okay, fair enough.|Right, of course.|Ah, that makes sense now.>")
ACCEPTED = "<No problem.|No worries.|Happy to check.|Glad we checked.|Good that we checked.|Okay.|All good.>"

# ------------------------------------------------------------------------------------------------- the local model

# The kinds whose opening questions the local model may reword: plain questions about quantities, where the numbers
# pin the meaning down and the checks in `faithful` have a grip. In a riddle, a logic puzzle or a claim the exact
# words are the problem, and a small model changes them too often to be trusted there (a trial of 1,200 showed it).
REWORD_KINDS = {"arithmetic", "ages", "everyday", "money", "travel", "units", "dates_times", "counting", "numbers",
                "algebra", "geometry", "statistics", "rates", "decisions"}
REWORD_WORDS = 60  # and only questions up to this many words

STYLES = [
    "plain and direct", "plain and direct", "casual, like a text message to a friend", "very short",
    "polite", "like a school homework problem", "with a few words first about why they are asking",
    "clipped, with no extra words", "casual", "a different sentence order", "a different sentence order",
]
REWORD_SYSTEM = ("You reword a question. Someone typed it to an assistant; write how another person would type the "
                 "same question. The meaning stays exactly the same: every number stays, written in digits; every "
                 "name stays, and does the same thing; every condition stays; 'I' stays 'I'. Add no fact and no "
                 "number. Never answer the question and never work anything out. No greeting to the people in the "
                 "question, no thanks, no comment. Reply with the reworded question only, on one line.")
REWORD_SHOTS = [
    ("casual, like a text message to a friend", "Mia is 9 and Leo is 14. How old was Leo when Mia was born?",
     "so Mia's 9 and Leo's 14, how old was Leo back when Mia was born?"),
    ("like a school homework problem", "What is 15% of 240?", "Find 15% of 240."),
    ("with a few words first about why they are asking",
     "A train travels 240 km at 80 km/h. How long does the trip take?",
     "I'm planning a trip: the train covers 240 km at 80 km/h. How long will that take?"),
    ("very short", "I have 12 apples and eat 2 every day for 4 days. How many do I have on the 5th day?",
     "12 apples, I eat 2 a day for 4 days. How many do I have on the 5th day?"),
    ("polite", "Convert 5 miles to kilometres.", "Could you tell me how many kilometres 5 miles is?"),
    ("a different sentence order", "Nora has 30 stickers, gives 8 to Sam and then gets 5 more. How many does Nora have now?",
     "How many stickers does Nora have now if she had 30, gave 8 to Sam and then got 5 more?"),
    ("plain and direct", "Omar wants $120, has $30 already and puts away $15 every week. How many weeks does it take?",
     "Omar has $30 and saves $15 each week. How many weeks until he has the $120 he wants?"),
    ("clipped, with no extra words", "What is the remainder when 77 is divided by 6?", "77 divided by 6, what's the remainder?"),
    ("casual", "What is 3/4 + 1/6?", "what's 3/4 + 1/6?"),
    ("plain and direct", "6 friends share 50 cookies equally. How many does each get, and how many are left over?",
     "If 50 cookies are shared equally among 6 friends, how many does each one get and how many are left over?"),
]
JUDGE_SYSTEM = ("You compare two wordings of a question, A and B. Answer yes when both ask for the same thing from the "
                "same facts: the same numbers, the same names in the same roles, the same conditions. Answer no when B "
                "asks for something else, leaves a fact out, adds one, swaps two things, or already gives the answer. "
                "Answer with one word: yes or no.")
JUDGE_SHOTS = [
    ("Mia is 9 and Leo is 14. How old was Leo when Mia was born?", "Mia's 9, Leo's 14. What age was Leo when Mia was born?", "yes"),
    ("Mia is 9 and Leo is 14. How old was Leo when Mia was born?", "Mia is 9 and Leo is 14. How old was Mia when Leo was born?", "no"),
    ("Convert 5 miles to kilometres.", "How many miles is 5 kilometres?", "no"),
    ("What is 15% of 240?", "Find 15% of 240.", "yes"),
    ("A train travels 240 km at 80 km/h. How long does the trip take?", "A train goes 80 km/h. How far does it get in 240 km?", "no"),
    ("I have 12 apples and eat 2 every day for 4 days. How many are left?",
     "I had 12 apples and ate 2 a day for 4 days, so 8 are gone. How many are left?", "no"),
    ("Sam saves $15 a week and has $40. How many weeks until Sam has $160?",
     "Sam's got $40 and puts away $15 every week. How many weeks to reach $160?", "yes"),
]


class LLM:
    """llama.cpp's server, through its OpenAI-style chat endpoint."""

    def __init__(self, url: str):
        self.url = url.rstrip("/")
        self.slots = 0          # the server's slots, once known
        self.local = threading.local()
        self.threads = 0
        self.lock = threading.Lock()

    def alive(self) -> bool:
        try:
            with urllib.request.urlopen(self.url + "/health", timeout=3) as r:
                ok = json.load(r).get("status") == "ok"
            if ok and not self.slots:
                with urllib.request.urlopen(self.url + "/props", timeout=3) as r:
                    self.slots = int(json.load(r).get("total_slots") or 1)
            return ok
        except Exception:
            return False

    def slot(self, job: int) -> int:
        """The slot this thread uses for a job (0 rewording, 1 judging): the same one every time, so the server
        keeps the job's long prompt in that slot's cache and reads only the new question."""
        if not hasattr(self.local, "n"):
            with self.lock:
                self.local.n, self.threads = self.threads, self.threads + 1
        return (2 * self.local.n + job) % max(self.slots, 1)

    def chat(self, messages: list[dict], temperature: float, max_tokens: int, seed: int, job: int = 0) -> str:
        body = {"messages": messages, "temperature": temperature, "max_tokens": max_tokens, "seed": seed,
                "top_p": 0.95, "chat_template_kwargs": {"enable_thinking": False}, "cache_prompt": True,
                "id_slot": self.slot(job)}
        req = urllib.request.Request(self.url + "/v1/chat/completions", json.dumps(body).encode(),
                                     {"Content-Type": "application/json"})
        for attempt in range(3):
            try:
                with urllib.request.urlopen(req, timeout=120) as r:
                    text = json.load(r)["choices"][0]["message"].get("content") or ""
                    return re.sub(r"<think>.*?</think>", "", text, flags=re.S).strip()
            except Exception:
                if attempt == 2:
                    raise
                time.sleep(1 + attempt)
        return ""


def find_server() -> str | None:
    """llama-server: LLAMA_SERVER, PATH, or the newest CUDA (else any) llama.cpp that LM Studio installed."""
    if os.environ.get("LLAMA_SERVER"):
        return os.environ["LLAMA_SERVER"]
    for d in os.environ.get("PATH", "").split(os.pathsep):
        for n in ("llama-server.exe", "llama-server"):
            if (Path(d) / n).is_file():
                return str(Path(d) / n)
    found = glob.glob(str(Path.home() / ".lmstudio" / "extensions" / "backends" / "llama.cpp-*" / "llama-server*"))
    found = [f for f in found if Path(f).name in ("llama-server.exe", "llama-server")]
    version = lambda f: [int(x) for x in re.findall(r"\d+", Path(f).parent.name.rsplit("-", 1)[-1])]
    found.sort(key=lambda f: ("cuda12" in f, "cuda" in f, version(f)))
    return found[-1] if found else None


def ensure_server(args) -> LLM | None:
    """The model to reword with: the server at --url, or one started here from --model; None with --no-llm."""
    if args.no_llm:
        return None
    llm = LLM(args.url)
    if llm.alive():
        return llm
    if not args.model:
        sys.exit(f"No llama.cpp server answers at {args.url}. Start one, or pass --model file.gguf to have it started "
                 "here, or pass --no-llm to keep the families' own wordings.")
    exe = find_server()
    if not exe:
        sys.exit("llama-server was not found on PATH, in LLAMA_SERVER or in LM Studio's backends.")
    env = dict(os.environ)
    vendor = glob.glob(str(Path(exe).parent.parent / "vendor" / "*"))  # LM Studio keeps the CUDA libraries beside it
    env["PATH"] = os.pathsep.join(vendor + [env.get("PATH", "")])
    port = args.url.rsplit(":", 1)[-1].strip("/")
    cmd = [exe, "-m", args.model, "--host", "127.0.0.1", "--port", port, "-ngl", "99", "-np", str(2 * args.workers),
           "-c", str(2048 * 2 * args.workers)]  # two slots a worker: one keeps the rewording prompt, one the judge's
    print("starting", " ".join(cmd), flush=True)
    proc = subprocess.Popen(cmd, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    atexit.register(proc.terminate)
    for _ in range(120):
        if llm.alive():
            return llm
        if proc.poll() is not None:
            sys.exit("llama-server stopped while loading the model; run the command above to see why.")
        time.sleep(1)
    sys.exit("llama-server did not come up within two minutes.")


# ------------------------------------------------------------------------------------------------- rewording

_WORD = re.compile(r"[A-Za-z][A-Za-z'-]*")
_PROPER = set(core.NAMES) | set(core.CITIES)
_REPLYISH = re.compile(r"^\W*(sure|here|okay,? here|reworded|rewritten|question|answer|a:|b:|style|thanks?|certainly|of course|"
                       r"i would be happy|i'd be happy|i'm happy|happy to|homework|in a hurry|fast answer|simple question|clipped|could you (please )?clarify|let me|let's|to find|to solve|"
                       r"(hey|hi|hello),? (%s)\b)" % "|".join(sorted(core.NAMES)), re.I)
_YOU = re.compile(r"\byour\b|\byou(?:'ve|'re| have| are| were| had| start| eat| use| need| save| got| give| want)\b", re.I)
_I_HAVE = re.compile(r"\b(?:I|i) (?:have|had|start|eat|ate|use|save|give|gave|got|get|want|need \d)|\bI've got\b|"
                     r"\bmy (?!question|homework|problem|maths?|teacher|guess|head)", re.I)
_FIRST = re.compile(r"\b(?:I|i|I'm|i'm|[Mm]y|me|[Ww]e|[Oo]ur)\b")


_THINKING = re.compile(r"\\b(let me think|let me see|that doesn't fit|actually|i can tell you|must be|the answer is|"
                       r"which means|so that's|then i can|i'll (work|figure|calculate))\\b", re.I)
_ASKS = [("how many", r"how many|number of|count\\b"), ("how much", r"how much|what.{0,40}\\b(cost|price|total|pay|worth)"),
         ("how long", r"how long|how much time|how many (minutes|hours|days|weeks|months|years)"),
         ("how old", r"how old|\\bages?\\b"), ("how far", r"how far|distance|how (tall|high|wide|deep|big|heavy|fast)"),
         ("when", r"\\bwhen\\b|what time|what date|wh(at|ich) (week)?day|what day"),
         ("which", r"\\bwhich\\b|\\bwho\\b|cheaper|better|faster|bigger|more\\b"),
         ("whether", r"^(is|are|does|do|did|can|will|would|was|were|has|have)\\b|\\b(enough|possible|true|right|correct)\\b")]
_STOP = set("that this with from have what when which will would could should there their then than them they been were "
            "does into your about each every many much more most some such only also just how long please tell know "
            "want need like give find work make take there's what's it's".split())


def asked_for(text: str) -> tuple:
    """What a question asks for, roughly: which of a few kinds of question its words belong to. A rewording has to
    ask for the same; when this misreads a question, a good rewording is turned down, which costs nothing."""
    low = text.lower().strip()
    return tuple(name for name, pattern in _ASKS if re.search(pattern, low))


def _content(text: str) -> set[str]:
    """The words of a question that carry it, cut to five letters so that a plural or a tense still matches."""
    return {w[:5] for w in re.findall(r"[a-z]{4,}", text.lower()) if w not in _STOP}


def must_keep(orig: str, keep: list[str]) -> list[str]:
    """Words a rewording has to hold: the names and places of the question, and what the family asked to keep."""
    return [w for w in dict.fromkeys(_WORD.findall(orig)) if w in _PROPER] + list(keep)


def faithful(orig: str, new: str, keep: list[str]) -> str:
    """"" when a rewording can stand for the question by what can be checked in code; otherwise what is wrong."""
    if not new or "\n" in new or "<|" in new or _REPLYISH.search(new):
        return "not one line of question"
    if sorted(numbers(new)) != sorted(numbers(orig)):
        return "the numbers differ"
    if any(q not in new for q in re.findall(r'"[^"]*"', orig)):
        return "changed a quoted text"
    lo, hi = len(orig.split()) * 0.4, len(orig.split()) * 2.2 + 8
    if not lo <= len(new.split()) <= hi:
        return "much shorter or longer"
    low = new.lower()
    if missing := [w for w in must_keep(orig, keep) if not re.search(r"\b" + re.escape(w.lower()), low)]:
        return f"lost {missing[0]!r}"
    if orig.rstrip().endswith("?") and "?" not in new:
        return "no longer a question"
    if ("=" in new and "=" not in orig) or "|" in new or "</" in new or "..." in new:
        return "works it out, or holds a mark"
    if not _YOU.search(orig) and _YOU.search(new):
        return "turned to 'you'"
    if _FIRST.search(orig) and not _FIRST.search(new):
        return "lost 'I'"
    if not _FIRST.search(orig) and _I_HAVE.search(new):
        return "turned to 'I'"
    if _THINKING.search(new):
        return "thinks aloud or answers"
    if asked_for(orig) and asked_for(orig) != asked_for(new):
        return "asks for something else"
    words = _content(orig)
    if words and len(words & _content(new)) < 0.5 * len(words):
        return "lost too many of the question's words"
    kept = _content(new)
    for sentence in re.split(r"(?<=[.?!])\s+", orig):  # a short sentence is often a condition ("Turning it is fine.")
        if (w := _content(sentence)) and not w & kept:
            return "lost a sentence"
    return ""


def judged_same(llm: LLM, a: str, b: str) -> bool:
    jm = [{"role": "system", "content": JUDGE_SYSTEM}]
    for x, y, v in JUDGE_SHOTS:
        jm += [{"role": "user", "content": f"A: {x}\nB: {y}"}, {"role": "assistant", "content": v}]
    jm.append({"role": "user", "content": f"A: {a}\nB: {b}"})
    return llm.chat(jm, 0.0, 3, 0, job=1).lower().startswith("yes")


def reword(llm: LLM, rng: random.Random, orig: str, keep: list[str], tries: int) -> tuple[str, str]:
    """(the question as the local model reworded it, "") when a rewording passed every check: the ones in code, and
    the model's own judgement, asked both ways round, that it is the same question. (orig, why) when none did."""
    why = ""
    for _ in range(tries):
        msgs = [{"role": "system", "content": REWORD_SYSTEM}]
        for st, q, a in REWORD_SHOTS:
            msgs += [{"role": "user", "content": f"Style: {st}\nQuestion: {q}"}, {"role": "assistant", "content": a}]
        msgs.append({"role": "user", "content": f"Style: {rng.choice(STYLES)}\nQuestion: {orig}"})
        new = llm.chat(msgs, 0.7, 24 + 3 * len(orig.split()), rng.randrange(2 ** 31))
        new = re.sub(r"^question\s*:\s*", "", new.strip().strip('"').strip(), flags=re.I)
        if why := faithful(orig, new, keep):
            continue
        if new.lower() == orig.lower():
            return orig, "unchanged"
        if judged_same(llm, orig, new) and judged_same(llm, new, orig):
            return new, ""
        why = "judged a different question"
    return orig, why


def typed(rng: random.Random, text: str, style: str, keep: list[str]) -> str:
    """The user's way of typing: clean, lower case with little punctuation, or with a slip or two. Text in quotes
    is what the question is about ("strawberry"), and stays as it is."""
    if style == "clean":
        return text
    parts = re.split(r'("[^"]*")', text)
    if style == "lower":
        parts = [p if p.startswith('"') else p.lower() for p in parts]
        return re.sub(r"\.$", "", "".join(parts))
    held = {w.lower() for w in keep} | {w.lower() for w in _PROPER}
    spots = [(k, m) for k, p in enumerate(parts) if not p.startswith('"')
             for m in re.finditer(r"(?<![A-Za-z])[a-z]{6,}", p) if m.group(0) not in held]  # never inside a name
    for k, m in sorted(rng.sample(spots, min(len(spots), rng.choice([1, 1, 2]))), key=lambda s: -s[1].start()):
        w, i = m.group(0), rng.randrange(1, len(m.group(0)) - 2)
        parts[k] = parts[k][:m.start()] + w[:i] + w[i + 1] + w[i] + w[i + 2:] + parts[k][m.end():]
    return "".join(parts)


# ------------------------------------------------------------------------------------------------- levels

PROFILE_DRAWS = 30   # draws of a family that say how often it is of each level (`core.problem_level`)
RARE = 0.04          # a family is not asked for a level it reaches less often than this
EXACT = 0.6          # while a conversation is below its level, the share of new questions drawn at that level
FREE_SHARE = 0.2     # at most this share of a level's set is freely worded items (free.py) ...
FREE_DRAWS = 24      # ... and no item is drawn more often than this
_profile: dict = {}
_tables: dict = {}
_lock = threading.Lock()


def level_profile() -> dict:
    """(kind, family) -> the share of its problems at each level, 1 to 5 (index 0 is unused)."""
    with _lock:
        if not _profile:
            for kind, fams in core.FAMILIES.items():
                for name, _, fn in fams:
                    rng, c = random.Random(f"profile:{kind}/{name}"), [0] * 6
                    for _ in range(PROFILE_DRAWS):
                        c[core.problem_level(fn(rng))] += 1
                    _profile[(kind, name)] = [x / PROFILE_DRAWS for x in c]
    return _profile


def draw_level(rng: random.Random, level: int, exact: bool, kind=None, name=None, file=None) -> Problem:
    """As `core.draw`, for a problem of this level (`exact`) or of this level at most: a family is drawn as often as
    its kind and weight say, times the share of its problems that fit."""
    key = (level, exact, kind, name, file)
    if key not in _tables:
        prof, fns, ws = level_profile(), [], []
        for k, fams in core.FAMILIES.items():
            if kind in (None, k):
                total = sum(w for _, w, _ in fams)
                for n, w, fn in fams:
                    fit = prof[(k, n)][level] if exact else sum(prof[(k, n)][1:level + 1])
                    if name in (None, n) and file in (None, fn.__module__) and fit >= RARE:
                        fns.append(fn)
                        ws.append(core.KIND_WEIGHTS.get(k, 1) * w / total * fit)
        _tables[key] = (fns, ws)
    fns, ws = _tables[key]
    if not fns:
        raise SystemExit(f"no family of level {level} matches kind={kind} family={name} file={file}")
    for _ in range(40):
        fn = rng.choices(fns, ws)[0]
        for _ in range(60):
            p = fn(rng)
            lv = core.problem_level(p)
            if lv == level or (not exact and lv < level):
                return p
    raise ValueError(f"no problem of level {level} in 40 families")


class FreeItems:
    """The freely worded items (free.py) that are not held out for testing, with how often each is of each level."""

    def __init__(self):
        orig = core.run_veri
        import free
        core.run_veri = orig  # free.py takes the limit off Veri's cache; a long run needs it
        self.free = free
        self.items, self.share = [i for i in free.load([]) if not i.held], []
        for item in self.items:
            rng, c, n = random.Random(f"profile:{item.id}"), [0] * 6, 0
            for _ in range(6):
                try:
                    ps = free.problems(item, free.drawn(item, rng))
                except ZeroDivisionError:
                    continue
                c[max([core.problem_level(p) for p in ps if p.program], default=1)] += 1
                n += 1
            self.share.append([x / max(n, 1) for x in c])

    def weights(self, level: int, exact: bool) -> list[float]:
        return [s[level] if exact else sum(s[1:level + 1]) for s in self.share]


def build_free(idx: int, args, src: FreeItems) -> tuple[dict | None, str]:
    """Conversation idx of a level's set, from a freely worded item of that level; now and then another item of that
    level or below comes after it."""
    rng = random.Random(f"{args.seed}:{idx}:free")
    style = rng.choices(["clean", "lower", "slips"], [60, 28, 12])[0]
    used = [rng.choices(src.items, src.weights(args.level, True))[0]]
    talk = src.free.turns_of(used[0], rng, style)
    if rng.random() < 0.25:
        other = rng.choices(src.items, src.weights(args.level, False))[0]
        if other is not used[0]:
            used.append(other)
            talk += src.free.turns_of(other, rng, style)
    rec = {"id": f"v2-{args.seed}-{idx:08d}", "voice": False, "strand": "compute",
           "spec": {"items": [u.id for u in used], "typing": style},
           "conversations": [{"from": "system", "value": args.system}] + talk}
    levels = core.record_levels(rec)
    if max(levels, default=1) != args.level:
        return None, "level"
    rec["spec"] |= {"level": args.level, "levels": levels}
    return rec, ""


# ------------------------------------------------------------------------------------------------- a conversation

def veri_turn(rng: random.Random, p: Problem) -> str:
    prog = p.program.strip()
    leads = SEARCH_LEADS if re.search(r"\b(find|search|count|all|some|prove)\b", prog) and rng.random() < 0.5 else LEADS
    if p.docs is not None:
        leads = LOOKUP_LEADS
    lead = rng.choice(leads) + " " if rng.random() < LEAD else ""
    if p.obey:
        lead = ""  # the user said how the reply must look, and words before the program are part of the reply
    say = re.sub(r" {2,}", " ", rng.choice(p.say)).strip()
    blocks = "".join(f"{VERI_OPEN}{t}{VERI_CLOSE}{RESULT_OPEN}{text}{RESULT_CLOSE}{words and words + ' '}"
                     for t, text, words in core.programs(p))
    return f"{lead}{blocks}{say}"


_PLAIN_ANSWER = re.compile(r"-?\d+(?:\.\d+)?(?:/\d+)?(?: [A-Za-z°%/^²³0-9]+){0,2}")
_BLOCK = re.compile(re.escape(VERI_OPEN) + "(.*?)" + re.escape(VERI_CLOSE) + re.escape(RESULT_OPEN) + "(.*?)" + re.escape(RESULT_CLOSE), re.S)


def block(program: str) -> str:
    """A program and what Veri prints for it, as they stand in a reply."""
    program = program.strip()
    return f"{VERI_OPEN}{program}{VERI_CLOSE}{RESULT_OPEN}{run_veri(program)}{RESULT_CLOSE}"


def corrected(rng: random.Random, p: Problem, said: str, want: int | None) -> Problem | None:
    """Only the family knows the roles, constraints and dependent facts of a changed input."""
    if p.correct is None:
        return None
    q = p.correct(rng)
    if q.first or q.docs is not None or q.obey or q.holds or not q.program.strip():
        return None
    if q.program.strip() == p.program.strip() or (want and core.problem_level(q) > want):
        return None
    if verify(q, True):
        return None
    # A correction may use facts from the earlier question and the update, but no hidden inputs.
    known = set(numbers(said)) | core.COMMON
    for ask in q.ask:
        if core.program_numbers(q.program) - known - set(numbers(ask)):
            return None
    return q


def explained(rng: random.Random, p: Problem, answer: str) -> str:
    """How the answer to `p` came about: the family's words for the relationship (`explain`), and the sum as the
    program has it. All of it stands in the conversation already, so it is said with no program. "" when there is
    neither: a program of several lines with no words from its family, or an answer that is the sum itself."""
    prog = p.program.strip()
    expr = prog[len("answer "):].strip() if "\n" not in prog and prog.startswith("answer ") else ""
    expr = re.sub(r"\s*--.*$", "", expr)  # a comment in the program is not part of the sum
    if len(expr) > 60 or re.search(r'[<>{}|"\[\]]', expr) or not _PLAIN_ANSWER.fullmatch(answer):
        expr = ""
    why = rng.choice(p.explain) if p.explain else ""
    if not expr:
        return f"{why} {re.sub(r' {2,}', ' ', rng.choice(p.say)).strip()}" if why else ""
    if answer == "1 days":
        answer = "1 day"  # human-facing explanation only, preserve the interpreter result
    if why:
        calc = rng.choice(["So I worked out {e}, which gives {a}.", "That is {e}, which makes {a}.", "As a sum: {e} = {a}.",
                           "So the sum is {e}, and that gives {a}.", "I ran {e} and got {a}.", "In numbers: {e} = {a}."])
    else:
        calc = rng.choice(["I worked out {e}, which gives {a}.", "I calculated {e}, and that gives {a}.",
                           "The sum is {e}, which comes to {a}.", "I ran {e} and got {a}.", "As a sum: {e} = {a}.",
                           "I took your numbers and ran {e}, which gives {a}.", "It is {e}, which makes {a}.",
                           "From your numbers: {e} = {a}."])
    return f"{why} {calc.format(e=expr, a=answer)}".strip()


def unsound(pairs: list, before: str, want, answer: str) -> str:
    """"" when the turns of a check are sound; otherwise what is wrong. Every program runs and is of the level, and
    holds only numbers that were said or printed (a corrected number is said in the same exchange). An answer the
    user doubted comes out the same again. A reply says only numbers that were said or printed, and no mark of a
    template is left. `before` is all that stands in the conversation, `answer` what Veri printed for the question."""
    given = before
    for step, said, reply in pairs:
        given += " " + said
        for prog, text in _BLOCK.findall(reply):
            got = core.answer_text(text)
            if got is None or "evidence: unknown" in text or text != run_veri(prog):
                return f"the program fails: {prog[:60]!r}"
            if want and core.program_level(prog) > want:
                return f"a program above the level: {prog[:60]!r}"
            if new := core.program_numbers(prog) - set(numbers(given)) - core.COMMON:
                return f"the program brings {sorted(core.vnum(n) for n in new)}: {prog[:60]!r}"
            if step in ("check:sure", "check:wrong", "check:other") and not core.same_answer(answer, got):
                return f"the answer changed to {got[:40]!r}"
            given += f" {prog} {text}"
        words = _BLOCK.sub(" ", reply)
        if extra := core.unprinted(words, given):
            return f"the reply says {[core.vnum(n) for n in extra]}, which was neither said nor printed"
        if re.search(r"<[^<>]*\|[^<>]*>|\{\w+\}", said + " " + words) or not words.strip() or not said.strip():
            return "alternatives or a slot of a template are left, or a turn is empty"  # a grid's own bars are no fault
        given += " " + reply
    return ""


def tidy_correction(user: str) -> str:
    """Remove acknowledgements inserted by ordinary follow-up templates before an input revision."""
    match = re.match(r"^((?:(?:actually|sorry|wait), |correction: )?)(?:(?:ok|right|thanks|great|got it|nice|cool|hmm)[,.] )?(.*)$", user, re.I)
    if not match:
        return user
    lead, words = match.groups()
    if lead.lower() == "actually, ":
        words = re.sub(r"^(there are|it) actually ", r"\1 ", words, flags=re.I)
    if lead and not words.startswith("I "):
        words = words[:1].lower() + words[1:]
    elif not lead and user[:1].isupper():
        words = words[:1].upper() + words[1:]
    return lead + words


def check_turns(rng: random.Random, p: Problem, said: str, want, how: str, answer: str) -> list:
    """The turns of one kind of check (CHECK_HOW) on the answer to `p`, as (step, what the user says, the reply); []
    when the kind does not fit the problem."""
    spin = core.spin
    say = re.sub(r" {2,}", " ", rng.choice(p.say)).strip()
    if re.match(r"[a-z]{2,} ", say):
        say = say[0].upper() + say[1:]  # here it comes after a sentence ("I checked it again. About 91.7%.")

    def number_given(asked_back: bool):
        """The user gives one of the numbers again, and the program is written with it."""
        q = corrected(rng, p, said, want)
        if q is None:
            return None
        update = rng.choice(q.ask)
        intro = rng.choice(["", "Actually, ", "Sorry, ", "Correction: ", "Wait, "]) if not asked_back else ""
        user = intro + update if not intro or update.startswith("I ") else intro + update[0].lower() + update[1:]
        return "check:corrected", tidy_correction(user), veri_turn(rng, q)

    def question_meant(asked_back: bool):
        """The user says which question they wanted, and that one is answered."""
        if not p.meant:
            return None
        q = rng.choice(p.meant)(rng)
        if verify(q, True) or (want and core.problem_level(q) > want):
            return None
        ask = rng.choice(q.ask)
        if asked_back:
            user = f"{rng.choice(['I meant:', 'I wanted to know:', 'This:', 'What I wanted to know:', 'My question was:', '', '', ''])} {ask}".strip()
        else:
            user = spin(rng, "<No, I meant this:|That's not what I meant.|Not that.|You misunderstood me.|I asked something else.|"
                             "That's not what I asked.|No.|Sorry, I meant something else.|I meant:|No, I wanted to know something else.|"
                             "Wrong question.>") + " " + ask
        pre = rng.choice(["Sorry. ", "Ah, sorry. ", "Okay. ", "Got it. ", "I see. ", "", "", ""])
        return "check:meant", user, f"{pre}{block(q.program)}{re.sub(r' {2,}', ' ', rng.choice(q.say)).strip()}"

    def then(stop: float, accept: float) -> list:
        """After a reply that stood, the user now and then says stop, or takes the answer."""
        r = rng.random()
        if r < stop:
            return [("check:stop", spin(rng, STOP), spin(rng, STOPPED))]
        return [("check:accept", spin(rng, ACCEPT), spin(rng, ACCEPTED))] if r < stop + accept else []

    if how == "stop":
        return [("check:stop", spin(rng, STOP), spin(rng, STOPPED))]
    if how == "corrected":
        turn = number_given(False)
        return [turn] if turn else []
    if how == "misread":
        if p.meant and rng.random() < 0.5 and (turn := question_meant(False)):
            return [turn]  # said in one go: "That's not what I meant. How much more can it hold?"
        turn = (question_meant(True) if rng.random() < 0.6 else None) or number_given(True) or question_meant(True)
        return [("check:misread", spin(rng, MISREAD), spin(rng, ASK_BACK)), turn] if turn else []
    if how == "explain":
        text = explained(rng, p, answer)
        return [("check:explain", spin(rng, EXPLAIN), text)] + then(0.03, 0.15) if text else []
    # The original turn is verified. Explain the relationship or use the independently checked
    # alternative. Repeating the identical code cannot check how the question was interpreted.
    way = p.other_way.strip()
    second = way and way != p.program.strip() and (not want or core.program_level(way) <= want)
    why = explained(rng, p, answer)
    if second:
        review = rng.choice(["Let me check another way. ", "", "One moment. "]) + block(way)
        review += rng.choice(p.explain) + " " + say if p.explain else say
    else:
        review = why or say
    if how == "sure":
        return [("check:sure", spin(rng, SURE), review)] + then(0.05, 0.12)
    if how == "other":
        # Never contradict a user by treating a field, intermediate value or rounded result as
        # the requested scalar. Restrict alternative claims to simple exact integer answers.
        if not re.fullmatch(r"[1-9]\d*", answer) or numbers(say) != [Fraction(answer)] or "round(" in p.program:
            return []
        n = int(answer)
        o = rng.choice([v for v in (n+1, n-1, n+2, n+10, n*2, n-10) if v > 0])
        user = spin(rng, f"<I got {o}.|I get {o}.|I make it {o}.|My answer was {o}.|Shouldn't it be {o}?|Isn't it {o}?|"
                         f"I thought it was {o}.|Hmm, I have {o}.|I think it's {o}.|My calculator says {o}.|Are you sure? I got {o}.>")
        return [("check:other", user, review)] + then(0.05, 0.2)
    if not second and not why:
        return [("check:wrong", spin(rng, WRONG), spin(rng, ASK_BACK))] + then(0.1, 0)
    pairs = [("check:wrong", spin(rng, WRONG), (review + " " + spin(rng, WHAT_IS_OFF)).strip())]
    if rng.random() < 0.5:  # the user says what was off
        turn = (question_meant(True) if rng.random() < 0.35 else None) or number_given(True) or question_meant(True)
        if turn:
            return pairs + [turn]
    return pairs + then(0.12, 0)


def check_exchange(rng: random.Random, p: Problem, said: str, before: str, want, how: str | None = None, faults: list | None = None) -> list:
    """The user comes back to the answer to `p`: the turns that follow, as (step, what the user says, the reply), or
    [] when no kind of check fits. `said` is all the user has said so far and `before` all that stands in the
    conversation. A kind that does not fit gives way to a plainer one (CHECK_ELSE). `how` asks for one kind;
    `faults` collects what `unsound` found in turns that were thrown away, for `check`."""
    how = how or ("misread" if p.meant and rng.random() < MEANT else rng.choices(*CHECK_HOW)[0])
    answer = core.answer_text(run_veri(p.program.strip())) or ""
    while how:
        if pairs := check_turns(rng, p, said, want, how, answer):
            why = unsound(pairs, before, want, answer)
            if not why:
                return pairs
            if faults is not None:
                faults.append(f"{how}: {why}")
        how = CHECK_ELSE.get(how)
    return []


def build(idx: int, args, llm: LLM | None) -> tuple[dict | None, str]:
    """Conversation idx of the run: (record, "") or (None, why it was thrown away)."""
    rng = random.Random(f"{args.seed}:{idx}")
    n = rng.choices(*EXCHANGES)[0]
    style = rng.choices(["clean", "lower", "slips"], [60, 28, 12])[0]
    turns: list[tuple[str, str]] = []
    steps, families, reworded, rules = [], [], [], []
    cur, pool = None, []
    want, levels = getattr(args, "level", None), []  # --level: the conversation's hardest exchange is of this level
    library = None  # whether the user has documents, once a lookup has shown it: it stays so for the conversation
    checked = False  # the user came back to an answer (the step `check`): once in a conversation

    def fits(q: Problem) -> bool:
        return q.docs is None or library is None or library == (q.docs != core.LOOKUP_ERRORS[0])

    def human(text: str, keep: list[str], chance: float, before: str = "", opener: bool = False) -> str:
        how, after = "plain", ""
        pasted = "\n" in text  # a table or a list the user pasted stays exactly as it is
        if llm is not None and not pasted and rng.random() < chance:
            text, why = reword(llm, rng, text, keep, args.tries)
            how = "llm" if not why else "plain:" + why
        elif opener and not before and rng.random() < OPENER:
            before = rng.choice(OPENERS)
        if opener and not pasted and rng.random() < CLOSER:
            after = rng.choice(CLOSERS)
        reworded.append(how)
        text = f"{before} {text}".strip() + (f" {after}" if after else "")
        return text if pasted else typed(rng, re.sub(r" {2,}", " ", text), style, must_keep(text, keep))

    while len(steps) < n:
        if cur is not None and cur.holds and not pool:
            break  # the user said how to reply "from now on", and no other family would know
        p, below = None, want and max(levels, default=0) < want
        last = len(steps) == n - 1
        if cur is not None and pool and (cur.holds or rng.random() < FOLLOW) and not (below and last and not cur.holds):
            while pool and p is None:
                p, how = pool.pop(rng.randrange(len(pool)))(rng), "follow"
                if want and core.problem_level(p) > want:
                    p = None  # a follow-up above the level is not asked
        if p is None:
            if cur is not None and cur.holds:
                break
            exact = below and (last or rng.random() < EXACT)  # the last question brings the level, if none has yet

            def new() -> Problem:
                return draw_level(rng, want, exact, args.kind, args.family, args.file) if want else draw(rng, args.kind, args.family, args.file)
            p, how = new(), "open" if cur is None else "switch"
            for _ in range(20):
                if fits(p):
                    break
                p = new()
            else:
                break  # only families of the other sort are asked for (--family)
        if why := verify(p, how == "follow"):
            return None, f"{p.kind}/{p.family} ({how}): {why}"
        if p.docs is not None:
            library = p.docs != core.LOOKUP_ERRORS[0]
        steps.append(how)
        families.append(f"{p.kind}/{p.family}")
        rules.append([list(r) for r in p.obey])
        if how == "follow":
            turns.append(("human", human(rng.choice(p.ask), p.keep, 0)))
            pool = list(p.follow)  # a follow-up is written to come straight after its own question, so only its own follow
        else:
            bridge = rng.choice(BRIDGES) if how == "switch" else ""
            if p.clarify and rng.random() < CLARIFY and not (want and core.problem_level(p, True) > want):
                steps[-1] += "+clarify"
                turns.append(("human", human(p.clarify[0], [], 0, bridge)))
                turns.append(("gpt", p.clarify[1]))
                turns.append(("human", typed(rng, p.clarify[2], style, must_keep(p.clarify[2], []))))
            else:
                ask = rng.choice(p.ask)
                may = p.kind in REWORD_KINDS and len(ask.split()) <= REWORD_WORDS
                turns.append(("human", human(ask, p.keep, args.reword if may else 0, bridge, opener=True)))
            pool = list(p.follow)
        asked = turns[-1][1]
        turns.append(("gpt", veri_turn(rng, p)))
        levels.append(core.problem_level(p, "clarify" in steps[-1]))
        if p.holds and cur is None:
            n = max(n, rng.choice([2, 3, 3, 4]))  # a standing request is worth little in one exchange
        cur = p
        if not checked and rng.random() < CHECK and p.program.strip() and not (p.obey or p.holds or p.first or p.docs is not None):
            pairs = check_exchange(rng, p, " ".join(v for f, v in turns if f == "human"), " ".join(v for _, v in turns), want)
            checked, n = bool(pairs), n + len(pairs)  # exchanges more: the conversation's questions stay as many
            for step, said, reply in pairs:
                steps.append(step)
                families.append(f"{p.kind}/{p.family}")
                rules.append([])
                reworded.append("plain")
                turns.append(("human", typed(rng, said, style, must_keep(said, []))))
                turns.append(("gpt", reply))
                if progs := [prog for prog, _ in _BLOCK.findall(reply)]:
                    levels.append(core.turn_level(progs))
            if any(step in ("check:corrected", "check:meant") for step, _, _ in pairs):
                pool = []  # its follow-ups speak of the question as it was
            if pairs and pairs[-1][0] == "check:stop":
                break
    if rng.random() < THANK and not cur.holds and steps[-1] not in ("check:stop", "check:accept"):
        t, r = rng.choice(THANKS)
        turns += [("human", t), ("gpt", r)]
    if want and max(levels, default=0) != want:
        return None, "level"
    spec = {"exchanges": len(steps), "steps": steps, "families": families, "typing": style, "wording": reworded,
            "level": max(levels), "levels": levels}
    if any(rules):
        spec["rules"] = rules  # per exchange: how the user said the reply must look, as `core.obeys` reads it
    return {
        "id": f"v2-{args.seed}-{idx:08d}", "voice": False, "strand": "compute", "spec": spec,
        "conversations": [{"from": "system", "value": args.system}] + [{"from": f, "value": v} for f, v in turns],
    }, ""


def same_key(rec: dict) -> str:
    """Two conversations whose user says the same things are one."""
    said = " | ".join(c["value"] for c in rec["conversations"] if c["from"] == "human")
    return re.sub(r"[^a-z0-9|]+", " ", said.lower()).strip()


# ------------------------------------------------------------------------------------------------- modes

def check(args) -> int:
    """Every family, its follow-ups and its questions with a number missing, against Veri. No model."""
    bad = len(BROKEN)
    for name in core.NAMES:
        if core.answer_text(run_veri(f"let {core.ident(name)} = 1\nanswer {core.ident(name)}")) != "1":
            print(f"NAMES: {name} is not usable as a Veri name")
            bad += 1
    for why in core.rule_failures():
        print("RULES:", why)
        bad += 1
    for why in core.level_failures():
        print("LEVELS:", why)
        bad += 1
    # a family asked thousands of times needs many sentence frames: the fewest that pass, for 300 draws or more
    scale = min(1.0, args.count / 300)
    need_q, need_r, need_f = (max(2, round(n * scale)) for n in (40, 8, 10))
    thin = loose = 0
    print(f"{'kind/family':40} {'drawn':>6} {'follow':>6} {'distinct':>8} {'frames: ask':>11} {'reply':>5} {'follow':>6}  failures")

    def where_written(f) -> tuple:
        """The place in a family file where a follow-up is written: its own kind of question."""
        inner = f
        for _ in range(6):  # through the wrappers that hand a follow-up on as a default (`lambda r, f=f: ...`)
            held = getattr(inner, "__defaults__", None)
            if not held or not callable(held[0]):
                break
            inner = held[0]
        code = getattr(inner, "__code__", None)
        return (code.co_filename, code.co_firstlineno) if code else (repr(inner), 0)

    def told(q: Problem) -> str:
        """What stands in the conversation once q is answered: the question, the program and what Veri printed."""
        return " ".join(q.ask) + " " + core.printed(q) + " "

    def one(item) -> tuple[str, int, bool, bool]:
        kind, name, fn = item
        rng = random.Random(f"check:{args.seed}:{name}")
        fails, asks, follows, formed = Counter(), set(), 0, False
        fq, fr, ff = set(), set(), set()
        says, brought, method, shown = 0, [], Counter(), []
        drawn_checks, kinds = 0, Counter()
        slots: dict = {}  # per follow-up as written (its line in the file): how often drawn, and the numbers it brought
        for _ in range(args.count):
            try:
                p = fn(rng)
                first = [(f(rng), p, where_written(f)) for f in p.follow for _ in range(2)]
                second = [(f(rng), q, where_written(f)) for q, _, _ in first for f in q.follow]
                todo = [(p, "")] + [(q, " follow-up") for q, _, _ in first] + [(g, " second follow-up") for g, _, _ in second]
                before = [""] + [told(p) for _ in first] + [told(p) + told(q) for _, q, _ in second]
                slot = [None] + [w for _, _, w in first] + [w for _, _, w in second]
            except Exception as e:  # a family that can't draw is a failure of the family
                fails[f"raised {type(e).__name__}: {e}"] += 1
                continue
            # the strict look: a reply says only what was said or printed, and a follow-up's program brings no number
            method.update(core.program_numbers(p.program) - set(numbers(" ".join(p.ask))))
            for (q, where), ctx, at in zip(todo, before, slot):
                given = ctx + told(q)
                if extra := [n for s in q.say for n in core.unprinted(s, given)]:
                    says += 1
                    if len(shown) < 2:
                        shown.append(f"      says {sorted({core.vnum(n) for n in extra})}{where}: "
                                     f"{core.answer_text(core.programs(q)[-1][1])!s:.60} -> {q.say[0][:110]!r}")
                if where:
                    had = ctx + " ".join(q.ask) + " " + " ".join(text for _, text, _ in core.programs(q)[:-1])
                    if q.docs is not None and (new := core.unsaid_in_queries(q, had)):
                        fails[f"a query asks for {new}, which nobody said{where}"] += 1
                    new = core.program_numbers(q.program) - set(numbers(had)) - core.COMMON
                    drawn, held = slots.setdefault(at, [0, Counter()])
                    slots[at][0] = drawn + 1
                    held.update(new)
                    if new:
                        brought.append((new, at, f"{q.ask[0][:80]!r} -> {q.program[:110]!r}"))
            asks.add(p.ask[0])
            formed = formed or bool(p.obey)  # the question fixes the form of the reply: few reply frames is right
            follows += len(todo) - 1
            fq.add(core.frame(rng.choice(p.ask)))
            fr.add(core.frame(rng.choice(p.say)))
            ff |= {core.frame(rng.choice(q.ask)) for q, where in todo if where}
            for q, where in todo:
                if why := verify(q, bool(where)):
                    fails[f"{why}{where} | {q.program[:90]!r}"] += 1
            if drawn_checks < CHECK_DRAWS and p.program.strip() and not (p.obey or p.holds or p.first or p.docs is not None):
                drawn_checks += 1  # every kind of check on this answer: what is made must be sound
                for q in [f(rng) for f in p.meant]:
                    why = verify(q, True)
                    if not why and (new := core.program_numbers(q.program) - set(numbers(told(p) + q.ask[0])) - core.COMMON):
                        why = f"the program brings {sorted(core.vnum(n) for n in new)}"
                    if why:
                        fails[f"{why} meant | {q.program[:90]!r}"] += 1
                for how in CHECK_HOW[0]:
                    faults: list[str] = []
                    made = check_exchange(rng, p, p.ask[0], told(p), None, how, faults)
                    kinds.update(step for step, _, _ in made)
                    for why in faults:
                        fails[f"check {why}"] += 1
            if p.clarify and (len(p.clarify) != 3 or not all(p.clarify)):
                fails["clarify is not three texts"] += 1
        few = "".join(t for t, n, need in (("Q", len(fq), need_q), ("R", len(fr), need_r), ("F", len(ff), need_f))
                      if n < need and (t != "F" or follows) and (t != "R" or not formed))
        # part of the family's method, and no sum: a number the opening programs hold unsaid in 1 draw of 50 or
        # more, and a number one follow-up brings in most of its draws (a bound to search up to, the 31 of December)
        own = {n for n, k in method.items() if k >= max(3, args.count / 50)}
        fixed = {at: {n for n, k in held.items() if drawn >= 10 and k >= 0.6 * drawn} for at, (drawn, held) in slots.items()}
        brought = [(new - own - fixed[at], text) for new, at, text in brought if new - own - fixed[at]]
        shown += [f"      brings {sorted(core.vnum(n) for n in new)}: {text}" for new, text in brought[:2]]
        row = (f"{kind + '/' + name:40} {args.count:>6} {follows:>6} {len(asks):>8} {len(fq):>11} {len(fr):>5} "
               f"{len(ff):>6}  {sum(fails.values()) or ''}{' thin:' + few if few else ''}"
               f"{f' says:{says}' if says else ''}{f' brings:{len(brought)}' if brought else ''}")
        return ("\n".join([row] + [f"      {k}x {why[:230]}" for why, k in fails.most_common(3)] + shown),
                sum(fails.values()), bool(few), bool(says or brought), kinds)

    todo = [(kind, name, fn) for kind in sorted(core.FAMILIES) for name, _, fn in core.FAMILIES[kind]
            if not ((args.kind and kind != args.kind) or (args.family and name not in args.family.split(","))
                    or (args.file and fn.__module__ != args.file))]
    made = Counter()
    with ThreadPoolExecutor(args.workers) as pool:  # Veri runs as its own program, so threads do run side by side
        for row, failed, few, head, kinds in pool.map(one, todo):
            print(row, flush=True)
            bad += failed
            thin += few
            loose += head
            made.update(kinds)
    print("turns of a check made and found sound:", ", ".join(f"{k.split(':')[1]} {v}" for k, v in made.most_common()) or "none")
    print("all families agree with Veri" if not bad else f"{bad} failures")
    print(f"{thin} families are thin: fewer than {need_q} question frames (Q), {need_r} reply frames (R) or "
          f"{need_f} follow-up frames (F) in {args.count} draws" if thin else "no family is thin")
    print(f"{loose} families do a sum in the head: a reply says a number that was neither said nor printed (says), or "
          f"a follow-up's program brings one (brings)" if loose else "every reply says only what was said or printed")
    return 1 if bad else 0


def show(rec: dict):
    print(f"--- {rec['id']}  {rec['spec']['families']}  {rec['spec']['wording']}")
    for c in rec["conversations"][1:]:
        print(f"{'USER  ' if c['from'] == 'human' else 'BANTAM'} {c['value']}")
    print()


def sample(args):
    llm = ensure_server(args)
    for idx in range(args.start, args.start + args.count):
        rec, why = build(idx, args, llm)
        show(rec) if rec else print("thrown away:", why, "\n")


def run(args):
    out = DATA / args.name
    out.mkdir(parents=True, exist_ok=True)
    scripts, rejects = out / "scripts.jsonl", out / "rejects.jsonl"
    done, seen = set(), set()
    if scripts.exists():
        for line in scripts.open(encoding="utf-8"):
            rec = json.loads(line)
            done.add(int(rec["id"].rsplit("-", 1)[1]))
            seen.add(same_key(rec))
    if rejects.exists():
        done |= {json.loads(line)["idx"] for line in rejects.open(encoding="utf-8")}
    llm = ensure_server(args)
    lock = threading.Lock()
    kept, dup, bad, t0 = len(seen), 0, 0, time.time()
    src, free_share = None, 0.0
    if args.level:  # a level's set: the families' problems of that level, and the freely worded items of that level
        level_profile()
        if not (args.kind or args.family or args.file):
            src = FreeItems()
            free_share = min(FREE_SHARE, FREE_DRAWS * sum(src.weights(args.level, True)) / max(args.count, 1))
        print(f"level {args.level} ({core.LEVELS[args.level - 1]}): {free_share:.0%} of the set from free items", flush=True)
    start_kept = kept
    todo = (i for i in range(10 ** 9) if i not in done)

    def one(idx: int):
        nonlocal kept, dup, bad
        try:
            if src is not None and random.Random(f"{args.seed}:{idx}:source").random() < free_share:
                rec, why = build_free(idx, args, src)
            else:
                rec, why = build(idx, args, llm)
        except Exception as e:  # the server went away, or a family raised: recorded, and the run goes on
            rec, why = None, f"raised {type(e).__name__}: {e}"
        with lock:
            if rec is None:
                bad += why != "level"  # a conversation that ended below its level is no fault
                with rejects.open("a", encoding="utf-8") as f:
                    f.write(json.dumps({"idx": idx, "why": why}, ensure_ascii=False) + "\n")
            elif (key := same_key(rec)) in seen:
                dup += 1
                with rejects.open("a", encoding="utf-8") as f:
                    f.write(json.dumps({"idx": idx, "why": "the same user turns as an earlier conversation"}) + "\n")
            else:
                seen.add(key)
                kept += 1
                with scripts.open("a", encoding="utf-8") as f:
                    f.write(json.dumps(rec, ensure_ascii=False) + "\n")
                if kept % args.report == 0:
                    rate = (kept - start_kept) / (time.time() - t0)
                    print(f"{kept}/{args.count} kept, {dup} repeats, {bad} thrown away, {rate:.1f}/s", flush=True)

    with ThreadPoolExecutor(args.workers) as pool:
        while kept < args.count:
            batch = [next(todo) for _ in range(min(args.workers * 8, args.count - kept))]  # never more than are missing
            list(pool.map(one, batch))
            if bad > 50 and bad > kept:
                sys.exit(f"More conversations are thrown away than kept; see {rejects}.")
    print(f"{kept} conversations in {scripts} ({dup} repeats and {bad} failed checks in this run)")
    stats(args)


def stats(args):
    path = DATA / args.name / "scripts.jsonl"
    kinds, fams, ex, word, steps = Counter(), Counter(), Counter(), Counter(), Counter()
    by_level, by_exchange, wrong, free_items, total, checks = Counter(), Counter(), 0, Counter(), 0, 0
    for line in path.open(encoding="utf-8"):  # one at a time: a large set does not fit in memory comfortably
        rec = json.loads(line)
        s = rec["spec"]
        total += 1
        read = core.record_levels(rec)  # the levels as the text itself gives them, against what the record says
        by_level[max(read, default=1)] += 1
        by_exchange.update(read)
        wrong += "level" in s and (s["level"] != max(read, default=1) or s["levels"] != read)
        if "items" in s:  # a freely worded item (free.py)
            free_items.update(s["items"])
            continue
        ex[s["exchanges"]] += 1
        for f in s["families"]:
            kinds[f.split("/")[0]] += 1
            fams[f] += 1
        word.update(w.split(":")[0] if w.startswith("llm") or w == "plain" else w for w in s["wording"])
        steps.update(s["steps"])
        checks += any(step.startswith("check:") for step in s["steps"])
    problems = sum(kinds.values())
    print(f"{total} conversations, {problems} problems, {len(fams)} families")
    print("conversations by level:", ", ".join(f"{k} {core.LEVELS[k - 1]} {v}" for k, v in sorted(by_level.items())))
    print("exchanges by level:", ", ".join(f"{k} {v}" for k, v in sorted(by_exchange.items())))
    if wrong:
        print(f"LEVELS: {wrong} records say another level than their text gives")
    if free_items:
        print(f"freely worded: {sum(free_items.values())} items in conversations, {len(free_items)} different, "
              f"the most drawn {max(free_items.values())} times")
    print("exchanges:", dict(sorted(ex.items())))
    print("steps:", dict(steps.most_common()))
    print(f"the user comes back to an answer (check) in {checks} conversations, {checks * 100 / max(total, 1):.1f}%")
    print("problems by kind:", ", ".join(f"{k} {v * 100 // problems}%" for k, v in kinds.most_common()))
    print("user turns:", ", ".join(f"{k} {v}" for k, v in word.most_common(8)))
    rej = DATA / args.name / "rejects.jsonl"
    if rej.exists():
        why = Counter(re.sub(r"\d+", "N", json.loads(line)["why"])[:90] for line in rej.open(encoding="utf-8"))
        print("thrown away:", sum(why.values()))
        for w, k in why.most_common(8):
            print(f"  {k}x {w}")


# what a wording fault looks like in a finished set: (name, pattern, where: "user", "reply" or "both")
FAULTS = [
    ("a bar or a bracket left from spin", r"[<>{}]|\|(?! \d)", "both"),
    ("two spaces, or a space before a mark", r"  | [,.?!;:](?:\s|$)", "both"),
    ("a mark doubled", r"[,;:]{2}|\?\?|[a-z]\.\.(?!\.)|[a-z][.?!],|,[.?!]", "both"),
    ("'a' before a vowel sound", r"\b[Aa] (?!one\b|one-|once\b|and\b|is\b|are\b|or\b|in\b|as\b|if\b|at\b|a\b|on\b|of\b|equals\b)"
                                 r"(?:[aeio][a-z]|8\d*\b|11\b|18\b|hour)", "both"),
    ("'an' before a consonant", r"\b[Aa]n (?:[bcdfgjklmnpqrstvwxyz]|[2345679]\b|1\b|(?!1[18]\b|8)[1-9]\d\b)", "both"),
    ("a plural after 1", r"(?<![\d.,/:-])1 (?:days|years|weeks|months|hours|minutes|seconds|metres|people|moves|ways|points|"
                         r"steps|times(?! \d))\b", "both"),
    ("a word doubled", r"\b(the|an|is|are|of|to|in|and|so|then|that|it|how|what) \1\b", "both"),
    ("Python showing through", r"None\b(?! of)|Fraction\(|\bnan\b|\[\]|\(\)|\d\.\d{7,}", "both"),
    ("a small letter after a full stop", r"[a-z]{3}[.?!] [a-z]{2}", "clean"),
    ("a reply with no words or numbers", r"^\W*$", "reply"),
]


# where the user says how to reply, these are what was asked for: JSON, <<a title>>, all small letters
ASKED_FOR = {"a bar or a bracket left from spin", "a small letter after a full stop"}
BROKEN_RULE = "a reply that breaks what the user asked for"
# the reply did a sum of its own: a small model should say what Veri printed. A rounding or a percentage of the
# result counts here too, so read the examples
UNBACKED = "a number in the reply that is in neither the question, the program nor the result"
# a follow-up that draws a value again without saying so ("And 24 lengths?" worked out for another pool) looks like
# this, and so does a program with a sum done in the head (26 for "4 km further" than 22). A number the family's
# opening programs often hold unsaid is part of its method (the 1000 of metres in a kilometre) and is let through;
# a fair follow-up that brings a constant of its own (the 100 of a percentage) shows up, so read the examples
UNSAID = "a number in the program of a follow-up or of a check that nobody gave and nothing printed before"


def exchanges(rec: dict, talk: bool = False):
    """Each computed exchange of a record: (family, step, the user's turns so far, program, all that was said and
    printed before the program, the assistant's turn). With `talk`, also the replies of a check that have no
    program (an explanation, a question back), with "" for the program."""
    asked = before = ""
    if "families" not in rec["spec"]:
        return  # a freely worded item (free.py), which `free.py check` reads
    for step, fam, _, users, replies in core.by_step(rec):
        for said, reply in zip(users, replies):
            asked += " " + said
            before += " " + said
            if VERI_OPEN in reply:
                earlier, _, last = reply.rpartition(VERI_OPEN)  # the lookups before the sum belong to what was said
                yield fam, step, asked, last.split(VERI_CLOSE)[0], before + " " + earlier, reply
            elif talk and step.startswith("check:"):
                yield fam, step, asked, "", before, reply
            before += " " + reply


def method_numbers(path) -> dict[str, set]:
    """Per family, the numbers its opening programs hold without the user giving them, in 1 opening of 50 or more."""
    unsaid, opened = {}, Counter()
    for line in path.open(encoding="utf-8"):
        for fam, step, asked, program, _, _ in exchanges(json.loads(line)):
            if step != "follow":
                opened[fam] += 1
                unsaid.setdefault(fam, Counter()).update(core.program_numbers(program) - set(numbers(asked)))
    return {fam: {n for n, k in c.items() if k >= max(3, opened[fam] / 50)} for fam, c in unsaid.items()}


def lint_body(family: str, who: str, text: str) -> str:
    """Exclude quoted text, pasted tables and valid piecewise comparisons from template lint."""
    body = re.sub(r'"[^"]*"', '"x"', text.partition("\n")[0])
    if who == "user" and family == "conditionals/piecewise_value":
        body = re.sub(r"(?<=\bx )[<>]=?(?= -?\d)|(?<=\d )<=(?= x\b)", "comparison", body)
    return body


def lint(args):
    """Look through a finished set for wording faults: counts by fault and family, with examples to read. A fault
    found here is a family to fix; the patterns are wide on purpose, so read the examples before judging."""
    path = DATA / args.name / "scripts.jsonl"
    found: dict[str, Counter] = {name: Counter() for name in [f[0] for f in FAULTS] + [BROKEN_RULE, UNBACKED, UNSAID]}
    shown: dict[str, list[str]] = {name: [] for name in found}
    turns = ruled = 0
    method = method_numbers(path)
    for line in path.open(encoding="utf-8"):
        rec = json.loads(line)
        spec = rec["spec"]
        if "families" not in spec:
            continue  # a freely worded item (free.py), which `free.py check` reads
        for step, fam, rules, _, replies in core.by_step(rec):
            if rules and replies and VERI_OPEN in replies[-1]:
                ruled += 1
                reply = replies[-1].split(VERI_OPEN)[0] + replies[-1].split(RESULT_CLOSE)[-1]
                if why := core.obeys(reply, rules):
                    found[BROKEN_RULE][fam] += 1
                    if len(shown[BROKEN_RULE]) < args.count:
                        shown[BROKEN_RULE].append(f"[{fam}] {reply[:90]!r} {why}")
        for fam, step, asked, program, before, turn in exchanges(rec, talk=True):
            new = core.program_numbers(program) - set(numbers(asked + " " + before)) - method.get(fam, set()) - core.COMMON
            if (step == "follow" or step.startswith("check:")) and new:
                found[UNSAID][fam] += 1
                if len(shown[UNSAID]) < args.count and sum(fam in t for t in shown[UNSAID]) < 2:
                    shown[UNSAID].append(f"[{fam}] {sorted(core.vnum(n) for n in new)} in {program[:120]!r}")
            reply = turn.split(RESULT_CLOSE)[-1]
            if extra := core.unprinted(reply, asked + " " + before + " " + turn.rpartition(RESULT_CLOSE)[0]):
                found[UNBACKED][fam] += 1
                if len(shown[UNBACKED]) < args.count and sum(fam in t for t in shown[UNBACKED]) < 2:
                    shown[UNBACKED].append(f"[{fam}] {[core.vnum(n) for n in extra]} in {reply[:110]!r}")
        for step, fam, ruled_by, users, replies in core.by_step(rec):
            for who, text in [("user", u) for u in users] + [("reply", r.split(RESULT_CLOSE)[-1]) for r in replies]:
                turns += 1
                body = lint_body(fam, who, text)
                if who == "reply" and re.fullmatch(r"\W*", body):
                    found[FAULTS[-1][0]][fam] += 1
                for name, pattern, where in FAULTS:
                    if (ruled_by or fam.split("/")[0] in core.FORMAT_KINDS) and name in ASKED_FOR:
                        continue
                    if where == "clean" and who == "user" and spec["typing"] != "clean":
                        continue
                    if where in ("user", "reply") and where != who:
                        continue
                    if m := re.search(pattern, body):
                        found[name][fam] += 1
                        if len(shown[name]) < args.count and sum(fam in s for s in shown[name]) < 2:
                            shown[name].append(f"[{fam}] {who}: ...{body[max(0, m.start() - 60):m.end() + 40]}")
    print(f"{turns} turns read, {ruled} replies held to what the user asked for")
    for name in found:
        n = sum(found[name].values())
        print(f"\n{name}: {n}" + (" in " + ", ".join(f"{f} {k}" for f, k in found[name].most_common(12)) if n else ""))
        for s in shown[name]:
            print("   ", s)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("mode", choices=["check", "sample", "run", "stats", "lint"])
    ap.add_argument("--name", default="pilot", help="the folder under data/generated/")
    ap.add_argument("--count", type=int, default=None, help="conversations to have (run), to print (sample), draws per family (check)")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--start", type=int, default=0, help="sample: the first conversation to print")
    ap.add_argument("--kind", help="only this kind of problem")
    ap.add_argument("--family", help="only this family (check: several, with commas between)")
    ap.add_argument("--file", help="only the families written in this file of families/ (its name without .py)")
    ap.add_argument("--url", default="http://127.0.0.1:8091", help="llama.cpp's server")
    ap.add_argument("--model", help="a .gguf to start llama-server with, when none answers at --url")
    ap.add_argument("--no-llm", action="store_true", help="keep the families' own wordings")
    ap.add_argument("--reword", type=float, default=0.3, help="share of opening questions the model rewords")
    ap.add_argument("--tries", type=int, default=3, help="rewordings tried before the plain wording is kept")
    ap.add_argument("--workers", type=int, default=8, help="conversations written at once; the server's slots")
    ap.add_argument("--report", type=int, default=500)
    ap.add_argument("--system", default=SYSTEM, help="the system turn of every record")
    ap.add_argument("--level", type=int, choices=[1, 2, 3, 4, 5],
                    help="run, sample: only conversations whose hardest exchange is of this level (core.LEVELS)")
    args = ap.parse_args()
    if args.count is None:
        args.count = {"check": 300, "sample": 5, "run": 1000, "stats": 0, "lint": 8}[args.mode]
    sys.stdout.reconfigure(encoding="utf-8")
    if not core.VERI_EXE.exists():
        sys.exit(f"Veri is not built at {core.VERI_EXE}: run `cargo build --release --locked`, or set VERI_EXE.")
    if args.mode == "check":
        sys.exit(check(args))
    {"sample": sample, "run": run, "stats": stats, "lint": lint}[args.mode](args)


if __name__ == "__main__":
    main()
