"""Worlds for the lookup families: what a private person keeps in their own notes and papers at home.

The garden notebook, the pets' records, the house plants, the paint colours, the books lent out, the boxes in the
attic. See `lookup_worlds.py` for what a world is; this file only registers more of them.
"""

from __future__ import annotations

from lookup_worlds import (World, Topic, a_day, a_time, between, cap, cents, full_names, models, one_of, places,
                           someone, tenths, world)


@world
def garden_notebook(rng):
    veg = ["carrot", "runner bean", "beetroot", "lettuce", "leek", "parsnip", "pea", "squash", "kale", "radish",
           "onion", "spinach"]
    return World(
        docs="my garden <notebook|notes|diary>|the <garden|seed> notebook|my <seed|sowing> notes", title="Garden notebook",
        items=[f"the {p} {v}" for p, v in zip(places(rng, 5), rng.sample(veg, rng.randint(3, 5)))],
        topics=[
            Topic("sowing date", "date", "", a_day(2024, 2026), "the sowing date",
                  tells="Sowed {it} on {v}.|{It} went in on {v}, straight into the bed.|{It} was sown under fleece on {v}.",
                  asks="When did I sow {it}?|What day did {it} go in?|When was {it} sown?|On what date did I put {it} in?",
                  again="And when did that go in?|When was it sown?|What day did I sow it?",
                  says="You sowed {it} on {v}.|{It} went in on {v}.|On {v}."),
            Topic("spacing", "measure", "cm", between(4, 60, 2), "the spacing",
                  tells="Thin {it} to {v} apart.|{It} wants {v} between plants.|Rows of {it}: {v} between plants.",
                  asks="How far apart should {it} be?|What spacing does {it} need?|How much room goes between plants of {it}?|"
                       "How close can I plant {it}?",
                  again="And how far apart?|What spacing does it want?|How much room between plants?",
                  says="{It} wants {v} between plants.|Space them {v} apart.|{v} apart."),
            Topic("days to harvest", "span", "day", between(25, 160), "the time to harvest",
                  tells="{It} is ready about {v} after sowing.|Harvest {it} some {v} from sowing.|"
                        "From seed to plate, {it} takes {v}.",
                  asks="How long until {it} is ready?|How many days does {it} take to grow?|"
                       "When can I pick {it}, counting from sowing?|How long does {it} take from seed to harvest?",
                  again="And how long until it's ready?|How many days does it take?|How long before I can pick it?",
                  says="{It} is ready about {v} after sowing.|It takes {v} from sowing.|About {v}.",
                  sums={"start": "I sowed {it}", "end": "it is ready to pick"}),
            Topic("germination rate", "percent", "", between(40, 98), "the germination rate",
                  tells="Germination of {it}: {v} came up.|Only {v} of the seed of {it} came up this year.|"
                        "{It} germinated at {v}.|{It} came up well, at {v}.",
                  asks="How many of the seeds of {it} came up?|What was the germination rate for {it}?|"
                       "How well did {it} germinate?",
                  again="And how many came up?|How well did it germinate?",
                  says="{v} of the seed of {it} came up.|The germination rate was {v}.|{v} of the seeds sprouted."),
            Topic("seed packet price", "money", "", cents(1, 6, 5), "the price of a packet",
                  tells="A packet of {it} cost {v}.|{It} was {v} a packet at the garden centre.|Paid {v} for the seed of {it}.",
                  asks="What did a packet of {it} cost?|How much were the seeds for {it}?|How much did I pay for the seed of {it}?",
                  again="And what did the packet cost?|How much were the seeds?",
                  says="A packet cost {v}.|The seeds of {it} were {v} a packet.|{v} a packet.", sums={"each": "packet"}),
            Topic("netting", "yes", "", one_of(True, False), "a note on netting",
                  tells=("Net {it} against the pigeons.|{It} must go under a net, or the birds take it.",
                         "{It} needs no net.|No netting for {it}; the birds leave it alone."),
                  asks="Does {it} need a net?|Do I have to net {it}?|Should {it} go under netting?",
                  again="And does it need a net?|Do I have to net it?",
                  says=("Yes, net {it}.|Yes, it needs a net against the birds.", "No, {it} needs no net.|No, the birds leave it alone.")),
        ],
        asides=["Water in the evening, not at noon.", "The compost bin is full again.", "Ask next door about the hose."],
        sign=rng.choice(["$", "€", "£"]))


@world
def pet_records(rng):
    return World(
        docs="the pet <records|folder|file>|my pet <records|notes>|the vet <papers|records>", title="Pet records",
        items=rng.sample(["Pepper", "Biscuit", "Juno", "Mabel", "Pickle", "Otto", "Clover", "Bramble", "Toffee", "Ziggy",
                          "Hazel", "Rufus"], rng.randint(3, 4)),
        pronoun="",
        topics=[
            Topic("vet", "name", "", lambda r: f"Dr {r.choice(full_names(r, 1))}", "the vet",
                  tells="{It} is seen by {v}.|Vet for {it}: {v}, at the practice on the high street.|{v} looks after {it}.",
                  asks="Who is {its} vet?|Which vet sees {it}?|Who looks after {it} at the vet's?",
                  again="And who's the vet?|Which vet sees that one?",
                  says="{It} is seen by {v}.|{v} is {its} vet.|That's {v}."),
            Topic("last vaccination", "date", "", a_day(2023, 2026), "the date of the last vaccination",
                  tells="{It} had the yearly jabs on {v}.|Last vaccination for {it}: {v}.|Vaccinated {it} on {v}, no reaction.",
                  asks="When did {it} last have the jabs?|When was {it} last vaccinated?|What's the date of {its} last vaccination?",
                  again="And when was the last vaccination?|When did that one last have the jabs?",
                  says="{It} was last vaccinated on {v}.|On {v}.|The last jabs were on {v}."),
            Topic("weight", "measure", "kg", tenths(2, 40), "the weight",
                  tells="{It} weighed {v} at the last check.|Weight of {it} on the vet's scale: {v}.|{It}: {v}, a little heavy.",
                  asks="How heavy is {it}?|What does {it} weigh?|What was {its} weight at the last check?",
                  again="And how heavy?|What does that one weigh?",
                  says="{It} weighed {v}.|{v} at the last check."),
            Topic("food per day", "measure", "g", between(40, 600, 10), "the daily amount of food",
                  tells="{It} gets {v} of dry food a day.|Feed {it} {v} a day, split into two meals.|Daily ration for {it}: {v}.",
                  asks="How much food does {it} get a day?|How much do I feed {it} each day?|What's {its} daily ration?",
                  again="And how much food a day?|How much does that one eat each day?",
                  says="{It} gets {v} a day.|{v} of food a day."),
            Topic("insurance", "money", "", cents(8, 60, 50), "the monthly insurance",
                  tells="Insurance for {it} is {v} a month.|{It} is insured for {v} a month.|Pet cover, {it}: {v} monthly.",
                  asks="How much is the insurance for {it}?|What do I pay each month to insure {it}?|What does {its} pet cover cost?",
                  again="And the insurance?|What does the cover cost a month?",
                  says="Insurance for {it} is {v} a month.|{v} a month.", sums={"each": "month"}),
            Topic("treats", "yes", "", one_of(True, False), "a note on treats",
                  tells=("{It} may have treats.|Treats are fine for {it}, in moderation.",
                         "No treats for {it}, by order of the vet.|{It} is on a diet: no treats at all."),
                  asks="Is {it} allowed treats?|Can I give {it} a treat?|May {it} have treats?",
                  again="And can that one have treats?|Are treats allowed?",
                  says=("Yes, {it} may have treats.|Yes, in moderation.", "No, no treats for {it}.|No, {it} is on a diet.")),
        ],
        asides=["The vet's number is on the fridge.", "Flea treatment is in the bathroom cabinet."],
        sign=rng.choice(["$", "€", "£"]))


@world
def house_plants(rng):
    plants = ["fiddle-leaf fig", "spider plant", "rubber plant", "peace lily", "jade plant", "maidenhair fern",
              "string of pearls", "Swiss cheese plant", "snake plant", "parlour palm", "lemon tree", "begonia"]
    return World(
        docs="my plant <notes|care sheet|list>|the house plant <notes|list>|<my|the> watering <chart|notes>",
        title="Plant care",
        items=[f"the {p}" for p in rng.sample(plants, rng.randint(3, 5))],
        topics=[
            Topic("watering", "span", "day", between(3, 30), "the watering interval",
                  tells="Water {it} every {v}.|{It} gets a drink once every {v}.|{It} is watered at intervals of {v}, "
                        "less in winter.",
                  asks="How often does {it} need water?|How often do I water {it}?|How many days between waterings for {it}?|"
                       "When does {it} get watered?",
                  again="And how often does it need water?|How often do I water that one?",
                  says="Water {it} every {v}.|Every {v}.|{It} gets water once every {v}.",
                  sums={"start": "I watered {it}", "end": "it needs water again"}),
            Topic("spot", "text", "", one_of("on the bathroom shelf", "by the north window", "on top of the bookcase",
                                            "in the hall by the coats", "on the kitchen sill", "beside the piano",
                                            "on the landing", "in the bedroom corner", "on the desk in the study",
                                            "under the skylight", "on the stairs", "by the back door",
                                            "on the dining table", "in the conservatory", "on the radiator shelf"),
                  "the spot",
                  tells="{It} lives {v}.|Keep {it} {v}; it sulks anywhere else.|{It} stands {v}.",
                  asks="Where does {it} go?|Where should {it} stand?|Where do I keep {it}?|Which spot is {it} happiest in?",
                  again="And where does it stand?|Where should that one go?",
                  says="{It} stands {v}.|Keep it {v}.|{It} lives {v}."),
            Topic("last repotting", "date", "", a_day(2021, 2026), "the date of the last repotting",
                  tells="Repotted {it} on {v}.|{It} last got a new pot on {v}.|{It} was moved to fresh compost on {v}.",
                  asks="When did I last repot {it}?|When was {it} last repotted?|When did {it} last get a new pot?",
                  again="And when was it last repotted?|When did it get a new pot?",
                  says="{It} was repotted on {v}.|On {v}.|You last repotted it on {v}."),
            Topic("height", "measure", "cm", between(12, 180), "the height",
                  tells="{It} is {v} tall, pot included.|Measured {it} today: {v} from the soil to the top leaf.|"
                        "{It} has reached {v}.",
                  asks="How tall is {it}?|How big has {it} got?|What height is {it} now?",
                  again="And how tall is it?|How big has it got?",
                  says="{It} is {v} tall.|It has reached {v}.|{v}."),
            Topic("feeding", "yes", "", one_of(True, False), "a note on feeding",
                  tells=("Feed {it} once a month in summer.|{It} gets liquid feed in the growing season.",
                         "Do not feed {it}.|{It} gets no plant food at all."),
                  asks="Does {it} need feeding?|Should {it} get any plant food?|Do I feed {it}?",
                  again="And do I feed it?|Does that one get plant food?",
                  says=("Yes, {it} gets plant food in summer.|Yes, feed it in the growing season.",
                        "No, {it} gets no plant food.|No, don't feed it.")),
            Topic("given by", "name", "", someone, "the name of the giver",
                  tells="{It} was a present from {v}.|Cutting of {it} from {v}.|{It} came from {v} when they moved.",
                  asks="Who gave me {it}?|Where did {it} come from?|Who was {it} a present from?",
                  again="And who gave me that one?|Where did it come from?",
                  says="{It} came from {v}.|It was a present from {v}.|From {v}."),
        ],
        asides=["Use rain water if there is some.", "Turn the pots a little each week.", "Wipe dust off the big leaves."])


@world
def paint_colours(rng):
    rooms = ["hallway", "box room", "front room", "kitchen", "landing", "back bedroom", "bathroom", "study", "attic room",
             "porch", "utility room", "nursery"]
    shades = ["Harbor Mist", "Quiet Fern", "Old Linen", "Pebble Grey", "Sea Salt", "Clay Pot", "Morning Oat", "Dusk Blue",
              "Hay Bale", "Smoked Pearl", "Chalk Path", "Moss Bank", "Wren Brown", "Pale Rush", "Tidewater", "Ash Bud"]
    return World(
        docs="the decorating <notes|list|folder>|my paint <notes|list|records>|the <house|paint> folder",
        title="Paint and decorating",
        items=[f"the {r}" for r in rng.sample(rooms, rng.randint(3, 5))],
        topics=[
            Topic("wall colour", "name", "", one_of(*shades), "the wall colour",
                  tells="Walls of {it}: {v}.|{It} is painted in {v}.|We went with {v} for {it}.",
                  asks="What colour are the walls in {it}?|Which paint did we use in {it}?|What's the name of the colour in {it}?",
                  again="And what colour are the walls?|Which paint went on there?",
                  says="{It} is painted in {v}.|The walls are {v}.|It's {v}."),
            Topic("finish", "text", "", one_of("matt emulsion", "eggshell", "soft sheen", "chalky flat", "satin",
                                              "high gloss", "kitchen and bath matt", "mineral matt", "silk emulsion",
                                              "washable flat", "scuff-proof matt", "lime wash", "clay paint",
                                              "oil-based eggshell", "water-based satin"), "the kind of finish",
                  tells="The paint in {it} is {v}.|{It} was done in {v}.|Finish used in {it}: {v}.",
                  asks="What finish is the paint in {it}?|What sort of finish did we use in {it}?|What kind of paint went on the walls of {it}?",
                  again="And which finish?|What kind of paint was it?",
                  says="{It} was done in {v}.|The finish is {v}.|It's {v}."),
            Topic("paint used", "measure", "litres", between(2, 20), "the amount of paint",
                  tells="Two coats in {it} took {v} of paint.|{It} used {v} in all.|Bought {v} for {it}, none left over.",
                  asks="How much paint did {it} take?|How many litres went on {it}?|How much paint will I need for {it} again?",
                  again="And how much paint did it take?|How many litres?",
                  says="{It} took {v}.|{v} of paint.|It used {v} in all."),
            Topic("tin price", "money", "", cents(14, 70, 50), "the price of a tin",
                  tells="Each tin for {it} was {v}.|{It} took paint at {v} a tin.|The colour for {it} costs {v} a tin.|Paint for {it}: {v} per tin.",
                  asks="How much is a tin of the paint for {it}?|What did the paint for {it} cost per tin?|"
                       "What does one tin for {it} cost?",
                  again="And what does a tin cost?|How much per tin?",
                  says="A tin is {v}.|The paint for {it} is {v} a tin.|{v} a tin.", sums={"each": "tin"}),
            Topic("last painted", "date", "", a_day(2016, 2026), "the date of the last painting",
                  tells="{It} was last painted on {v}.|Finished {it} on {v}.|{It} got its fresh coat on {v}.",
                  asks="When was {it} last painted?|When did we last do {it}?|On what date was {it} painted last?",
                  again="And when was it last painted?|When did we do that one?",
                  says="{It} was last painted on {v}.|On {v}.|You finished it on {v}."),
            Topic("ceiling", "yes", "", one_of(True, False), "a note on the ceiling",
                  tells=("The ceiling of {it} was done as well.|{It} got a new ceiling coat too.",
                         "The ceiling in {it} was left as it was.|{It} still has the old ceiling paint."),
                  asks="Did we paint the ceiling in {it} too?|Was the ceiling of {it} done?|Has {it} got a freshly painted ceiling?",
                  again="And the ceiling?|Was the ceiling done too?",
                  says=("Yes, the ceiling in {it} was done too.|Yes, it got a ceiling coat.",
                        "No, the ceiling in {it} was left.|No, it still has the old ceiling paint.")),
        ],
        asides=["Leftover tins are under the stairs.", "Brushes soak in the shed.", "Test a patch first."],
        sign=rng.choice(["$", "€", "£"]))


@world
def books_lent(rng):
    adj = ["Salt", "Glass", "Winter", "Paper", "Quiet", "Copper", "Hollow", "Silver", "Narrow", "Amber", "Last", "Long"]
    noun = ["Road", "Orchard", "Harbour", "Lantern", "Garden", "Kingdom", "Letter", "Island", "River", "Summer", "Bridge",
            "Tower"]
    titles = list(dict.fromkeys(f"The {a} {n}" for a, n in zip(rng.sample(adj, 6), rng.sample(noun, 6))))
    return World(
        docs="my <book|lending> list|the list of <books I lent out|lent books>|my <reading|book> notebook",
        title="Books lent out",
        items=titles[:rng.randint(3, 5)],
        topics=[
            Topic("borrower", "name", "", someone, "the borrower",
                  tells="Lent {it} to {v}.|{v} borrowed {it}.|{It} is with {v} at the moment.",
                  asks="Who has {it}?|Who did I lend {it} to?|Who borrowed {it}?|Where has {it} gone?",
                  again="And who has that one?|Who borrowed it?",
                  says="{v} has {it}.|You lent it to {v}.|{It} is with {v}."),
            Topic("date lent", "date", "", a_day(2023, 2026), "the date of the loan",
                  tells="{It} went out on {v}.|Handed {it} over on {v}.|{It} has been out since {v}.",
                  asks="When did I lend out {it}?|Since when has {it} been gone?|On what day did {it} go out?",
                  again="And when did it go out?|When did I lend that one?",
                  says="{It} went out on {v}.|On {v}.|It has been out since {v}."),
            Topic("loan period", "span", "week", between(1, 16), "the loan period",
                  tells="Agreed to have {it} back within {v}.|{It} is on loan for {v}.|Said {v} for {it}, no longer.",
                  asks="How long was {it} lent for?|For how many weeks did I lend {it}?|How long can they keep {it}?",
                  again="And for how long?|How long can they keep it?|For how many weeks?",
                  says="{It} was lent for {v}.|For {v}.|They can keep it {v}.",
                  sums={"start": "I lent out {it}", "end": "it should come back"}),
            Topic("pages", "count", "page", between(120, 900, 2), "the number of pages",
                  tells="{It} runs to {v}.|{It} has {v}.|{It} is a long one at {v}.",
                  asks="How many pages is {it}?|How many pages has {it} got?|How thick a book is {it}?",
                  again="And how many pages?|How thick is it?",
                  says="{It} has {v}.|{v}.|It runs to {v}."),
            Topic("price paid", "money", "", cents(4, 45, 50), "the price you paid",
                  tells="Paid {v} for {it}.|{It} cost {v} new.|{It} was bought for {v}.",
                  asks="What did I pay for {it}?|How much did {it} cost?|What was {it} bought for?",
                  again="And what did I pay?|How much did it cost?",
                  says="You paid {v} for {it}.|{It} cost {v}.|{v}."),
            Topic("signed", "yes", "", one_of(True, False), "a note on a signature",
                  tells=("{It} is signed by the author, so I want it back.|{It} carries the author's signature.",
                         "{It} is not signed.|{It} is an ordinary unsigned copy."),
                  asks="Is {it} signed?|Did the author sign {it}?|Is {it} a signed copy?",
                  again="And is it signed?|Is that one signed?",
                  says=("Yes, {it} is signed by the author.|Yes, it's signed.", "No, {it} isn't signed.|No, it's an unsigned copy.")),
        ],
        asides=["Write names in the front cover.", "Ask before lending the cookbooks."],
        sign=rng.choice(["$", "€", "£"]))


@world
def family_birthdays(rng):
    return World(
        docs="the birthday <book|list|calendar>|my <family|address> book|the family <list|notebook>",
        title="Family birthdays and addresses",
        items=full_names(rng, rng.randint(3, 5)),
        pronoun="",
        topics=[
            Topic("birthday", "date", "", a_day(1940, 2020), "the birthday",
                  tells="{It}, born {v}.|{Its} birthday: {v}.|{It} was born on {v}.",
                  asks="When is {its} birthday?|When was {it} born?|What's {its} date of birth?",
                  again="And the birthday?|When was that one born?",
                  says="{It} was born on {v}.|{Its} birthday is {v}.|{v}."),
            Topic("town", "name", "", lambda r: places(r, 1)[0], "the town",
                  tells="{It} lives in {v} now.|{It} moved to {v}.|Cards for {it} go to {v}.",
                  asks="Where does {it} live?|Which town is {it} in?|Where do I send cards for {it}?",
                  again="And where does that one live?|Which town?",
                  says="{It} lives in {v}.|In {v}.|Cards go to {v}."),
            Topic("gift budget", "money", "", cents(10, 120, 500), "the gift budget",
                  tells="Spend about {v} on a present for {it}.|Gift for {it}: up to {v}.|{It} gets a present of about {v}.",
                  asks="How much do I spend on a present for {it}?|What's the gift budget for {it}?|"
                       "How much should a present for {it} cost?",
                  again="And how much for the present?|What's the budget?",
                  says="About {v}.|Spend up to {v} on {it}.|The budget for {it} is {v}."),
            Topic("favourite", "text", "", one_of("dark chocolate", "yellow tulips", "anything with lavender",
                                                 "crossword books", "green tea", "warm socks", "jigsaw puzzles",
                                                 "salted caramel", "bird books", "garden gloves", "ginger biscuits",
                                                 "maps", "board games", "scented candles", "marmalade"), "a present idea",
                  tells="{It} loves {v}.|Present ideas for {it}: {v}.|{It} is always happy with {v}.",
                  asks="What does {it} like as a present?|What should I get {it}?|What's a good present for {it}?",
                  again="And what does that one like?|What should I get them?",
                  says="{It} loves {v}.|{It} would like {v}, as always.|Get {it} {v}."),
            Topic("distance", "measure", "km", between(3, 600), "the distance",
                  tells="{It} lives {v} away.|{Its} house is {v} by car.|The drive to {its} house is {v}.",
                  asks="How far away does {it} live?|How far is it to {its} house?|How long a drive is it to {its} place?",
                  again="And how far away?|How far is the drive?",
                  says="{It} lives {v} away.|It's {v} by car.|About {v}."),
            Topic("surprise", "yes", "", one_of(True, False), "a note on surprises",
                  tells=("{It} likes a surprise party.|Surprises are welcome with {it}.",
                         "{It} hates surprises, so tell them first.|No surprise parties for {it}."),
                  asks="Does {it} like surprises?|Can I plan a surprise party for {it}?|Would {it} want a surprise?",
                  again="And does that one like surprises?|A surprise party, yes or no?",
                  says=("Yes, {it} likes surprises.|Yes, a surprise is welcome.",
                        "No, {it} doesn't like surprises.|No, tell them first.")),
        ],
        asides=["Post cards a week ahead.", "Ask the children to sign the cards too."],
        sign=rng.choice(["$", "€", "£"]))


@world
def board_games(rng):
    kinds = ["Crossing", "Market", "Lantern", "Harvest", "Voyage", "Keep", "Railway", "Frontier", "Lighthouse", "Ferry"]
    return World(
        docs="the game <notes|rules sheet|cupboard list>|my board game <notes|rules summaries>|the <games|rules> folder",
        title="Board game rules",
        items=[f"{p} {k}" for p, k in zip(places(rng, 5), rng.sample(kinds, rng.randint(3, 5)))],
        topics=[
            Topic("players", "count", "player", between(2, 9), "the number of players",
                  tells="{It} is for up to {v}.|{It} takes at most {v}.|At most {v} play {it} at one table.",
                  asks="How many people can play {it}?|How many players does {it} take?|What's the most players for {it}?",
                  again="And how many can play?|How many players?",
                  says="Up to {v}.|{It} takes {v} at most.|{It} is for up to {v}.", sums={"fits": "player", "lots": "copy"}),
            Topic("playing time", "span", "minute", between(20, 180, 5), "the playing time",
                  tells="A game of {it} lasts about {v}.|{It} runs {v} from setup to score.|Plan {v} for {it}.",
                  asks="How long does a game of {it} take?|How long does {it} last?|How much time do we need for {it}?",
                  again="And how long does a game take?|How much time for that one?",
                  says="A game lasts about {v}.|{It} takes {v}.|About {v}.",
                  sums={"begin": "we start a game of {it}", "done": "the game is over"}),
            Topic("cards", "count", "card", between(30, 220), "the number of cards",
                  tells="{It} comes with {v}.|The box of {it} holds {v}.|Counted {v} in {it}, all there.",
                  asks="How many cards are in {it}?|How many cards does {it} come with?|What's the card count for {it}?",
                  again="And how many cards?|How many cards come with it?",
                  says="{It} has {v}.|{v}.|There are {v} in the box."),
            Topic("winning score", "count", "point", between(8, 120), "the winning score",
                  tells="{It} is won by the first player to reach {v}.|{It} ends when someone reaches {v}.|Play {it} to {v}.",
                  asks="How many points do you need to win {it}?|What score wins {it}?|When does {it} end?",
                  again="And how many points to win?|What score wins?",
                  says="The first to {v} wins.|{v}.|{It} ends at {v}."),
            Topic("taught by", "name", "", someone, "the person who taught us",
                  tells="{It} was taught to us by {v}.|Learnt {it} from {v} at the cabin.|For the rules of {it}, ask {v}.",
                  asks="Who taught us {it}?|Who knows the rules of {it} best?|Who do I ask about {it}?",
                  again="And who taught us that one?|Who knows the rules?",
                  says="{v} taught you {it}.|Ask {v}.|{v} did."),
            Topic("expansion", "yes", "", one_of(True, False), "a note on an expansion",
                  tells=("We have the expansion for {it}.|The expansion box for {it} is under the main box.",
                         "We don't have an expansion for {it}.|{It} is just the base game."),
                  asks="Do we have the expansion for {it}?|Is there an expansion with {it}?|Did we ever get the expansion for {it}?",
                  again="And the expansion?|Do we have the expansion for that one?",
                  says=("Yes, you have the expansion for {it}.|Yes, it's under the main box.",
                        "No, there's no expansion for {it}.|No, just the base game.")),
        ],
        asides=["Put the dice back in the bag.", "Sleeves are in the drawer.", "Count the pieces after each game."],
        sign=rng.choice(["$", "€", "£"]))


@world
def insurance_policies(rng):
    kinds = ["home contents", "buildings", "bicycle", "caravan", "gadget", "boat", "travel", "garden shed", "piano",
             "jewellery"]
    return World(
        docs="the insurance <folder|papers|documents>|my <insurance|policy> papers|<our|the> policy schedules",
        title="Insurance policies",
        items=[f"the {k} policy" for k in rng.sample(kinds, rng.randint(3, 5))],
        topics=[
            Topic("premium", "money", "", cents(40, 900, 100), "the yearly premium",
                  tells="The annual premium for {it} is {v}.|{It} costs {v} a year.|Premium due on {it}: {v} per year.",
                  asks="What do I pay a year for {it}?|How much is the premium on {it}?|What does {it} cost each year?",
                  again="And the premium?|What does it cost a year?",
                  says="{It} costs {v} a year.|The premium is {v} a year.|{v} a year."),
            Topic("excess", "money", "", one_of(*range(50, 1001, 25)), "the excess",
                  tells="An excess of {v} applies to each claim under {it}.|{It} carries a {v} excess.|"
                        "The policyholder pays the first {v} of any claim on {it}.",
                  asks="What's the excess on {it}?|How much of a claim on {it} do I pay myself?|What excess does {it} have?",
                  again="And the excess?|How much do I pay myself on a claim?",
                  says="The excess on {it} is {v}.|You pay the first {v}.|{v} per claim."),
            Topic("renewal date", "date", "", a_day(2026, 2027), "the renewal date",
                  tells="{It} renews on {v}.|Renewal of {it}: {v}.|{It} is due for renewal on {v}.",
                  asks="When does {it} renew?|When is {it} up for renewal?|What's the renewal date of {it}?",
                  again="And when does it renew?|When is it up for renewal?",
                  says="{It} renews on {v}.|On {v}.|The renewal date is {v}."),
            Topic("insurer", "name", "", lambda r: f"{places(r, 1)[0]} {r.choice(['Mutual', 'Assurance', 'Insurance'])}",
                  "the insurer",
                  tells="{It} is held with {v}.|Insurer for {it}: {v}.|{v} provides {it}.",
                  asks="Who is {it} with?|Which company provides {it}?|Who's the insurer for {it}?",
                  again="And who is that one with?|Which company is it?",
                  says="{It} is with {v}.|It's {v}.|{v} provides it."),
            Topic("no-claims discount", "percent", "", between(5, 65, 5), "the no-claims discount",
                  tells="A no-claims discount of {v} is applied to {it}.|{It} gets {v} off for no claims.|"
                        "No-claims discount on {it}: {v}.",
                  asks="What no-claims discount does {it} have?|How much off do I get on {it} for not claiming?|"
                       "What's the no-claims discount on {it}?",
                  again="And the no-claims discount?|How much off for no claims?",
                  says="{It} has a no-claims discount of {v}.|{v} off.|You get {v} off for no claims.", sums={"of": "the full premium"}),
            Topic("accidental damage", "yes", "", one_of(True, False), "a note on accidental damage",
                  tells=("{It} includes accidental damage.|Accidental damage is covered under {it}.",
                         "{It} excludes accidental damage.|Accidental damage is not covered by {it}."),
                  asks="Does {it} cover accidental damage?|Am I covered for accidental damage under {it}?|"
                       "Is accidental damage included in {it}?",
                  again="And accidental damage?|Does it cover accidental damage?",
                  says=("Yes, {it} covers accidental damage.|Yes, accidental damage is included.",
                        "No, {it} doesn't cover accidental damage.|No, accidental damage is excluded.")),
        ],
        asides=["Keep receipts for anything over the single item limit.", "Report a claim as soon as you can.",
                "This schedule forms part of the policy."],
        sign=rng.choice(["$", "€", "£"]))


@world
def subscriptions(rng):
    heads = ["Juniper", "Puffin", "Lantern", "Bluebell", "Otterly", "Fernway", "Mapleleaf", "Moorland", "Hearth", "Skylark"]
    kinds = ["streaming plan", "music plan", "e-reader plan", "news app", "photo storage", "language course", "podcast app",
             "audiobook club", "puzzle app", "fitness app"]
    return World(
        docs="my subscription <list|spreadsheet|notes>|the list of <subscriptions|direct debits>|my <monthly|household> bills",
        title="Subscriptions",
        items=[f"the {h} {k}" for h, k in zip(rng.sample(heads, 5), rng.sample(kinds, rng.randint(3, 5)))],
        topics=[
            Topic("monthly fee", "money", "", cents(2, 40, 1), "the monthly fee",
                  tells="{It} goes out at {v} a month by direct debit.|{It} takes {v} every month.|Monthly charge for {it}, {v}.",
                  asks="How much is {it} a month?|What does {it} charge each month?|What am I paying for {it}?",
                  again="And how much a month?|What does it charge?",
                  says="{It} is {v} a month.|{v} a month.|You pay {v} each month.", sums={"each": "month"}),
            Topic("next payment", "date", "", a_day(2026, 2027), "the next payment date",
                  tells="Next payment for {it} on {v}.|{It} is charged next on {v}.|{It} will take its next payment on {v}.",
                  asks="When is {it} charged next?|When does {it} take the next payment?|When's the next payment for {it}?",
                  again="And when is it charged next?|When's the next payment?",
                  says="{It} is charged next on {v}.|On {v}.|The next payment is on {v}."),
            Topic("notice", "span", "day", between(1, 60), "the notice to cancel",
                  tells="{It} can be cancelled with {v} of notice.|To end {it}, give {v} of notice.|"
                        "Cancelling {it} needs {v} of notice.",
                  asks="How much notice do I need to cancel {it}?|How far ahead must I cancel {it}?|"
                       "How long is the notice period for {it}?",
                  again="And how much notice to cancel?|How far ahead must I cancel it?",
                  says="You need {v} of notice to cancel {it}.|{v} of notice.|Give {v} of notice.",
                  sums={"start": "I cancel {it}", "end": "it stops"}),
            Topic("devices", "count", "device", between(2, 10), "the number of devices",
                  tells="{It} works on up to {v} at once.|{It} allows {v} at a time.|Up to {v} may use {it} together.",
                  asks="How many devices can use {it}?|On how many devices does {it} work at once?|"
                       "How many of our devices can share {it}?",
                  again="And how many devices?|How many at once?",
                  says="{It} works on up to {v}.|Up to {v} at once.|{v} at a time.", sums={"fits": "device", "lots": "account"}),
            Topic("account holder", "name", "", someone, "the account holder",
                  tells="{It} is in the name of {v}.|Account holder for {it}: {v}.|{v} pays for {it} on their card.",
                  asks="Whose name is {it} in?|Who holds the account for {it}?|Who pays for {it}?",
                  again="And whose name is it in?|Who pays for that one?",
                  says="{It} is in the name of {v}.|{v} holds it.|It's on {v}'s card."),
            Topic("annual option", "yes", "", one_of(True, False), "a note on a yearly plan",
                  tells=("{It} can also be paid yearly, at a discount.|A yearly plan exists for {it}.",
                         "{It} is monthly only.|There is no yearly plan for {it}."),
                  asks="Can I pay for {it} by the year?|Is there a yearly plan for {it}?|Does {it} have an annual option?",
                  again="And can I pay yearly?|Is there a yearly plan?",
                  says=("Yes, {it} can be paid yearly.|Yes, there's a yearly plan.",
                        "No, {it} is monthly only.|No, there's no yearly plan.")),
        ],
        asides=["Check the list each January.", "Cancel anything nobody has used for three months."],
        sign=rng.choice(["$", "€", "£"]))


@world
def home_inventory(rng):
    things = ["oak sideboard", "chest of drawers", "sofa bed", "chest freezer", "rocking chair", "hall mirror", "writing desk",
              "wool rug", "dining table", "glass cabinet", "wardrobe", "bookcase", "standing clock", "piano stool"]
    return World(
        docs="the home inventory|my <household|contents> list|the inventory <spreadsheet|for the insurance>",
        title="Home inventory",
        items=[f"the {t}" for t in rng.sample(things, rng.randint(3, 5))],
        topics=[
            Topic("price", "money", "", cents(30, 2400, 500), "the price paid",
                  tells="{It} was bought new for {v}.|We paid {v} for {it}.|{It} cost {v}, delivery included.",
                  asks="What did we pay for {it}?|How much did {it} cost?|What was {it} bought for?",
                  again="And what did it cost?|What did we pay for it?",
                  says="You paid {v} for {it}.|{It} cost {v}.|{v}."),
            Topic("bought on", "date", "", a_day(2008, 2026), "the date of purchase",
                  tells="{It} was bought on {v}.|Purchase date of {it}: {v}.|{It} arrived on {v}.",
                  asks="When did we buy {it}?|When was {it} bought?|How old is {it}? When did we get it?",
                  again="And when did we buy it?|When was it bought?",
                  says="{It} was bought on {v}.|On {v}.|You got it on {v}."),
            Topic("shop", "name", "", lambda r: f"{places(r, 1)[0]} {r.choice(['Furniture', 'Interiors', 'Home', 'Antiques'])}",
                  "the shop",
                  tells="{It} came from {v}.|Bought {it} at {v}.|Seller of {it}: {v}.",
                  asks="Where did we buy {it}?|Which shop sold us {it}?|Where's {it} from?",
                  again="And where did it come from?|Which shop?",
                  says="{It} came from {v}.|From {v}.|You bought it at {v}."),
            Topic("width", "measure", "cm", between(30, 260), "the width",
                  tells="{It} is {v} wide.|Width of {it}: {v}.|{It} measures {v} across.",
                  asks="How wide is {it}?|What's the width of {it}?|How much wall does {it} take up?",
                  again="And how wide is it?|What's its width?",
                  says="{It} is {v} wide.|{v} across.|It measures {v}."),
            Topic("room", "text", "", one_of("in the front room", "in the hall", "in the spare room", "on the landing",
                                            "in the dining room", "in the study", "in the main bedroom", "in the garage",
                                            "in the cellar", "in the kitchen", "in the attic", "in the back bedroom",
                                            "in the conservatory", "in the nursery", "in the sun room"), "the room",
                  tells="{It} is {v}.|{It} stands {v}.|Location of {it}: {v}.",
                  asks="Where is {it}?|Which room is {it} in?|Where did we put {it}?",
                  again="And where is it?|Which room is it in?",
                  says="{It} is {v}.|It stands {v}.|{It} is {v} now."),
            Topic("receipt", "yes", "", one_of(True, False), "a note on the receipt",
                  tells=("The receipt for {it} is kept.|Receipt for {it} filed in the blue folder.", "No receipt for {it}.|The receipt for {it} is lost."),
                  asks="Do we still have the receipt for {it}?|Is there a receipt for {it}?|Did we keep the receipt for {it}?",
                  again="And the receipt?|Do we have the receipt for that one?",
                  says=("Yes, the receipt for {it} is kept.|Yes, it's filed.", "No, there's no receipt for {it}.|No, it's lost.")),
        ],
        asides=["Photos of each item are in the cloud folder.", "Update the list after a big purchase."],
        sign=rng.choice(["$", "€", "£"]))


@world
def bike_logbook(rng):
    kinds = ["road bike", "gravel bike", "cargo bike", "folding bike", "tandem", "town bike", "mountain bike",
             "touring bike", "electric bike", "single-speed"]
    return World(
        docs="the bike <logbook|log|notebook>|my cycling <log|notes>|the <garage|bike> logbook", title="Bike logbook",
        items=[f"the {k}" for k in rng.sample(kinds, rng.randint(3, 5))],
        topics=[
            Topic("frame size", "measure", "cm", between(44, 64), "the frame size",
                  tells="{It} has a {v} frame.|Frame of {it}: {v}, measured seat tube.|{It} is built on a {v} frame.",
                  asks="What size is the frame of {it}?|How big is {its} frame?|What frame size is {it}?",
                  again="And the frame size?|How big is its frame?",
                  says="{It} has a {v} frame.|The frame is {v}.|{v}."),
            Topic("distance", "measure", "km", between(150, 24000, 10), "the distance ridden",
                  tells="Odometer on {it} reads {v}.|{It} has done {v} since new.|Total so far for {it}: {v}.",
                  asks="How far has {it} been ridden?|How many km are on {it}?|What does the counter on {it} say?",
                  again="And how far has it gone?|How many km on that one?",
                  says="{It} has done {v}.|The counter says {v}.|{v} so far."),
            Topic("last service", "date", "", a_day(2023, 2026), "the date of the last service",
                  tells="{It} was last serviced on {v}.|Service done on {it}, {v}: brakes and gears.|"
                        "{It} went to the workshop on {v}.",
                  asks="When was {it} last serviced?|When did {it} last go to the workshop?|When did {it} have its last service?",
                  again="And the last service?|When did it last go in?",
                  says="{It} was last serviced on {v}.|On {v}.|Its last service was on {v}."),
            Topic("price", "money", "", cents(90, 4200, 1000), "the price paid",
                  tells="{It} cost {v} new.|Paid {v} for {it}, lights included.|{It} was bought for {v}.",
                  asks="How much did {it} cost?|What did I pay for {it}?|What was {it} bought for?",
                  again="And what did it cost?|What did I pay for it?",
                  says="{It} cost {v}.|You paid {v}.|{v}."),
            Topic("shop", "name", "", lambda r: f"{r.choice(['Spoke', 'Chainring', 'Freewheel', 'Pedal', 'Saddle'])} "
                                                f"& {r.choice(['Sons', 'Co', 'Daughters'])} of {places(r, 1)[0]}",
                  "the shop",
                  tells="{It} came from {v}.|Bought {it} from {v}; they do the repairs too.|Shop for {it}: {v}.",
                  asks="Where did I buy {it}?|Which shop sold me {it}?|Where does {it} go for repairs?",
                  again="And where's it from?|Which shop?",
                  says="{It} came from {v}.|From {v}.|{v} sold it."),
            Topic("dynamo", "yes", "", one_of(True, False), "a note on the lights",
                  tells=("{It} has dynamo lights.|Lights on {it} run off the hub dynamo.",
                         "{It} has no dynamo; use the clip-on lights.|No fixed lights on {it}."),
                  asks="Does {it} have dynamo lights?|Has {it} got lights built in?|Are there fixed lights on {it}?",
                  again="And does it have lights?|Has that one got a dynamo?",
                  says=("Yes, {it} has dynamo lights.|Yes, they run off the hub.",
                        "No, {it} has no fixed lights.|No, use the clip-on lights.")),
        ],
        asides=["Oil the chain after rain.", "The pump lives on the hook by the door.", "Spare tubes are in the red box."],
        sign=rng.choice(["$", "€", "£"]))


@world
def knitting_patterns(rng):
    names = ["Larkspur", "Thistle", "Heronsgate", "Fogbank", "Nettle", "Gorse", "Saltmarsh", "Rowan", "Kittiwake",
             "Bracken", "Sloe", "Elderflower"]
    garments = ["cardigan", "jumper", "hat", "shawl", "scarf", "tea cosy", "cushion cover", "cowl", "waistcoat", "blanket"]
    return World(
        docs="my knitting <patterns|folder|notebook>|the pattern <folder|box|binder>|my <yarn|knitting> notes",
        title="Knitting patterns",
        items=[f"the {n} {g}" for n, g in zip(rng.sample(names, 5), rng.sample(garments, rng.randint(3, 5)))],
        topics=[
            Topic("yarn weight", "measure", "g", between(50, 1200, 25), "the amount of yarn",
                  tells="{It} takes {v} of yarn in the medium size.|You will need {v} of yarn for {it}.|"
                        "Yarn for {it}: {v} in total.",
                  asks="How much yarn does {it} need?|How many grams of yarn go into {it}?|How much wool do I buy for {it}?",
                  again="And how much yarn?|How many grams does it take?",
                  says="{It} takes {v} of yarn.|{v} in total.|You need {v}."),
            Topic("stitches", "count", "stitch", between(24, 360, 2), "the number of stitches to cast on",
                  tells="Cast on {v} for {it}.|{It} starts with {v} on the needle.|{It} begins: cast on {v} and knit two rows.",
                  asks="How many stitches do I cast on for {it}?|How many stitches does {it} start with?|"
                       "What's the cast-on count for {it}?",
                  again="And how many stitches to cast on?|How many does it start with?",
                  says="Cast on {v}.|{It} starts with {v}.|{v} to begin with."),
            Topic("needles", "text", "", one_of("3 mm needles", "3.5 mm needles", "4 mm needles", "4.5 mm needles",
                                               "5 mm needles", "6 mm needles", "8 mm needles", "a 4 mm circular needle",
                                               "a 5 mm circular needle", "3.25 mm double-pointed needles",
                                               "10 mm needles", "2.75 mm needles", "a 6 mm circular needle",
                                               "7 mm needles", "12 mm needles"), "the needle size",
                  tells="{It} is knitted on {v}.|Work {it} on {v}.|The pattern for {it} asks for {v}.",
                  asks="What needles does {it} use?|Which needle size is {it} knitted on?|What size needles do I need for {it}?",
                  again="And which needles?|What size needles?",
                  says="{It} is knitted on {v}.|You need {v}.|Use {v}."),
            Topic("wool content", "percent", "", between(20, 95, 5), "the wool content",
                  tells="The yarn for {it} is {v} wool.|{It} calls for a yarn with {v} wool, the rest nylon.|"
                        "Wool content of the yarn for {it}: {v}.",
                  asks="How much wool is in the yarn for {it}?|What's the wool content of the yarn for {it}?|"
                       "How woolly is the yarn {it} calls for?",
                  again="And how much wool is in the yarn?|What's the wool content?",
                  says="The yarn is {v} wool.|{v} wool.|{It} calls for {v} wool."),
            Topic("ball price", "money", "", cents(2, 18, 5), "the price of a ball",
                  tells="The yarn for {it} costs {v} a ball.|Each ball of the yarn for {it} was {v}.|{It} is knitted in a yarn at {v} per ball.",
                  asks="How much is a ball of the yarn for {it}?|What does the yarn for {it} cost per ball?|"
                       "What did a ball of yarn for {it} cost?",
                  again="And how much is a ball?|What does a ball cost?",
                  says="{v} a ball.|A ball costs {v}.|The yarn for {it} is {v} a ball.", sums={"each": "ball"}),
            Topic("designer", "name", "", someone, "the designer",
                  tells="{It} is a pattern by {v}.|The pattern for {it} comes from {v}.|{v} wrote the pattern for {it}.",
                  asks="Who designed {it}?|Whose pattern is {it}?|Who wrote the pattern for {it}?",
                  again="And who designed it?|Whose pattern is that?",
                  says="{It} is by {v}.|{v} designed it.|It's a {v} pattern."),
        ],
        asides=["Knit a swatch first.", "Block everything before sewing up.", "Spare buttons are in the tin."],
        sign=rng.choice(["$", "€", "£"]))


@world
def instruments(rng):
    kinds = ["cello", "upright piano", "ukulele", "clarinet", "harp", "accordion", "violin", "bass guitar", "drum kit",
             "flute", "trumpet", "viola"]
    return World(
        docs="the music <folder|notebook>|our instrument <notes|records>|the <lesson|music> notes", title="Instruments",
        items=[f"the {k}" for k in rng.sample(kinds, rng.randint(3, 5))],
        topics=[
            Topic("last check", "date", "", a_day(2023, 2026), "the date of the last check",
                  tells="{It} was last tuned and checked on {v}.|Checked over {it} on {v}; all fine.|"
                        "The repairer saw {it} on {v}.",
                  asks="When was {it} last checked?|When did {it} last see the repairer?|When was {it} last tuned?",
                  again="And when was it last checked?|When did it last see the repairer?",
                  says="{It} was last checked on {v}.|On {v}.|The repairer saw it on {v}."),
            Topic("teacher", "name", "", someone, "the teacher",
                  tells="Lessons on {it} are with {v}.|{v} teaches {it}.|Teacher for {it}: {v}.",
                  asks="Who teaches {it}?|Who are the lessons for {it} with?|Who's the teacher for {it}?",
                  again="And who teaches that one?|Who's the teacher?",
                  says="{v} teaches {it}.|The lessons are with {v}.|That's {v}."),
            Topic("lesson time", "time", "", a_time(15, 20, 15), "the lesson time",
                  tells="The lesson for {it} starts at {v}.|{It} has its lesson at {v} on Thursdays.|The lesson on {it} begins at {v} sharp.",
                  asks="What time is the lesson for {it}?|When does the lesson on {it} start?|At what time is the lesson on {it}?",
                  again="And what time is the lesson?|When does it start?",
                  says="The lesson starts at {v}.|At {v}.|{It} has its lesson at {v}."),
            Topic("lesson length", "span", "minute", between(20, 90, 5), "the length of the lesson",
                  tells="A lesson on {it} lasts {v}.|Lessons for {it} run {v}.|{It} gets {v} a week of lesson time.",
                  asks="How long is a lesson on {it}?|How long do the lessons for {it} last?|How many minutes is the lesson for {it}?",
                  again="And how long is the lesson?|How many minutes?",
                  says="A lesson lasts {v}.|{v}.|The lessons run {v}.",
                  sums={"begin": "the lesson on {it} starts", "done": "it ends"}),
            Topic("value", "money", "", cents(80, 4000, 1000), "the insured value",
                  tells="{It} is insured at {v}.|Valuation of {it}: {v}.|{It} was valued at {v} for the insurance.",
                  asks="What is {it} worth?|What's the insured value of {it}?|How much is {it} insured for?",
                  again="And what is it worth?|How much is it insured for?",
                  says="{It} is insured at {v}.|It's worth {v}.|{v}."),
            Topic("rented", "yes", "", one_of(True, False), "a note on renting",
                  tells=("{It} is rented from the music school.|{It} is on hire and goes back in June.",
                         "{It} is ours; we bought it outright.|{It} is not rented."),
                  asks="Is {it} rented?|Do we rent {it}?|Is {it} on hire?",
                  again="And is that one rented?|Is it on hire?",
                  says=("Yes, {it} is rented.|Yes, it's on hire.", "No, {it} is yours.|No, you bought it outright.")),
        ],
        asides=["Keep the cases away from the radiator.", "Spare reeds and strings are in the top drawer.",
                "Practice comes before screen time."],
        sign=rng.choice(["$", "€", "£"]))


@world
def fitness_plan(rng):
    sessions = ["Monday run", "hill session", "canal walk", "long ride", "tempo run", "Saturday walk", "rowing session",
                "track session", "trail run", "evening ride", "recovery jog", "fell walk"]
    return World(
        docs="my training <plan|log|diary>|the fitness <plan|schedule>|my <exercise|workout> plan", title="Training plan",
        items=[f"the {x}" for x in rng.sample(sessions, rng.randint(3, 5))],
        topics=[
            Topic("distance", "measure", "km", tenths(2, 40), "the distance",
                  tells="{It} covers {v}.|Distance for {it}: {v}.|{It} is {v} this month, longer next month.",
                  asks="How far is {it}?|How long a distance is {it}?|What distance do I cover on {it}?",
                  again="And how far is it?|What distance?",
                  says="{It} is {v}.|{v}.|It covers {v}."),
            Topic("duration", "span", "minute", between(20, 180, 5), "the planned time",
                  tells="Allow {v} for {it}.|{It} should take {v}.|Plan {v} for {it}, warm-up included.",
                  asks="How long does {it} take?|How much time should I set aside for {it}?|How long is {it} meant to last?",
                  again="And how long does it take?|How much time for that one?",
                  says="{It} takes {v}.|Allow {v}.|About {v}.",
                  sums={"begin": "I start {it}", "done": "I'm done"}),
            Topic("start time", "time", "", a_time(5, 20, 15), "the start time",
                  tells="{It} starts at {v}.|Out the door at {v} for {it}.|{It} is set for {v}.",
                  asks="What time does {it} start?|When do I set off for {it}?|What time is {it}?",
                  again="And what time does it start?|When do I set off?",
                  says="{It} starts at {v}.|At {v}.|You set off at {v}."),
            Topic("effort", "percent", "", between(50, 95), "the effort level",
                  tells="Keep {it} at {v} of maximum heart rate.|{It} is done at {v} effort.|Target for {it}: {v} of max.",
                  asks="How hard should {it} be?|What effort is {it} at?|At what share of my maximum do I do {it}?",
                  again="And how hard should it be?|At what effort?",
                  says="{It} is at {v} of your maximum.|{v} effort.|Keep it at {v}."),
            Topic("partner", "name", "", someone, "the training partner",
                  tells="{It} is with {v}.|{v} joins me for {it}.|Partner for {it}: {v}.",
                  asks="Who do I do {it} with?|Who joins me for {it}?|Who's my partner for {it}?",
                  again="And who joins me for that one?|Who's the partner?",
                  says="{v} joins you for {it}.|With {v}.|{v} does it with you."),
            Topic("rest after", "yes", "", one_of(True, False), "a note on rest",
                  tells=("Rest the day after {it}.|{It} is followed by a rest day.",
                         "No rest day after {it}.|{It} is easy enough to train again the next day."),
                  asks="Do I rest the day after {it}?|Is there a rest day after {it}?|Does {it} need a rest day after it?",
                  again="And do I rest after it?|Is there a rest day after?",
                  says=("Yes, rest the day after {it}.|Yes, there's a rest day after it.",
                        "No, there's no rest day after {it}.|No, you can train again the next day.")),
        ],
        asides=["Drink water before and after.", "Stretch for ten minutes at the end.", "Skip a session if you feel ill."])


@world
def attic_boxes(rng):
    boxes = ["blue crate", "tea chest", "old suitcase", "hat box", "grey tub", "wooden trunk", "apple crate",
             "red holdall", "laundry basket", "toy chest", "camping trunk"]
    return World(
        docs="the attic <list|inventory|notes>|my list of <stored boxes|what's in the loft>|the <loft|storage> list",
        title="Attic and loft",
        items=[f"the {b}" for b in rng.sample(boxes, rng.randint(3, 5))],
        topics=[
            Topic("contents", "text", "", one_of("baby clothes", "the Christmas lights", "old school reports",
                                                "camping gear", "photo albums", "spare curtains", "winter boots",
                                                "toy trains", "letters from Gran", "the tent pegs and mallet",
                                                "wedding china", "board games we never play", "the ski jackets",
                                                "cassette tapes", "the paddling pool"), "the contents",
                  tells="{It} holds {v}.|Inside {it}: {v}.|{It} was filled with {v}.|Packed into {it}: {v}.",
                  asks="What's in {it}?|What did I put in {it}?|What does {it} hold?",
                  again="And what's in it?|What does that one hold?",
                  says="{It} holds {v}.|There's {v} in it.|It's got {v} in it."),
            Topic("spot", "text", "", one_of("behind the water tank", "under the eaves on the left", "by the hatch",
                                            "on the boards over the bathroom", "in the far corner", "next to the chimney",
                                            "on the top shelf", "under the skylight", "beside the old pram",
                                            "on top of the wardrobe box", "against the gable wall", "by the fan heater",
                                            "under the dust sheet", "near the loft ladder", "on the bottom shelf"),
                  "the place in the attic",
                  tells="{It} sits {v}.|{It} went {v}.|Find {it} {v}.",
                  asks="Where is {it}?|Where in the attic is {it}?|Where did I put {it}?|Where can I find {it}?",
                  again="And where is it?|Where did that one go?",
                  says="{It} is {v}.|It sits {v}.|Look {v}."),
            Topic("weight", "measure", "kg", tenths(1, 30), "the weight",
                  tells="{It} weighs {v}.|{It} came to {v} on the bathroom scale.|Full, {it} weighs {v}, so lift with care.",
                  asks="How heavy is {it}?|What does {it} weigh?|Can I lift {it}? What does it weigh?",
                  again="And how heavy is it?|What does that one weigh?",
                  says="{It} weighs {v}.|{v}.|It's {v}."),
            Topic("packed on", "date", "", a_day(2010, 2026), "the packing date",
                  tells="{It} was packed on {v}.|Taped up {it} on {v}.|{It} was closed up on {v}.",
                  asks="When did I pack {it}?|When was {it} packed?|When did {it} go up to the attic?",
                  again="And when was it packed?|When did I pack that one?",
                  says="{It} was packed on {v}.|On {v}.|You packed it on {v}."),
            Topic("fragile", "yes", "", one_of(True, False), "a note on breakables",
                  tells=("{It} is fragile; do not stack.|Glass in {it}: handle with care.",
                         "Nothing in {it} can break.|{It} can go under other boxes."),
                  asks="Is {it} fragile?|Is there anything breakable in {it}?|Could anything in {it} break?",
                  again="And is it fragile?|Could anything in it break?",
                  says=("Yes, {it} is fragile.|Yes, don't stack on it.", "No, nothing in {it} can break.|No, you can stack on it.")),
            Topic("packed by", "name", "", someone, "the name of the packer",
                  tells="{v} packed {it}.|{It} was filled by {v}.|Packer of {it}: {v}.",
                  asks="Who packed {it}?|Who filled {it}?|Who knows what went into {it}?",
                  again="And who packed that one?|Who filled it?",
                  says="{v} packed {it}.|{v} did.|{It} was packed by {v}."),
        ],
        asides=["Mind the gap between the boards.", "The light switch is on the left of the hatch."])


@world
def tea_notes(rng):
    kinds = ["oolong", "green tea", "black tea", "white tea", "rooibos", "smoked black tea", "jasmine tea", "chai blend",
             "mint blend", "breakfast blend"]
    return World(
        docs="my tea <notes|notebook|tasting notes>|the tea <list|notes>|<my|the> tasting notebook", title="Tea notes",
        items=[f"the {p} {k}" for p, k in zip(places(rng, 5), rng.sample(kinds, rng.randint(3, 5)))],
        topics=[
            Topic("steeping time", "span", "minute", between(1, 9), "the steeping time",
                  tells="Steep {it} for {v}, no longer.|{It} wants {v} in the pot.|Brew {it} {v}; after that it turns bitter.",
                  asks="How long do I steep {it}?|How long should {it} brew?|How many minutes does {it} need in the pot?",
                  again="And how long does it steep?|How many minutes in the pot?",
                  says="Steep {it} for {v}.|{v}, no longer.|It wants {v}.",
                  sums={"begin": "I pour the water on {it}", "done": "it is ready"}),
            Topic("water temperature", "count", "degree", between(70, 100), "the water temperature",
                  tells="Water for {it}: {v}, not boiling.|{It} likes water at {v}.|Brew {it} with water at {v}.",
                  asks="How hot should the water be for {it}?|What temperature of water does {it} take?|"
                       "At what temperature do I brew {it}?",
                  again="And how hot should the water be?|What temperature?",
                  says="Water at {v}.|{It} likes water at {v}.|Brew it at {v}."),
            Topic("leaf per cup", "measure", "g", tenths(1, 6), "the amount of leaf",
                  tells="Use {v} of leaf per cup of {it}.|{It} needs {v} a cup.|One cup of {it} takes {v} of leaf.",
                  asks="How much leaf goes in a cup of {it}?|How much {it} do I use per cup?|How many grams of {it} for one cup?",
                  again="And how much leaf per cup?|How many grams a cup?",
                  says="{v} a cup.|Use {v} of leaf per cup.|A cup of {it} takes {v}."),
            Topic("bag price", "money", "", cents(3, 28, 10), "the price of a bag",
                  tells="A 100 g bag of {it} costs {v}.|{It} sells at {v} the bag.|Paid {v} for a bag of {it}.",
                  asks="How much is a bag of {it}?|What does {it} cost a bag?|What did I pay for a bag of {it}?",
                  again="And how much is a bag?|What does a bag cost?",
                  says="A bag costs {v}.|{It} is {v} a bag.|{v} the bag.", sums={"each": "bag"}),
            Topic("shop", "name", "", lambda r: f"the {r.choice(['Teapot', 'Leaf', 'Kettle', 'Caddy', 'Steam'])} "
                                                f"{r.choice(['Room', 'House', 'Corner', 'Shop', 'Cellar'])} in {places(r, 1)[0]}",
                  "the shop",
                  tells="{It} is from {v}.|Bought {it} at {v}.|{v} stocks {it}.",
                  asks="Where do I buy {it}?|Which shop sells {it}?|Where did {it} come from?",
                  again="And where's it from?|Which shop sells it?",
                  says="{It} is from {v}.|From {v}.|{v} stocks it."),
            Topic("milk", "yes", "", one_of(True, False), "a note on milk",
                  tells=("{It} takes a splash of milk.|{It} is good with milk.", "{It} is best without milk.|No milk in {it}."),
                  asks="Does {it} take milk?|Should I put milk in {it}?|Is {it} good with milk?",
                  again="And milk?|Does it take milk?",
                  says=("Yes, {it} takes milk.|Yes, a splash of milk.", "No, {it} is best without milk.|No milk.")),
        ],
        asides=["Warm the pot first.", "Keep the tins out of the light.", "Second steeps are often the best."],
        sign=rng.choice(["$", "€", "£"]))


@world
def school_letters(rng):
    events = ["museum trip", "swimming gala", "sports day", "class photo", "forest school week", "summer concert",
              "science fair", "farm visit", "theatre outing", "book week parade", "beach clean", "castle trip"]
    return World(
        docs="the school letters|the letters from school|<the|our> school <folder|newsletters|notices>",
        title="Letters from school",
        items=[f"the {e}" for e in rng.sample(events, rng.randint(3, 5))],
        topics=[
            Topic("date", "date", "", a_day(2026, 2027), "the date",
                  tells="{It} takes place on {v}.|{It} will be held on {v}.|We are pleased to say that {it} will be on {v}.",
                  asks="When is {it}?|What day is {it} on?|On what date is {it}?",
                  again="And when is it?|What day is that on?",
                  says="{It} is on {v}.|On {v}.|It takes place on {v}."),
            Topic("meeting time", "time", "", a_time(7, 11, 5), "the time to arrive",
                  tells="Children should arrive for {it} at {v}.|On the day of {it}, please be at the gate by {v}.|"
                        "{It} begins with registration at {v}.",
                  asks="What time do the children have to be there for {it}?|When should we arrive for {it}?|"
                       "By what time do we have to be at school for {it}?",
                  again="And what time do they have to be there?|When should we arrive?",
                  says="Be there by {v}.|Children arrive at {v}.|Registration is at {v}."),
            Topic("cost", "money", "", cents(2, 45, 50), "the cost",
                  tells="The cost of {it} is {v} per child.|We ask for a contribution of {v} per child towards {it}.|"
                        "{It} costs {v} for each pupil.",
                  asks="How much does {it} cost?|What do we pay for {it}?|What's the contribution for {it}?",
                  again="And what does it cost?|How much do we pay?",
                  says="{It} costs {v} per child.|{v} for each child.|The contribution is {v}.", sums={"each": "child"}),
            Topic("places", "count", "place", between(12, 120, 2), "the number of places",
                  tells="There are {v} on {it}.|{It} is limited to {v}.|We can offer {v} for {it}.",
                  asks="How many places are there for {it}?|How many children can go on {it}?|Is {it} limited? How many places?",
                  again="And how many places?|How many children can go?",
                  says="There are {v}.|{It} has {v}.|{v} in all.", sums={"fits": "child"}),
            Topic("organiser", "name", "", lambda r: f"{r.choice(['Mr', 'Ms', 'Mrs'])} {r.choice(full_names(r, 1)).split()[1]}",
                  "the teacher in charge",
                  tells="{It} is organised by {v}.|Questions about {it} go to {v}.|{v} is leading {it}.",
                  asks="Who is organising {it}?|Which teacher is in charge of {it}?|Who do I ask about {it}?",
                  again="And who's in charge?|Who do I ask about that one?",
                  says="{v} is organising {it}.|Ask {v}.|{v} is in charge."),
            Topic("packed lunch", "yes", "", one_of(True, False), "a note on lunch",
                  tells=("Please send a packed lunch for {it}.|{It} is a long day, so children need a packed lunch.",
                         "Lunch is provided during {it}.|No packed lunch is needed for {it}."),
                  asks="Do the children need a packed lunch for {it}?|Do I have to send lunch along for {it}?|Should I pack a lunch for {it}?",
                  again="And do they need a packed lunch?|Should I send lunch?",
                  says=("Yes, send a packed lunch for {it}.|Yes, they need a packed lunch.",
                        "No, lunch is provided at {it}.|No, there's no need for a packed lunch.")),
        ],
        asides=["Please return the reply slip to the class teacher.", "Thank you for your support.",
                "Remember sun cream and a hat."],
        sign=rng.choice(["$", "€", "£"]))


@world
def moving_plan(rng):
    jobs = ["removal van", "end-of-tenancy clean", "broadband install", "piano move", "boiler check", "key handover",
            "window measuring", "carpet fitting", "locksmith visit", "furniture delivery"]
    return World(
        docs="the moving <plan|checklist|folder>|my <house move|moving> notes|the move <plan|spreadsheet>",
        title="Moving plan",
        items=[f"the {j}" for j in rng.sample(jobs, rng.randint(3, 5))],
        topics=[
            Topic("day", "date", "", a_day(2026, 2027), "the booked day",
                  tells="{It} is booked for {v}.|{It} is confirmed for {v}.|{It} goes ahead on {v}.",
                  asks="What day is {it}?|When is {it} booked for?|Which date did we get for {it}?",
                  again="And what day is that?|When is it booked for?",
                  says="{It} is booked for {v}.|On {v}.|It's set for {v}."),
            Topic("arrival", "time", "", a_time(7, 17, 30), "the arrival time",
                  tells="They arrive for {it} at {v}.|{It} starts at {v}; someone must be in.|Slot for {it} begins {v}.",
                  asks="What time is {it}?|When do they come for {it}?|What time does {it} start?",
                  again="And what time?|When do they come?",
                  says="At {v}.|{It} starts at {v}.|They come at {v}."),
            Topic("cost", "money", "", cents(25, 900, 500), "the cost",
                  tells="{It} costs {v} all in.|Quote for {it}: {v}, paid half up front.|We agreed {v} for {it}.",
                  asks="How much is {it}?|What does {it} cost?|What did we agree to pay for {it}?",
                  again="And what does it cost?|How much is that one?",
                  says="{It} costs {v}.|{v} all in.|You agreed {v}."),
            Topic("contact", "name", "", someone, "the contact",
                  tells="Contact for {it}: {v}.|{v} is handling {it}.|Call {v} about {it}.",
                  asks="Who do I call about {it}?|Who's handling {it}?|Who's the contact for {it}?",
                  again="And who do I call?|Who's handling that?",
                  says="Call {v}.|{v} is handling {it}.|The contact is {v}."),
            Topic("where", "text", "", lambda r: f"at number {r.randint(1, 90)} {r.choice(['Mill Lane', 'Station Road', 'Orchard Close', 'Church Street', 'Ferry Row', 'Kiln Walk'])}",
                  "the address",
                  tells="{It} takes place {v}.|{It} is {v}.|Meet them {v} for {it}.",
                  asks="Where does {it} take place?|Which address is {it} at?|Where do I meet them for {it}?",
                  again="And at which address?|Where do I meet them?",
                  says="{It} is {v}.|Meet them {v}.|It takes place {v}."),
            Topic("paid", "yes", "", one_of(True, False), "a note on payment",
                  tells=("{It} is paid in full.|Nothing more is owed for {it}.", "{It} is still to be paid.|We still owe for {it}."),
                  asks="Have we paid for {it}?|Is {it} paid?|Is {it} settled in full?",
                  again="And is it paid?|Have we paid for that one?",
                  says=("Yes, {it} is paid in full.|Yes, nothing more to pay.", "No, {it} still has to be paid.|No, you still owe for it.")),
        ],
        asides=["Label every box with its room.", "Keep the kettle out of the van.", "Take meter readings on the day."],
        sign=rng.choice(["$", "€", "£"]))


@world
def tool_loans(rng):
    tools = ["hedge trimmer", "long ladder", "pressure washer", "tile cutter", "wallpaper steamer", "carpet cleaner",
             "chainsaw sharpener", "cement mixer", "lawn scarifier", "sander", "trailer", "router table"]
    return World(
        docs="the tool loan <list|book>|my list of lent tools|the <shed|garage> book", title="Tools lent out",
        items=[f"the {t}" for t in rng.sample(tools, rng.randint(3, 5))],
        topics=[
            Topic("borrower", "name", "", someone, "the borrower",
                  tells="{v} has {it}.|{It} went to {v} next door.|{v} borrowed {it} for the weekend.",
                  asks="Who has {it}?|Who borrowed {it}?|Who did I lend {it} to?",
                  again="And who has that one?|Who borrowed it?",
                  says="{v} has {it}.|{v} borrowed it.|It's with {v}."),
            Topic("lent on", "date", "", a_day(2025, 2026), "the loan date",
                  tells="{It} went out on {v}.|Lent out {it} on {v}.|{It} left the shed on {v}.",
                  asks="When did {it} go out?|When did I lend out {it}?|Since when has {it} been gone?",
                  again="And when did it go out?|When did that one leave?",
                  says="{It} went out on {v}.|On {v}.|Since {v}."),
            Topic("loan", "span", "day", between(1, 30), "the agreed loan",
                  tells="{It} is lent for {v}.|Agreed {v} for {it}.|{It} should be back after {v}.",
                  asks="How long can they keep {it}?|For how many days did I lend {it}?|How long is {it} out for?",
                  again="And for how long?|How long can they keep it?",
                  says="{It} is lent for {v}.|For {v}.|They can keep it {v}.",
                  sums={"start": "I lent out {it}", "end": "it should be back"}),
            Topic("deposit", "money", "", cents(5, 200, 500), "the deposit",
                  tells="Took a deposit of {v} for {it}.|Deposit on {it}: {v}, returned when it comes back.|"
                        "A {v} deposit is held against {it}.",
                  asks="What deposit did I take for {it}?|How much deposit is held on {it}?|What was the deposit for {it}?",
                  again="And the deposit?|How much deposit did I take?",
                  says="The deposit is {v}.|You took {v}.|{v} is held."),
            Topic("condition", "text", "", one_of("like new", "a scratch on the handle", "a worn grip",
                                                 "a bent guard", "a short cable", "a cracked case", "fresh oil",
                                                 "a new plug", "a sticky switch", "a loose wheel", "a spare belt",
                                                 "a dented tank", "a missing cap", "the hose taped up", "a frayed strap"),
                  "a note on its condition",
                  tells="{It} went out with {v}.|Condition of {it} when lent: {v}.|{It} left with {v}, noted at the time.",
                  asks="What state was {it} in when it went out?|What condition was {it} in?|Was anything wrong with {it} before I lent it?",
                  again="And what state was it in?|Was anything wrong with it?",
                  says="{It} went out with {v}.|It had {v}.|With {v}."),
            Topic("cleaning", "yes", "", one_of(True, False), "a note on cleaning",
                  tells=("{It} must come back clean.|Ask for {it} to be cleaned before it comes back.",
                         "{It} can come back as it is.|No need to clean {it} before return."),
                  asks="Does {it} have to come back clean?|Must {it} be cleaned before it's returned?|Do I ask for {it} back clean?",
                  again="And does it have to be cleaned?|Must it come back clean?",
                  says=("Yes, {it} must come back clean.|Yes, it has to be cleaned first.",
                        "No, {it} can come back as it is.|No, there's no need to clean it.")),
        ],
        asides=["Write everything down before it leaves the shed.", "No tools go out without a deposit."],
        sign=rng.choice(["$", "€", "£"]))


@world
def phone_contracts(rng):
    people_ = rng.sample(["Mia", "Leo", "Nora", "Finn", "Sara", "Omar", "Ines", "Kai", "Zoe", "Hugo"], rng.randint(3, 5))
    return World(
        docs="the phone <contracts|bills>|our mobile <contracts|plans>|the family phone <folder|plan>", title="Phone contracts",
        items=[f"{p}'s phone plan" for p in people_],
        topics=[
            Topic("monthly cost", "money", "", cents(4, 60, 1), "the monthly cost",
                  tells="{It} costs {v} a month.|{It} is billed at {v} monthly.|{v} a month goes on {it}.",
                  asks="How much is {it} a month?|What does {it} cost each month?|What's the monthly bill for {it}?",
                  again="And how much a month?|What does it cost monthly?",
                  says="{It} costs {v} a month.|{v} a month.|It's billed at {v}.", sums={"each": "month"}),
            Topic("data", "count", "gigabyte", one_of(*range(1, 61), 80, 100, 120), "the data allowance",
                  tells="{It} includes {v} of data.|Data on {it}: {v} a month.|{It} comes with {v} each month.",
                  asks="How much data does {it} have?|What's the data allowance on {it}?|How many gigabytes come with {it}?",
                  again="And how much data?|What's the allowance?",
                  says="{It} has {v} of data.|{v} a month.|It comes with {v}."),
            Topic("term", "span", "month", one_of(1, 6, 12, 18, 24, 30, 36), "the contract length",
                  tells="{It} runs for {v}.|{It} is a contract of {v}.|Minimum term of {it}: {v}.",
                  asks="How long does {it} run?|What's the minimum term of {it}?|How long is {it} tied in for?",
                  again="And how long does it run?|What's the minimum term?",
                  says="{It} runs for {v}.|A contract of {v}.|{v}.",
                  sums={"start": "{it} started", "end": "the minimum term is over"}),
            Topic("network", "name", "", lambda r: f"{r.choice(['Wave', 'Signal', 'Beacon', 'Spark', 'Relay', 'Echo'])}"
                                                   f"{r.choice(['tel', 'net', 'mobile', 'fone', 'link'])}", "the network",
                  tells="{It} is on {v}.|Network for {it}: {v}.|{It} uses the {v} network.",
                  asks="Which network is {it} on?|Who provides {it}?|What network does {it} use?",
                  again="And which network?|Who provides that one?",
                  says="{It} is on {v}.|{v}.|It uses {v}."),
            Topic("roaming", "yes", "", one_of(True, False), "a note on roaming",
                  tells=("{It} includes roaming abroad.|Roaming is free on {it}.", "{It} has no roaming.|Roaming costs extra on {it}."),
                  asks="Does {it} include roaming?|Can {it} be used abroad at no extra cost?|Is roaming free on {it}?",
                  again="And roaming?|Does it include roaming?",
                  says=("Yes, {it} includes roaming.|Yes, roaming is free.", "No, roaming costs extra on {it}.|No, there's no free roaming.")),
            Topic("upgrade date", "date", "", a_day(2026, 2028), "the upgrade date",
                  tells="{It} is due an upgrade on {v}.|Upgrade for {it} from {v}.|{It} can get a new handset on {v}.",
                  asks="When can {it} be upgraded?|When is {it} due an upgrade?|From what date can {it} get a new phone?",
                  again="And when is the upgrade?|When can it be upgraded?",
                  says="{It} is due an upgrade on {v}.|On {v}.|From {v}."),
        ],
        asides=["Turn off data abroad unless roaming is included.", "Bills come by email."],
        sign=rng.choice(["$", "€", "£"]))


@world
def camera_gear(rng):
    kinds = ["camera body", "film camera", "compact camera", "drone", "action camera", "rangefinder", "video camera",
             "travel camera"]
    return World(
        docs="my camera <gear list|kit list|notes>|the photo kit <list|inventory>|my <photography|gear> notebook",
        title="Camera kit",
        items=[f"the {m} {k}" for m, k in zip(models(rng, 5), rng.sample(kinds, rng.randint(3, 5)))],
        topics=[
            Topic("weight", "measure", "g", between(90, 2400, 5), "the weight",
                  tells="{It} weighs {v} on the kitchen scale.|{It} comes in at {v}.|In the bag, {it} adds {v}.",
                  asks="How heavy is {it}?|What does {it} weigh?|How much weight does {it} add to the bag?",
                  again="And what does it weigh?|How heavy is that one?",
                  says="{It} weighs {v}.|{v}.|It comes in at {v}."),
            Topic("price", "money", "", cents(40, 2600, 500), "the price paid",
                  tells="Picked {it} up second-hand for {v}.|{It} cost me {v}, used.|Paid {v} for {it} at the camera fair.",
                  asks="What did I pay for {it}?|How much did {it} cost me?|What was {it} bought for?",
                  again="And what did I pay?|What did that one cost?",
                  says="You paid {v} for {it}.|{v}, used.|It cost you {v}."),
            Topic("bought on", "date", "", a_day(2012, 2026), "the date of purchase",
                  tells="{It} joined the kit on {v}.|Bought {it} on {v}.|{It} has been mine since {v}.",
                  asks="When did I get {it}?|When was {it} bought?|How long have I had {it}? Since when?",
                  again="And when did I get it?|Since when have I had it?",
                  says="You got {it} on {v}.|On {v}.|Since {v}."),
            Topic("shots", "count", "shot", between(200, 90000, 50), "the shot count",
                  tells="{It} has fired {v} so far.|Shutter count on {it}: {v}.|{It} is at {v}.",
                  asks="How many shots has {it} taken?|What's the shutter count on {it}?|How much has {it} been used?",
                  again="And how many shots?|What's its count?",
                  says="{It} has taken {v}.|{v} so far.|The count is {v}."),
            Topic("stored in", "text", "", one_of("the grey shoulder bag", "the hard case", "the top drawer of the desk",
                                                 "the backpack with the red zip", "the dry box", "the hall cupboard",
                                                 "the padded insert", "the small sling bag", "the metal case",
                                                 "the bottom drawer", "the rolling case", "the wardrobe shelf",
                                                 "the camera cabinet", "the canvas satchel", "the waterproof bag"),
                  "the storage place",
                  tells="{It} lives in {v}.|Keep {it} in {v}.|{It} goes back in {v} after every trip.",
                  asks="Where do I keep {it}?|Where is {it} stored?|Where does {it} go after a trip?",
                  again="And where's it kept?|Where does that one go?",
                  says="{It} lives in {v}.|In {v}.|Keep it in {v}."),
            Topic("weather sealed", "yes", "", one_of(True, False), "a note on weather sealing",
                  tells=("{It} is weather sealed.|{It} copes with rain.", "{It} is not sealed; keep it dry.|{It} must stay out of the rain."),
                  asks="Is {it} weather sealed?|Can {it} go out in the rain?|Does {it} cope with rain?",
                  again="And is it weather sealed?|Can it go out in the rain?",
                  says=("Yes, {it} is weather sealed.|Yes, it copes with rain.", "No, {it} isn't sealed.|No, keep it dry.")),
        ],
        asides=["Charge all batteries the night before.", "Clean the sensor once a year.", "Lens caps are in the side pocket."],
        sign=rng.choice(["$", "€", "£"]))


@world
def aquarium(rng):
    tanks = ["corner tank", "shrimp tank", "study tank", "nano tank", "kitchen tank", "hall tank", "breeding tank",
             "quarantine tank", "bow-front tank"]
    return World(
        docs="the aquarium <log|notebook>|my fish <log|notes|records>|the tank <log|records>", title="Aquarium log",
        items=[f"the {t}" for t in rng.sample(tanks, rng.randint(3, 5))],
        topics=[
            Topic("volume", "measure", "litres", between(10, 600, 5), "the volume",
                  tells="{It} holds {v}.|Volume of {it}: {v} of water.|{It} takes {v} when full.",
                  asks="How much water does {it} hold?|How many litres is {it}?|How big is {it}?",
                  again="And how much water does it hold?|How many litres?",
                  says="{It} holds {v}.|{v}.|It takes {v} when full."),
            Topic("temperature", "count", "degree", between(16, 30), "the water temperature",
                  tells="{It} is kept at {v}.|Heater on {it} set to {v}.|{It} runs at {v}, give or take one.",
                  asks="How warm is {it} kept?|What temperature is {it} at?|What's the heater on {it} set to?",
                  again="And how warm is it?|What's it set to?",
                  says="{It} is kept at {v}.|{v}.|The heater is set to {v}."),
            Topic("water change", "span", "day", between(3, 30), "the water change interval",
                  tells="Change a quarter of the water in {it} every {v}.|{It} gets a water change every {v}.|"
                        "{Its} water is changed every {v}.",
                  asks="How often does {it} need a water change?|How often do I change the water in {it}?|"
                       "How many days between water changes in {it}?",
                  again="And how often does it need a water change?|How often do I change the water?",
                  says="Every {v}.|{It} gets a water change every {v}.|Change it every {v}.",
                  sums={"start": "I changed the water in {it}", "end": "the next change is due"}),
            Topic("set up", "date", "", a_day(2015, 2025), "the set-up date",
                  tells="{It} was set up on {v}.|Filled {it} for the first time on {v}.|{It} has been running since {v}.",
                  asks="When did I set up {it}?|How long has {it} been running? Since when?|When was {it} first filled?",
                  again="And when was it set up?|Since when has it been running?",
                  says="{It} was set up on {v}.|Since {v}.|On {v}."),
            Topic("filter", "text", "", one_of("a sponge filter", "an external canister", "a hang-on-back filter",
                                              "an undergravel plate", "an internal box filter", "a pump with a UV lamp",
                                              "a twin sponge filter", "a small canister", "a corner filter",
                                              "a power filter", "a trickle filter", "a bog filter", "a wet-dry sump",
                                              "a barrel filter", "a fluidised bed"), "the filter",
                  tells="{It} runs on {v}.|Filter for {it}: {v}.|{It} is cleaned by {v}.",
                  asks="What filter does {it} have?|What's cleaning the water in {it}?|Which filter runs {it}?",
                  again="And which filter?|What filter does it have?",
                  says="{It} runs on {v}.|It has {v}.|{It} is cleaned by {v}."),
            Topic("lid", "yes", "", one_of(True, False), "a note on the lid",
                  tells=("{It} has a lid; keep it shut.|{It} is covered, as the fish jump.", "{It} is open on top.|No lid on {it}."),
                  asks="Does {it} have a lid?|Is {it} covered?|Is there a lid on {it}?",
                  again="And does it have a lid?|Is it covered?",
                  says=("Yes, {it} has a lid.|Yes, keep it shut.", "No, {it} is open on top.|No, there's no lid.")),
        ],
        asides=["Test the water every Sunday.", "Feed once a day, no more.", "Never use soap near the tanks."])


@world
def alterations(rng):
    clothes = ["grey wool coat", "wedding dress", "linen suit jacket", "school blazer", "velvet skirt", "denim jacket",
               "bridesmaid dress", "rain cape", "tweed waistcoat", "silk blouse", "winter parka", "dinner jacket"]
    return World(
        docs="the tailor's <tickets|receipts|slips>|my <alterations|mending> list|the dry cleaner's slips",
        title="Alterations and repairs",
        items=[f"the {c}" for c in rng.sample(clothes, rng.randint(3, 5))],
        topics=[
            Topic("work", "text", "", one_of("a new zip", "shorter sleeves", "a new hem", "new lining", "a narrower waist",
                                            "a mended pocket", "new buttons", "wider seams", "an elbow patch",
                                            "narrower shoulders", "a new hook and eye", "turned cuffs", "a darned moth hole",
                                            "a longer hem", "a new strap"), "the work to be done",
                  tells="{It} is in for {v}.|Work on {it}: {v}.|{It} went to the tailor for {v}.",
                  asks="What's being done to {it}?|Why is {it} at the tailor's?|What work is {it} in for?",
                  again="And what's being done to it?|What is that one in for?",
                  says="{It} is in for {v}.|It's getting {v}.|The job on {it} is {v}."),
            Topic("charge", "money", "", cents(6, 140, 50), "the charge",
                  tells="The charge for {it} is {v}.|{v} is due for {it} on collection.|Quoted {v} for {it}.",
                  asks="How much will {it} cost?|What's the charge for {it}?|What do I pay when I collect {it}?",
                  again="And what does it cost?|What do I pay for that one?",
                  says="{It} costs {v}.|{v} on collection.|The charge is {v}."),
            Topic("ready on", "date", "", a_day(2026, 2027), "the collection date",
                  tells="{It} will be ready on {v}.|Collect {it} from {v}.|Ready date for {it}: {v}.",
                  asks="When will {it} be ready?|When can I pick up {it}?|From what date can I collect {it}?",
                  again="And when is it ready?|When can I pick it up?",
                  says="{It} will be ready on {v}.|From {v}.|You can collect it on {v}."),
            Topic("ticket", "text", "", lambda r: f"{r.choice('ABCDEFGHKLMN')}{r.randint(100, 999)}", "the ticket number",
                  tells="Ticket number for {it}: {v}.|{It} is on ticket {v}.|Show ticket {v} to collect {it}.",
                  asks="What's the ticket number for {it}?|Which ticket is {it} on?|What number do I show to collect {it}?",
                  again="And the ticket number?|Which ticket is it on?",
                  says="{It} is on ticket {v}.|Ticket {v}.|Show ticket {v}."),
            Topic("tailor", "name", "", someone, "the tailor",
                  tells="{v} is doing {it}.|{It} is with {v} at the shop on the corner.|Tailor for {it}: {v}.",
                  asks="Who is altering {it}?|Who has {it}?|Which tailor is working on {it}?",
                  again="And who's doing that one?|Which tailor has it?",
                  says="{v} is doing {it}.|{v} has it.|It's with {v}."),
            Topic("cleaning", "yes", "", one_of(True, False), "a note on cleaning",
                  tells=("{It} is being cleaned as well.|Cleaning of {it} is included.",
                         "{It} is not being cleaned.|No cleaning for {it}, just the repair."),
                  asks="Is {it} being cleaned too?|Will {it} come back cleaned?|Does the job on {it} include cleaning?",
                  again="And is it being cleaned too?|Will it come back clean?",
                  says=("Yes, {it} is being cleaned too.|Yes, cleaning is included.",
                        "No, {it} isn't being cleaned.|No, just the repair.")),
        ],
        asides=["Items not collected within three months may be given away.", "Bring the ticket to collect."],
        sign=rng.choice(["$", "€", "£"]))


@world
def beehives(rng):
    names = ["orchard hive", "hedge hive", "top-bar hive", "swarm box", "old white hive", "roof hive", "blue hive",
             "nuc box", "meadow hive", "wall hive"]
    return World(
        docs="the hive <records|book|notes>|my beekeeping <notes|diary|log>|the apiary <book|log>", title="Hive records",
        items=[f"the {n}" for n in rng.sample(names, rng.randint(3, 5))],
        topics=[
            Topic("honey", "measure", "kg", tenths(2, 40), "the honey taken",
                  tells="Took {v} of honey from {it} this year.|{It} gave {v} of honey.|Honey from {it}: {v}, all spun.",
                  asks="How much honey did {it} give?|How much honey came off {it}?|What did {it} yield this year?",
                  again="And how much honey?|What did that one give?",
                  says="{It} gave {v} of honey.|{v} this year.|You took {v}."),
            Topic("frames", "count", "frame", between(5, 22), "the number of frames",
                  tells="{It} holds {v}.|{It} is set up with {v}.|Frames in {it}: {v}.",
                  asks="How many frames are in {it}?|How many frames does {it} take?|How big is {it}, in frames?",
                  again="And how many frames?|How many does it take?",
                  says="{It} holds {v}.|{v}.|There are {v} in it."),
            Topic("last inspection", "date", "", a_day(2024, 2025), "the date of the last inspection",
                  tells="Inspected {it} on {v}: plenty of brood.|{It} was last opened on {v}.|"
                        "Last check of {it} on {v}.",
                  asks="When did I last open {it}?|When was {it} last inspected?|When did I last check {it}?",
                  again="And when was it last opened?|When did I last check it?",
                  says="{It} was last opened on {v}.|On {v}.|You last checked it on {v}."),
            Topic("temper", "text", "", one_of("calm", "tetchy", "very gentle", "nervous", "steady", "quiet", "lively",
                                              "grumpy", "sleepy", "jumpy", "placid", "defensive", "cross", "good-natured",
                                              "docile"), "the temper",
                  tells="The bees in {it} are {v}.|Temper of {it}: {v}.|{It} is {v}, as a rule.",
                  asks="What are the bees in {it} like?|How do the bees in {it} behave?|What's the temper of {it}?",
                  again="And what are they like?|How do they behave?",
                  says="The bees in {it} are {v}.|They are {v}.|{It} is {v}."),
            Topic("queen", "date", "", a_day(2020, 2025), "the date the queen was marked",
                  tells="The queen of {it} was marked on {v}.|{It} got a marked queen on {v}.|{Its} queen: marked {v}.",
                  asks="When was the queen in {it} marked?|When did {it} get its queen?|How old is {its} queen? When was she marked?",
                  again="And when was the queen marked?|When did it get its queen?",
                  says="The queen was marked on {v}.|On {v}.|{It} got its queen on {v}."),
            Topic("fed", "yes", "", one_of(True, False), "a note on feeding",
                  tells=("{It} was fed syrup in autumn.|{It} needed feeding before winter.",
                         "{It} had enough stores, no feeding.|{It} was not fed this year."),
                  asks="Did {it} need feeding?|Was {it} fed this year?|Did I give {it} syrup?",
                  again="And was it fed?|Did it need syrup?",
                  says=("Yes, {it} was fed.|Yes, it got syrup in autumn.", "No, {it} wasn't fed.|No, it had enough stores.")),
        ],
        asides=["Wear the veil, even on calm days.", "Smoker fuel is in the tin box.", "Note the weather on every visit."],
        sign=rng.choice(["$", "€", "£"]))


@world
def jigsaw_puzzles(rng):
    scenes = ["harbour at dusk", "alpine meadow", "map of the moon", "bookshop window", "lighthouse", "spice market",
              "night train", "beach huts", "owl in snow", "village fete", "seed catalogue", "old tram"]
    return World(
        docs="the puzzle <list|log|cupboard notes>|my jigsaw <list|log>|the family puzzle <log|book>", title="Jigsaw log",
        items=[f"the {s} puzzle" for s in rng.sample(scenes, rng.randint(3, 5))],
        topics=[
            Topic("pieces", "count", "piece", one_of(*range(100, 2001, 50)), "the number of pieces",
                  tells="{It} has {v}.|The box of {it} holds {v}.|Size of {it}: {v}.",
                  asks="How many pieces does {it} have?|How big is {it}?|How many pieces are in {it}?",
                  again="And how many pieces?|How big is it?",
                  says="{It} has {v}.|{v}.|It's {v}."),
            Topic("time taken", "span", "hour", between(2, 60), "the total time",
                  tells="{It} took us {v} to finish.|Did {it} in {v}, over several evenings.|{It} ran to {v} from first edge to last piece.",
                  asks="How long did {it} take?|How many hours did we spend on {it}?|How long did it take us to finish {it}?",
                  again="And how long did it take?|How many hours on that one?",
                  says="{It} took {v}.|About {v}.|You finished it in {v}."),
            Topic("missing pieces", "count", "piece", between(1, 15), "the number of missing pieces",
                  tells="{It} is short of {v}.|{v} missing from {it}, counted twice.|At the end of {it}, {v} were missing.",
                  asks="How many pieces are missing from {it}?|Is {it} complete? How many are gone?|"
                       "How many pieces of {it} have gone missing?",
                  again="And how many are missing?|How many pieces have gone?",
                  says="{It} is missing {v}.|{v} missing.|It's short of {v}."),
            Topic("finished on", "date", "", a_day(2016, 2025), "the finishing date",
                  tells="Finished {it} on {v}.|{It} was completed on {v}.|Last piece of {it} went in on {v}.",
                  asks="When did we finish {it}?|When was {it} completed?|On what day did the last piece of {it} go in?",
                  again="And when did we finish it?|When was it completed?",
                  says="You finished {it} on {v}.|On {v}.|{It} was completed on {v}."),
            Topic("price", "money", "", cents(6, 45, 50), "the price",
                  tells="{It} cost {v}.|Bought {it} for {v} at the charity shop.|{It} came to {v} in the sale.",
                  asks="What did {it} cost?|How much did we pay for {it}?|What was {it} bought for?",
                  again="And what did it cost?|How much was it?",
                  says="{It} cost {v}.|{v}.|You paid {v} for it."),
            Topic("lent to", "name", "", someone, "the current borrower",
                  tells="{It} is now with {v}.|Passed {it} on to {v}.|{v} has {it} at the moment.",
                  asks="Who has {it} now?|Where is {it} now?|Who did we pass {it} on to?",
                  again="And who has it now?|Who did we give it to?",
                  says="{v} has {it}.|It's with {v}.|You passed it on to {v}."),
        ],
        asides=["Edges first, then the sky.", "Keep the box lid on the shelf above.", "Never vacuum near the table."],
        sign=rng.choice(["$", "€", "£"]))
