"""Worlds of work: the papers of companies, offices, workshops, shops and farms. See `lookup_worlds` for what a world is."""

from __future__ import annotations

from fractions import Fraction as F

from lookup_worlds import (World, Topic, a_day, a_time, between, cap, cents, full_names, models, one_of, places,
                           someone, tenths, world)


def firms(rng, n: int, trades: list[str]) -> list[str]:
    """Names of firms that do not exist: "Fenwick Joinery", "Torhaven Print"."""
    return [f"{p} {rng.choice(trades)}" for p in places(rng, n)]


def codes(rng, n: int, head: str, lo: int = 1000, hi: int = 9999) -> list[str]:
    """Numbered names: "order 4417", "claim 2291"."""
    return [f"{head} {k}" for k in rng.sample(range(lo, hi), n)]


@world
def furniture_catalogue(rng):
    sort = rng.choice(["desk", "office chair", "bookcase", "filing cabinet", "standing desk", "meeting table"])
    return World(
        docs="the <product|furniture> catalogue|our catalogue|the <spring|autumn> catalogue", title="Furniture catalogue",
        items=[f"the {n} {sort}" for n in models(rng, rng.randint(3, 5))],
        topics=[
            Topic("price", "money", "", cents(90, 1400, 500), "the price",
                  tells="Price of {it}: {v}, delivered.|Our price for {it} is {v} a piece.|{It} sells at {v}.",
                  asks="What does {it} cost?|How much is {it} in the catalogue?|What's {it} priced at?|"
                       "How much would {it} set me back?",
                  again="And what does it cost?|What's its price?|And the price?",
                  says="{It} costs {v}.|The catalogue lists it at {v}.|It's {v} a piece.", sums={"each": "piece"}),
            Topic("weight", "measure", "kg", tenths(6, 70), "the weight",
                  tells="Packed weight of {it}: {v}.|{It} weighs {v} in its box.|Allow for {v} when you carry {it}.",
                  asks="How heavy is {it}?|What does {it} weigh?|Can you tell me the weight of {it}?|"
                       "How much does {it} weigh packed?",
                  again="And how heavy is it?|What does it weigh?|And its weight?",
                  says="{It} weighs {v} packed.|It comes to {v} in the box.|{v}, in its box."),
            Topic("delivery time", "span", "day", between(2, 40), "the delivery time",
                  tells="{It} ships within {v} of the order.|Allow {v} for delivery of {it}.|"
                        "Expect {it} at your door {v} after you order.",
                  asks="How long does {it} take to arrive?|How soon would {it} be delivered?|"
                       "What's the delivery time on {it}?|How many days until {it} gets here?",
                  again="And how long does delivery take?|How soon would it come?",
                  says="{It} arrives within {v}.|Delivery takes {v}.|Allow {v}.",
                  sums={"start": "I order {it}", "end": "it <arrives|should arrive>"}),
            Topic("number of colours", "count", "colour", between(1, 14), "the number of colours",
                  tells="{It} comes in {v}.|Choose {it} from {v}.|There are {v} to choose from for {it}.",
                  asks="How many colours does {it} come in?|In how many colours is {it} made?|"
                       "How many finishes can I pick from for {it}?",
                  again="And how many colours are there?|In how many colours is it made?",
                  says="{It} comes in {v}.|There are {v} to choose from."),
            Topic("assembly", "yes", "", one_of(True, False), "anything about assembly",
                  tells=("{It} arrives flat-packed and needs assembly.|Some assembly is needed for {it}; the tools are in the box.",
                         "{It} is delivered fully assembled.|{It} needs no assembly."),
                  asks="Do I have to put {it} together myself?|Does {it} need assembly?|Will {it} arrive in pieces?",
                  again="And does it need assembly?|Do I have to build it?",
                  says=("Yes, {it} comes flat-packed and needs assembly.|Yes, you put it together yourself.",
                        "No, {it} arrives assembled.|No, it needs no assembly.")),
            Topic("article number", "text", "", lambda r: f"article {r.choice('ABCDEFHK')}-{r.randint(100, 999)}",
                  "the article number",
                  tells="Order {it} as {v}.|{It} is listed under {v}.|Quote {v} when you order {it}.",
                  asks="What's the article number of {it}?|Which number do I quote to order {it}?|"
                       "Under what number is {it} listed?",
                  again="And its article number?|Which number do I quote?",
                  says="{It} is {v}.|Quote {v}.|It's listed as {v}."),
        ],
        asides=["Prices include tax.", "Delivery is free within the city.", "Samples of every finish are in the showroom."],
        sign=rng.choice(["$", "€", "£"]))


@world
def project_plans(rng):
    names = rng.sample(["Lantern", "Bluebird", "Harvest", "Keystone", "Tidewater", "Copperleaf", "Northstar", "Wren",
                        "Saltmarsh", "Granite", "Halcyon", "Flint"], rng.randint(3, 5))
    return World(
        docs="the project plans|our <project|planning> folder|the plan <overview|sheet>", title="Project plan",
        items=[f"the {n} project" for n in names],
        topics=[
            Topic("deadline", "date", "", a_day(2026, 2028), "the deadline",
                  tells="{It} must be delivered by {v}.|Hand-over of {it} is set for {v}.|Deadline: {v}.",
                  asks="When is {it} due?|What's the deadline for {it}?|By when do we have to finish {it}?|"
                       "When does {it} have to be handed over?",
                  again="And when is it due?|What's the deadline?|By when must it be done?",
                  says="{It} is due on {v}.|The deadline is {v}.|It has to be handed over by {v}."),
            Topic("lead", "name", "", someone, "the project lead",
                  tells="{It} is led by {v}.|{v} leads {it}.|Project lead: {v}.",
                  asks="Who leads {it}?|Who's in charge of {it}?|Who's the lead on {it}?|Who runs {it}?",
                  again="And who leads it?|Who's in charge?",
                  says="{v} leads {it}.|{It} is led by {v}.|That's {v}."),
            Topic("budget", "money", "", lambda r: r.randrange(8, 400) * 1000, "the budget",
                  tells="{It} has a budget of {v}.|The board approved {v} for {it}.|Budget: {v}, all costs included.",
                  asks="What's the budget for {it}?|How much money does {it} have?|How much was approved for {it}?",
                  again="And the budget?|How much money does it have?",
                  says="{It} has a budget of {v}.|The budget is {v}.|{v} was approved."),
            Topic("team size", "count", "person", between(2, 30), "the team size",
                  tells="{v} work on {it}.|The team on {it} counts {v}.|{It} has a team of {v}.",
                  asks="How many people work on {it}?|How big is the team on {it}?|How large is {its} team?",
                  again="And how many people work on it?|How big is the team?",
                  says="{v} work on {it}.|The team is {v}.|It has {v} on it."),
            Topic("phase", "text", "", one_of("design", "planning", "testing", "construction", "procurement", "the pilot",
                                             "hand-over", "user research"), "the current phase",
                  tells="{It} is now in {v}.|Current phase of {it}: {v}.|Work on {it} has moved into {v}.",
                  asks="What phase is {it} in?|Where does {it} stand now?|Which stage has {it} reached?",
                  again="And what phase is it in?|Where does it stand?",
                  says="{It} is in {v}.|It's in {v} now."),
        ],
        asides=["Plans are reviewed at the monthly board meeting.", "Changes to a plan go through the project office.",
                "Risks are kept in a separate register."],
        sign=rng.choice(["$", "€", "£"]))


@world
def client_contracts(rng):
    return World(
        docs="the client contracts|our contracts <folder|file>|the signed contracts", title="Client contracts",
        items=[f"the contract with {f}" for f in firms(rng, rng.randint(3, 4), ["Joinery", "Dental", "Bakeries", "Logistics",
                                                                               "Architects", "Garden Centre", "Hotels"])],
        topics=[
            Topic("term", "span", "month", one_of(3, 6, 9, 12, 18, 24, 30, 36, 48, 60), "the term",
                  tells="{It} runs for {v} from signature.|The term of {it} is {v}.|"
                        "{It} is concluded for a fixed period of {v}.",
                  asks="How long does {it} run?|What's the term of {it}?|For how many months was {it} signed?|"
                       "How long is {it} for?",
                  again="And how long does it run?|What's its term?|For how long was it signed?",
                  says="{It} runs for {v}.|The term is {v}.|It was signed for {v}.",
                  sums={"start": "we signed {it}", "end": "it <ends|runs out>"}),
            Topic("monthly fee", "money", "", cents(150, 6000, 2500), "the monthly fee",
                  tells="The client pays {v} a month under {it}.|{It} sets the fee at {v} per month.|"
                        "Monthly fee under {it}: {v}, invoiced in advance.",
                  asks="What does the client pay each month under {it}?|How much is the monthly fee in {it}?|"
                       "What fee does {it} set per month?",
                  again="And the monthly fee?|What do they pay a month?",
                  says="The fee is {v} a month.|{It} sets {v} per month.|They pay {v} a month.", sums={"each": "month"}),
            Topic("notice period", "span", "day", one_of(14, 21, 28, 30, 45, 60, 90, 120), "the notice period",
                  tells="Either party may end {it} with {v} of written notice.|{It} can be terminated with {v} of notice.|"
                        "Notice to end {it} must be given {v} in advance.",
                  asks="How much notice is needed to end {it}?|What's the notice period on {it}?|"
                       "How far ahead do we have to cancel {it}?",
                  again="And the notice period?|How much notice do we have to give?",
                  says="{It} needs {v} of notice.|The notice period is {v}.|You have to give {v} of notice."),
            Topic("account manager", "name", "", someone, "the account manager",
                  tells="Our account manager for {it} is {v}.|{v} looks after {it} on our side.|"
                        "Questions about {it} go to {v}.",
                  asks="Who handles {it} on our side?|Who's the account manager for {it}?|Who looks after {it}?",
                  again="And who handles it?|Who looks after it on our side?",
                  says="{v} looks after {it}.|That's {v}.|The account manager is {v}."),
            Topic("renewal", "yes", "", one_of(True, False), "the renewal rule",
                  tells=("{It} renews by itself unless notice is given.|At the end of its term {it} is extended automatically.",
                         "{It} ends at the close of its term and is not renewed by itself.|{It} does not renew automatically."),
                  asks="Does {it} renew automatically?|Will {it} extend by itself?|Is {it} renewed without us doing anything?",
                  again="And does it renew by itself?|Does it extend automatically?",
                  says=("Yes, {it} renews automatically unless notice is given.|Yes, it extends by itself.",
                        "No, {it} doesn't renew by itself.|No, it ends with its term.")),
            Topic("late payment interest", "percent", "", between(2, 15), "the interest on late payment",
                  tells="Late payments under {it} carry {v} interest a year.|{It} charges {v} a year on overdue invoices.",
                  asks="What interest does {it} charge on late payment?|How much interest is due under {it} if a bill is late?|"
                       "What's the rate on overdue invoices in {it}?",
                  again="And the interest on late payment?|What rate is charged on overdue bills?",
                  says="{It} charges {v} a year.|Late payments carry {v} a year.|It's {v} a year.", sums={"of": "the unpaid bill"}),
        ],
        asides=["All contracts are kept in the locked cabinet.", "Changes are only valid in writing.",
                "The legal team reviews every contract before signature."],
        sign=rng.choice(["$", "€", "£"]))


@world
def supplier_terms(rng):
    return World(
        docs="the supplier terms|our <supplier|purchasing> list|the purchasing notes", title="Supplier terms",
        items=firms(rng, rng.randint(3, 5), ["Timber", "Paper Co", "Fasteners", "Packaging", "Paints", "Metals", "Textiles"]),
        topics=[
            Topic("payment terms", "span", "day", one_of(7, 10, 14, 21, 28, 30, 45, 60, 90), "the payment terms",
                  tells="{It} wants its invoices paid within {v}.|Payment to {it} is due {v} after the invoice date.|"
                        "{It} gives us {v} to pay.",
                  asks="How long do we have to pay {it}?|What are the payment terms with {it}?|"
                       "Within how many days must {it} be paid?",
                  again="And how long do we have to pay?|What are its payment terms?",
                  says="{It} has to be paid within {v}.|You have {v} to pay.|Payment is due after {v}.",
                  sums={"start": "{it} sent the invoice", "end": "payment is due"}),
            Topic("minimum order", "money", "", lambda r: r.randrange(5, 120) * 10, "the minimum order",
                  tells="{It} takes no order below {v}.|The smallest order {it} accepts is {v}.|"
                        "Orders to {it} must come to at least {v}.",
                  asks="What's the smallest order {it} will take?|What's the minimum order at {it}?|"
                       "How much do we have to order at least from {it}?",
                  again="And the minimum order?|What's the smallest order it takes?",
                  says="The minimum order is {v}.|{It} takes nothing below {v}.|At least {v}."),
            Topic("bulk discount", "percent", "", between(2, 25), "the bulk discount",
                  tells="On large orders {it} gives {v} off.|{It} grants a discount of {v} on bulk orders.",
                  asks="What discount does {it} give on big orders?|How much off do we get from {it} for bulk?|"
                       "Does {it} give a bulk discount, and how much?",
                  again="And the bulk discount?|How much off for bulk?",
                  says="{It} gives {v} off bulk orders.|The bulk discount is {v}.|You get {v} off.", sums={"of": "our order"}),
            Topic("delivery day", "text", "", one_of("on Mondays", "on Tuesdays", "on Wednesdays", "on Thursdays", "on Fridays",
                                                    "on Mondays and Thursdays", "on Tuesdays and Fridays", "every other Wednesday"),
                  "the delivery day",
                  tells="{It} delivers {v}.|Deliveries from {it} come {v}.|Expect the van from {it} {v}.",
                  asks="Which day does {it} deliver?|When do deliveries from {it} come?|On what day does {it} bring the goods?",
                  again="And when does it deliver?|Which day do its deliveries come?",
                  says="{It} delivers {v}.|Deliveries come {v}.|The van from {it} comes {v}."),
            Topic("contact", "name", "", someone, "the contact person",
                  tells="Our contact at {it} is {v}.|Orders to {it} go through {v}.|Ask for {v} at {it}.",
                  asks="Who's our contact at {it}?|Who do I call at {it}?|Who handles our orders at {it}?",
                  again="And who's our contact there?|Who do I call?",
                  says="Ask for {v}.|Your contact at {it} is {v}.|That's {v}."),
            Topic("order cut-off", "time", "", a_time(9, 17, 30), "the order cut-off time",
                  tells="Orders reaching {it} before {v} leave the same day.|{It} closes its order book at {v} each day.",
                  asks="By what time do I have to order from {it}?|When does {it} stop taking orders for the day?|"
                       "What's the daily order cut-off at {it}?",
                  again="And the cut-off time?|By what time do I have to order?",
                  says="Order from {it} before {v}.|The cut-off is {v}.|{It} stops at {v}."),
        ],
        asides=["Every order needs a purchase number.", "Damaged goods must be reported on the day of delivery.",
                "Prices are agreed each spring."],
        sign=rng.choice(["$", "€", "£"]))


@world
def delivery_zones(rng):
    return World(
        docs="the delivery zones|our <delivery|zone> sheet|the dispatch notes", title="Delivery zones",
        items=[f"the {p} zone" for p in places(rng, rng.randint(3, 5))],
        topics=[
            Topic("delivery fee", "money", "", cents(3, 45, 50), "the delivery fee",
                  tells="We charge {v} to deliver in {it}.|Each drop in {it} costs the customer {v}.|"
                        "Delivering in {it} costs {v} a drop.",
                  asks="What do we charge to deliver in {it}?|How much is a delivery to {it}?|What's the fee for {it}?",
                  again="And the delivery fee?|What does a delivery cost there?",
                  says="A delivery to {it} costs {v}.|The fee is {v}.|The charge is {v}.", sums={"each": "delivery"}),
            Topic("free delivery threshold", "money", "", lambda r: r.randrange(4, 60) * 5, "the free delivery threshold",
                  tells="Orders over {v} go to {it} for free.|Free delivery in {it} starts at {v}.|"
                        "Delivery is free in {it} once an order passes {v}.",
                  asks="From what amount is delivery to {it} free?|How much must an order be for free delivery in {it}?|"
                       "When does delivery to {it} cost nothing?",
                  again="And from what amount is it free?|When is delivery free there?",
                  says="Delivery to {it} is free from {v}.|Orders over {v} go free.|From {v}."),
            Topic("route day", "text", "", one_of("Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday",
                                                 "Monday and Thursday", "Tuesday and Friday", "Wednesday and Saturday"),
                  "the delivery days",
                  tells="The van covers {it} on {v}.|{It} is on the {v} round.|Drops in {it} are made on {v}.",
                  asks="Which day does the van go to {it}?|On what days do we deliver in {it}?|When is {it} on the round?",
                  again="And which day does the van go there?|On what days do we deliver?",
                  says="The van goes to {it} on {v}.|On {v}.|{It} is done on {v}."),
            Topic("driver", "name", "", someone, "the driver",
                  tells="{v} drives the round in {it}.|{It} is driven by {v}.|Driver for {it}: {v}.",
                  asks="Who drives the round in {it}?|Which driver covers {it}?|Who does the deliveries in {it}?",
                  again="And who drives it?|Which driver covers it?",
                  says="{v} drives the round in {it}.|That's {v}.|{It} is covered by {v}."),
            Topic("order deadline", "time", "", a_time(8, 18, 15), "the order deadline",
                  tells="For next-day delivery in {it}, orders must be in by {v}.|{It} closes for the next round at {v}.",
                  asks="By when must an order be in for next-day delivery to {it}?|What's the order deadline for {it}?|"
                       "How late can a customer in {it} order for tomorrow?",
                  again="And the order deadline?|By when must the order be in?",
                  says="Orders for {it} must be in by {v}.|By {v}.|The deadline is {v}."),
            Topic("travel time", "span", "minute", between(15, 150, 5), "the travel time",
                  tells="The van needs {v} from the depot to {it}.|{It} lies {v} from the depot.|Reaching {it} takes {v}.",
                  asks="How long does the van take to get to {it}?|How far is {it} from the depot in time?|"
                       "How many minutes is the drive to {it}?",
                  again="And how long is the drive?|How long does the van take?",
                  says="The van needs {v} to {it}.|It takes {v}.|{It} is {v} away.",
                  sums={"begin": "the van leaves for {it}", "done": "it gets there"}),
        ],
        asides=["Deliveries are not made on public holidays.", "Drivers will not leave goods outside.",
                "Zones are reviewed each January."],
        sign=rng.choice(["$", "€", "£"]))


@world
def warehouse_stock(rng):
    return World(
        docs="the warehouse <list|records|stock sheet>|our stock list|the stores ledger", title="Warehouse stock",
        items=[f"part {c}-{n}" for c, n in zip(rng.sample("BCDFHKLMPRSTW", 5), rng.sample(range(100, 1000), 5))][:rng.randint(3, 5)],
        topics=[
            Topic("location", "text", "", lambda r: f"aisle {r.randint(1, 24)}, shelf {r.choice('ABCDEFG')}", "the location",
                  tells="{It} is kept in {v}.|Pick {it} from {v}.|Location of {it}: {v}.",
                  asks="Where is {it} kept?|Where do I find {it} in the warehouse?|Which shelf is {it} on?|"
                       "Where do we store {it}?",
                  again="And where is it kept?|Which shelf is it on?",
                  says="{It} is in {v}.|Look in {v}.|You'll find it in {v}."),
            Topic("stock level", "count", "box", between(1, 400), "the stock",
                  tells="We hold {v} of {it}.|Stock of {it} at the last count: {v}.|{v} of {it} are on the shelf.",
                  asks="How many boxes of {it} do we have?|How much of {it} is in stock?|What's our stock of {it}?",
                  again="And how many boxes do we have?|How much is in stock?",
                  says="You have {v} of {it}.|There are {v} in stock.|{v} at the last count."),
            Topic("reorder level", "count", "box", between(5, 80), "the reorder level",
                  tells="Reorder {it} when stock falls to {v}.|{It} is reordered at {v}.|"
                        "When only {v} of {it} are left, a new order goes out.",
                  asks="At what stock level do we reorder {it}?|When do we order more of {it}?|What's the reorder level for {it}?",
                  again="And when do we reorder?|What's the reorder level?",
                  says="{It} is reordered at {v}.|At {v}.|Reorder when {v} are left."),
            Topic("box weight", "measure", "kg", tenths(1, 25), "the weight of a box",
                  tells="A full box of {it} weighs {v}.|Boxes of {it} come to {v} each.",
                  asks="How heavy is a box of {it}?|What does one box of {it} weigh?|How much does a full box of {it} weigh?",
                  again="And how heavy is a box?|What does a box weigh?",
                  says="A box of {it} weighs {v}.|A full box is {v}.|{v} a box."),
            Topic("pieces per box", "count", "piece", between(10, 500, 10), "the number of pieces in a box",
                  tells="Each box of {it} holds {v}.|{It} is packed {v} to a box.",
                  asks="How many pieces are in a box of {it}?|How many come in a box of {it}?|"
                       "How is {it} packed, how many to a box?",
                  again="And how many to a box?|How many pieces in a box?",
                  says="A box of {it} holds {v}.|There are {v} in a box.|{v} to a box.", sums={"fits": "piece", "lots": "box"}),
            Topic("last count", "date", "", a_day(2024, 2025), "the date of the last count",
                  tells="{It} was last counted on {v}.|Last stock check of {it}: {v}.",
                  asks="When was {it} last counted?|When did we last check the stock of {it}?|What's the date of the last count of {it}?",
                  again="And when was it last counted?|When was the last check?",
                  says="{It} was last counted on {v}.|On {v}.|The last count was on {v}."),
        ],
        asides=["Wear safety shoes in the aisles.", "Damaged boxes go to the returns cage.",
                "The forklift may only be driven by trained staff."])


@world
def staff_directory(rng):
    return World(
        docs="the staff directory|our <phone list|staff list>|the company directory", title="Staff directory",
        items=full_names(rng, rng.randint(3, 5)), pronoun="",
        topics=[
            Topic("extension", "text", "", lambda r: f"extension {r.randint(200, 899)}", "the phone extension",
                  tells="{It} can be reached on {v}.|Call {it} on {v}.|{Its} desk phone is {v}.",
                  asks="What's {its} extension?|How do I reach {it} by phone?|Which extension does {it} have?|"
                       "What number do I dial for {it}?",
                  again="And what's the extension?|Which number do I dial?",
                  says="{It} is on {v}.|Dial {v}.|{Its} phone is {v}."),
            Topic("room", "text", "", lambda r: f"room {r.randint(0, 5)}.{r.randint(1, 30):02d}", "the room",
                  tells="{It} sits in {v}.|{Its} desk is in {v}.|You'll find {it} in {v}.",
                  asks="Where does {it} sit?|Which room is {it} in?|Where's {its} desk?|Where can I find {it}?",
                  again="And which room?|Where's the desk?",
                  says="{It} sits in {v}.|In {v}.|{Its} desk is in {v}."),
            Topic("start date", "date", "", a_day(2005, 2025), "the start date",
                  tells="{It} joined the company on {v}.|{It} has worked here since {v}.|{It} started with us on {v}.",
                  asks="When did {it} join the company?|Since when has {it} worked here?|When did {it} start?",
                  again="And when did they start?|Since when have they worked here?",
                  says="{It} joined on {v}.|Since {v}.|{It} started on {v}."),
            Topic("manager", "name", "", someone, "the manager",
                  tells="{It} reports to {v}.|{Its} manager is {v}.",
                  asks="Who does {it} report to?|Who's {its} manager?|Who is {it} answerable to?",
                  again="And who's the manager?|Who do they report to?",
                  says="{It} reports to {v}.|To {v}.|{Its} manager is {v}."),
            Topic("home office day", "text", "", one_of("on Mondays", "on Tuesdays", "on Wednesdays", "on Thursdays",
                                                       "on Fridays", "on Mondays and Fridays", "every other Friday",
                                                       "on Tuesdays and Thursdays"), "the home working day",
                  tells="{It} works from home {v}.|{It} is out of the office {v}, working from home.",
                  asks="When does {it} work from home?|Which day is {it} at home?|What days is {it} not in the office?",
                  again="And when do they work from home?|Which days are they at home?",
                  says="{It} works from home {v}.|{It} stays at home {v}.|From home {v}."),
            Topic("first aider", "yes", "", one_of(True, False), "the first aid training",
                  tells=("{It} is a trained first aider.|{It} holds the first aid certificate.",
                         "{It} is not on the first aid list.|{It} has no first aid training."),
                  asks="Is {it} a first aider?|Has {it} done the first aid course?|Can {it} give first aid?",
                  again="And are they a first aider?|Have they done the first aid course?",
                  says=("Yes, {it} is a trained first aider.|Yes, {it} holds the certificate.",
                        "No, {it} isn't a first aider.|No, {it} has no first aid training.")),
        ],
        asides=["Please keep this list inside the company.", "Reception can put any call through.",
                "Changes go to the office manager."])


@world
def api_reference(rng):
    paths = ["orders", "invoices", "customers", "products", "shipments", "payments", "users", "reports", "stock",
             "refunds"]
    return World(
        docs="the API <docs|documentation|reference>|our developer docs|the service documentation", title="API reference",
        items=[f"the /{p} endpoint" for p in rng.sample(paths, rng.randint(3, 4))],
        topics=[
            Topic("rate limit", "count", "request", between(10, 1200, 10), "the rate limit",
                  tells="{It} accepts up to {v} a minute.|At most {v} a minute may be sent to {it}.|"
                        "Rate limit for {it}: {v} per minute.",
                  asks="How many requests a minute does {it} allow?|What's the rate limit on {it}?|"
                       "How often can I call {it} each minute?",
                  again="And the rate limit?|How many requests a minute?",
                  says="{It} allows {v} a minute.|Up to {v} a minute.|The limit is {v} per minute."),
            Topic("timeout", "count", "second", between(5, 180, 5), "the timeout",
                  tells="Calls to {it} time out after {v}.|{It} gives up on a request after {v}.|"
                        "Requests that take longer than {v} are cut off by {it}.",
                  asks="When do calls to {it} time out?|What's the timeout on {it}?|How long does {it} wait before giving up?",
                  again="And the timeout?|How long before it gives up?",
                  says="{It} times out after {v}.|After {v}.|The timeout is {v}."),
            Topic("page size", "count", "record", between(20, 1000, 20), "the largest page size",
                  tells="{It} returns at most {v} per page.|A page from {it} holds up to {v}.",
                  asks="How many records does {it} return per page?|What's the largest page {it} gives?|"
                       "How many results come back from {it} at once?",
                  again="And how many records per page?|What's the largest page?",
                  says="{It} returns up to {v} per page.|At most {v} a page.|{v} per page."),
            Topic("added in", "text", "", lambda r: f"version {r.randint(1, 6)}.{r.randint(0, 9)}", "the first version",
                  tells="{It} was added in {v}.|{It} has been available since {v}.|{It} first appeared in {v}.",
                  asks="In which version was {it} added?|Since which version is {it} available?|When did {it} come in?",
                  again="And which version added it?|Since which version is it there?",
                  says="{It} came in {v}.|Since {v}.|It was added in {v}."),
            Topic("key", "yes", "", one_of(True, False), "anything about a key",
                  tells=("{It} needs an API key in the header.|Calls to {it} without a key are refused.",
                         "{It} is public and needs no key.|{It} can be called without an API key."),
                  asks="Do I need an API key for {it}?|Is a key needed for {it}?|Does {it} require a key?",
                  again="And does it need a key?|Do I need a key for it?",
                  says=("Yes, {it} needs an API key.|Yes, calls without a key are refused.",
                        "No, {it} needs no key.|No, it's public.")),
        ],
        asides=["All responses are in JSON.", "Errors carry a short message in plain text.",
                "Old versions stay online for a while after a new one comes out."])


@world
def support_plans(rng):
    tiers = rng.sample(["Bronze", "Silver", "Gold", "Platinum", "Basic", "Standard", "Premium", "Enterprise"], rng.randint(3, 4))
    return World(
        docs="the service level agreement|our SLA|the support <terms|agreement>", title="Service levels",
        items=[f"the {t} plan" for t in tiers],
        topics=[
            Topic("response time", "span", "hour", one_of(1, 2, 3, 4, 6, 8, 12, 16, 24, 36, 48, 72), "the response time",
                  tells="We answer a ticket within {v} under {it}.|{It} promises a first reply within {v}.|"
                        "A customer on {it} hears back from us in no more than {v}.",
                  asks="How fast do we answer tickets on {it}?|What response time does {it} promise?|"
                       "How long can a customer on {it} wait for a reply?",
                  again="And the response time?|How fast is the first reply?",
                  says="{It} promises a reply within {v}.|Within {v}.|The response time is {v}.",
                  sums={"begin": "a customer on {it} opens a ticket", "done": "the reply is due"}),
            Topic("uptime", "percent", "", one_of(*[F(x) for x in ("95", "96", "97", "97.5", "98", "98.5", "99", "99.5", "99.8", "99.9", "99.95", "99.99")]), "the uptime",
                  tells="{It} guarantees {v} uptime each month.|The service on {it} is up {v} of the time, or money comes back.",
                  asks="What uptime does {it} guarantee?|How much of the time is the service up on {it}?|"
                       "What availability do we promise on {it}?",
                  again="And the uptime?|What availability does it promise?",
                  says="{It} guarantees {v} uptime.|{v} of the time.|The guarantee is {v}."),
            Topic("plan price", "money", "", cents(20, 2500, 500), "the price",
                  tells="{It} is billed at {v} a month.|Customers pay {v} monthly for {it}.|{It} costs {v} per month.",
                  asks="What does {it} cost a month?|How much do customers pay for {it}?|What's the monthly price of {it}?",
                  again="And what does it cost?|How much a month?",
                  says="{It} costs {v} a month.|{v} a month.|Customers pay {v} monthly.", sums={"each": "month"}),
            Topic("support start", "time", "", a_time(5, 10, 30), "the start of support hours",
                  tells="Support on {it} starts at {v} each working day.|Phones for {it} are staffed from {v}.",
                  asks="From what time is support open on {it}?|When does support start for {it}?|"
                       "How early can a customer on {it} call us?",
                  again="And from what time is support open?|When does support start?",
                  says="Support on {it} starts at {v}.|From {v}.|The phones open at {v}."),
            Topic("phone support", "yes", "", one_of(True, False), "phone support",
                  tells=("{It} includes support by phone.|Customers on {it} may call our support line.",
                         "{It} offers support by email only.|{It} has no phone support."),
                  asks="Does {it} include phone support?|Can customers on {it} call us?|Is there phone support with {it}?",
                  again="And phone support?|Can they call us?",
                  says=("Yes, {it} includes phone support.|Yes, they can call.", "No, {it} is email only.|No, there's no phone support.")),
        ],
        asides=["Planned maintenance does not count against the guarantee.", "Tickets are opened through the customer portal.",
                "Response times are counted in working hours."],
        sign=rng.choice(["$", "€", "£"]))


@world
def training_courses(rng):
    return World(
        docs="the training <catalogue|programme>|our course list|the training brochure", title="Training courses",
        items=[f"the {c} course" for c in rng.sample(["forklift", "first aid", "fire warden", "spreadsheet", "negotiation",
                                                       "welding", "food hygiene", "project management", "public speaking",
                                                       "bookkeeping", "customer service"], rng.randint(3, 5))],
        topics=[
            Topic("course length", "span", "day", between(1, 8), "the length",
                  tells="{It} lasts {v}.|{It} runs over {v}.|Plan for {v} away from your desk for {it}.",
                  asks="How long is {it}?|How many days does {it} take?|How long will I be away for {it}?",
                  again="And how long is it?|How many days does it take?",
                  says="{It} lasts {v}.|It takes {v}.|{v}."),
            Topic("fee", "money", "", cents(60, 1800, 1000), "the fee",
                  tells="A place on {it} costs {v}.|The fee for {it} is {v} per person.|{It} is charged at {v} a head.",
                  asks="What does a place on {it} cost?|How much is {it} per person?|What's the fee for {it}?",
                  again="And what does a place cost?|How much per person?",
                  says="A place on {it} costs {v}.|{v} per person.|The fee is {v}.", sums={"each": "place"}),
            Topic("group size", "count", "participant", between(4, 30), "the largest group",
                  tells="{It} takes at most {v}.|No more than {v} can join {it}.|Groups on {it} are kept to {v}.",
                  asks="How many people can join {it}?|What's the largest group for {it}?|How many places does {it} have?",
                  again="And how many can join?|What's the largest group?",
                  says="{It} takes up to {v}.|At most {v}.|Groups are kept to {v}.", sums={"fits": "participant", "lots": "group"}),
            Topic("trainer", "name", "", someone, "the trainer",
                  tells="{It} is taught by {v}.|{v} gives {it}.|Trainer: {v}.",
                  asks="Who teaches {it}?|Who gives {it}?|Who's the trainer on {it}?",
                  again="And who teaches it?|Who's the trainer?",
                  says="{v} teaches {it}.|That's {v}.|{It} is given by {v}."),
            Topic("certificate validity", "span", "year", between(1, 10), "the certificate's validity",
                  tells="The certificate from {it} stays valid for {v}.|After {it} you hold a certificate good for {v}.",
                  asks="How long is the certificate from {it} valid?|For how many years does {it} count?|"
                       "When do I have to redo {it}?",
                  again="And how long is the certificate valid?|For how long does it count?",
                  says="The certificate is valid for {v}.|For {v}.|It counts for {v}.",
                  sums={"start": "I passed {it}", "end": "the certificate runs out"}),
            Topic("next date", "date", "", a_day(2026, 2027), "the next date",
                  tells="{It} next runs on {v}.|The next group for {it} starts on {v}.",
                  asks="When does {it} run next?|When's the next date for {it}?|When can I next take {it}?",
                  again="And when does it run next?|When's the next one?",
                  says="{It} next runs on {v}.|On {v}.|The next one starts on {v}."),
        ],
        asides=["Lunch is provided on every course.", "Sign up through your team lead.", "Bring a pen and your staff card."],
        sign=rng.choice(["$", "€", "£"]))


@world
def company_cars(rng):
    return World(
        docs="the fleet <list|register>|our company car list|the car pool sheet", title="Company cars",
        items=[f"the {n}" for n in models(rng, rng.randint(3, 5))],
        topics=[
            Topic("driver", "name", "", someone, "the driver",
                  tells="{It} is assigned to {v}.|{v} drives {it}.|Keys for {it}: {v}.",
                  asks="Who drives {it}?|Who has {it}?|Who's {it} assigned to?|Whose car is {it}?",
                  again="And who drives it?|Who has it?",
                  says="{It} is assigned to {v}.|{v} has it.|{v} drives {it}."),
            Topic("next inspection", "date", "", a_day(2026, 2028), "the next inspection date",
                  tells="{It} is due for inspection on {v}.|Book {it} in for its inspection by {v}.|"
                        "Next roadworthiness check for {it}: {v}.",
                  asks="When is {it} due for inspection?|When does {it} need its next check?|By when must {it} be inspected?",
                  again="And when is it due for inspection?|When's the next check?",
                  says="{It} is due on {v}.|By {v}.|The next inspection is on {v}."),
            Topic("mileage", "measure", "km", between(2000, 240000, 100), "the mileage",
                  tells="{It} had {v} on the clock at the last check.|Odometer of {it}: {v}.|{It} has done {v}.",
                  asks="How many kilometres has {it} done?|What's the mileage on {it}?|How far has {it} been driven?",
                  again="And how many kilometres has it done?|What's on the clock?",
                  says="{It} has done {v}.|{v} on the clock.|The mileage is {v}."),
            Topic("tank size", "measure", "litres", between(35, 90), "the tank size",
                  tells="{It} holds {v} of fuel.|{Its} tank takes {v}.",
                  asks="How much fuel does {it} hold?|How big is the tank on {it}?|How many litres go into {it}?",
                  again="And how big is the tank?|How much fuel does it take?",
                  says="{It} holds {v}.|The tank takes {v}.|{v}."),
            Topic("parking space", "text", "", lambda r: f"bay {r.randint(1, 60)}", "the parking space",
                  tells="{It} is parked in {v}.|{Its} space in the yard is {v}.|Leave {it} in {v}.",
                  asks="Where is {it} parked?|Which bay is {it} in?|Where do I leave {it}?",
                  again="And where is it parked?|Which bay?",
                  says="{It} is in {v}.|In {v}.|Leave it in {v}."),
            Topic("tow bar", "yes", "", one_of(True, False), "anything about a tow bar",
                  tells=("{It} has a tow bar.|{It} is fitted with a tow bar for the trailer.",
                         "{It} has no tow bar.|{It} cannot pull the trailer: it has no tow bar."),
                  asks="Does {it} have a tow bar?|Can {it} pull the trailer?|Is {it} fitted with a tow bar?",
                  again="And does it have a tow bar?|Can it pull the trailer?",
                  says=("Yes, {it} has a tow bar.|Yes, it can pull the trailer.", "No, {it} has no tow bar.|No, it can't pull the trailer.")),
        ],
        asides=["Report any damage on the day it happens.", "Fuel cards stay in the glove box.", "Private trips need approval."])


@world
def meeting_rooms(rng):
    floors = ["ground", "first", "second", "third", "fourth", "fifth"]
    return World(
        docs="the room booking <guide|rules>|our meeting room list|the facilities guide", title="Meeting rooms",
        items=[f"the {n} room" for n in rng.sample(["Juniper", "Heron", "Willow", "Granite", "Lighthouse", "Orchard",
                                                    "Saffron", "Fjord", "Beacon", "Clover", "Atlas"], rng.randint(3, 4))],
        topics=[
            Topic("number of seats", "count", "seat", between(4, 60, 2), "the number of seats",
                  tells="{It} has {v} around one table.|There are {v} in {it}.|{It} is set up with {v}.",
                  asks="How many people fit in {it}?|How many seats does {it} have?|How big a group can meet in {it}?",
                  again="And how many does it seat?|How many seats?",
                  says="{It} has {v}.|There are {v}.|{v}, all at one table.", sums={"fits": "attendee"}),
            Topic("floor", "text", "", lambda r: f"on the {r.choice(floors)} floor, {r.choice(['north', 'south', 'east', 'west'])} wing",
                  "the location",
                  tells="{It} is {v}.|Find {it} {v}.|You reach {it} by the main stairs; it is {v}.",
                  asks="Where is {it}?|Which floor is {it} on?|How do I find {it}?",
                  again="And where is it?|Which floor?",
                  says="{It} is {v}.|It's {v}.|You'll find it {v}."),
            Topic("hourly rate", "money", "", cents(5, 120, 500), "the hourly rate",
                  tells="Outside groups pay {v} an hour for {it}.|{It} is let at {v} per hour.|"
                        "Hiring {it} costs {v} for each hour.",
                  asks="What does {it} cost to hire?|How much is {it} per hour?|What's the rate for {it}?",
                  again="And what does it cost an hour?|What's the rate?",
                  says="{It} costs {v} an hour.|{v} per hour.|The rate is {v} an hour.", sums={"each": "hour"}),
            Topic("screen", "yes", "", one_of(True, False), "anything about a screen",
                  tells=("{It} has a large screen for presentations.|A screen and a camera are fitted in {it}.",
                         "{It} has no screen; bring a projector if you need one.|There is no screen in {it}."),
                  asks="Is there a screen in {it}?|Can I show slides in {it}?|Does {it} have a screen?",
                  again="And is there a screen?|Can I show slides there?",
                  says=("Yes, {it} has a screen.|Yes, there's a screen.", "No, {it} has no screen.|No, you'd need to bring a projector.")),
            Topic("last booking", "time", "", a_time(16, 23, 30), "the latest time a booking can end",
                  tells="Bookings of {it} must end by {v}.|{It} can be booked until {v}.|{It} is locked at {v}.",
                  asks="Until what time can I book {it}?|How late can a meeting run in {it}?|When does {it} close?",
                  again="And until when can I book it?|How late can a meeting run?",
                  says="{It} can be booked until {v}.|Until {v}.|Meetings must end by {v}."),
            Topic("key holder", "name", "", someone, "the key holder",
                  tells="The key to {it} is kept by {v}.|{v} opens {it} on request.|For access to {it} ask {v}.",
                  asks="Who has the key to {it}?|Who opens {it}?|Who do I ask to get into {it}?",
                  again="And who has the key?|Who opens it?",
                  says="{v} has the key.|Ask {v}.|{v} opens {it}."),
        ],
        asides=["Leave the room as you found it.", "Coffee can be ordered from the kitchen.", "Book at least a day ahead."],
        sign=rng.choice(["$", "€", "£"]))


@world
def print_shop(rng):
    things = rng.sample(["flyer", "poster", "business card", "banner", "postcard", "brochure", "sticker", "calendar",
                         "letterhead", "menu card"], 5)
    lines = rng.sample(["Classic", "Premium", "Eco", "Studio", "Express", "Gallery", "Linen", "Matte"], 5)
    return World(
        docs="the print shop <price list|prices>|the printer's price list|our print <quote|price sheet>", title="Print price list",
        items=[f"the {a} {b}" for a, b in zip(lines, things)][:rng.randint(3, 5)],
        topics=[
            Topic("price per copy", "money", "", lambda r: F(r.randrange(10, 1500, 5), 100), "the price per copy",
                  tells="{It} is {v} a copy.|Each copy of {it} comes to {v}.|We print {it} at {v} apiece.",
                  asks="What does one copy of {it} cost?|How much is {it} per copy?|What's {it} per copy?",
                  again="And how much per copy?|What does one cost?",
                  says="{It} is {v} a copy.|{v} each.|One copy costs {v}.", sums={"each": "copy"}),
            Topic("turnaround", "span", "day", between(1, 15), "the turnaround",
                  tells="{It} is ready {v} after the artwork is approved.|Allow {v} for {it}.|Turnaround for {it}: {v}.",
                  asks="How long does {it} take to print?|What's the turnaround on {it}?|How soon is {it} ready?",
                  again="And how long does it take?|How soon is it ready?",
                  says="{It} takes {v}.|Allow {v}.|It's ready after {v}.", sums={"start": "I approve the artwork for {it}", "end": "it is ready"}),
            Topic("paper", "text", "", lambda r: f"{r.choice([90, 115, 130, 170, 250, 300, 350, 400])} gsm "
                                                 f"{r.choice(['gloss', 'silk', 'matt', 'recycled', 'uncoated'])} paper",
                  "the paper",
                  tells="{It} is printed on {v}.|We use {v} for {it}.|Stock for {it}: {v}.",
                  asks="What paper is {it} printed on?|Which stock is used for {it}?|What kind of paper is {it} on?",
                  again="And what paper is it on?|Which stock?",
                  says="{It} is on {v}.|It's printed on {v}.|{v}."),
            Topic("minimum run", "count", "copy", between(10, 500, 10), "the minimum run",
                  tells="The smallest run of {it} is {v}.|{It} is printed in runs of at least {v}.|"
                        "We do not print fewer than {v} of {it}.",
                  asks="How many copies of {it} must I order at least?|What's the fewest copies of {it} I can order?|"
                       "What's the minimum run for {it}?",
                  again="And the smallest run?|What's the fewest I can order?",
                  says="At least {v}.|The minimum run is {v}.|No fewer than {v}."),
            Topic("width", "measure", "cm", between(5, 120), "the width",
                  tells="{It} measures {v} across.|{It} is {v} wide.|The width of {it} is {v}.",
                  asks="How wide is {it}?|What's the width of {it}?|How many centimetres across is {it}?",
                  again="And how wide is it?|What's its width?",
                  says="{It} is {v} wide.|{v} across.|The width is {v}."),
            Topic("double-sided", "yes", "", one_of(True, False), "double-sided printing",
                  tells=("{It} can be printed on both sides.|We print {it} double-sided at no extra cost.",
                         "{It} is printed on one side only.|{It} is single-sided."),
                  asks="Can {it} be printed on both sides?|Does {it} come double-sided?|Is {it} printed on both sides?",
                  again="And can it be double-sided?|Both sides?",
                  says=("Yes, {it} can be printed on both sides.|Yes, double-sided is possible.",
                        "No, {it} is single-sided only.|No, one side only.")),
        ],
        asides=["Prices are for print-ready files.", "Proofs are sent by email.", "Rush jobs are quoted on request."],
        sign=rng.choice(["$", "€", "£"]))


@world
def lab_samples(rng):
    return World(
        docs="the lab <register|log>|our sample records|the lab book", title="Sample register",
        items=[f"sample {c}" for c in rng.sample([f"{a}-{n}" for a in "AKLRTW" for n in range(110, 990, 7)], rng.randint(3, 5))],
        topics=[
            Topic("material", "text", "", one_of("river water", "topsoil", "well water", "grain dust", "pond mud", "leaf litter",
                                                "clay", "beach sand", "rainwater", "garden compost", "barley", "tree bark",
                                                "beeswax", "wool fibre", "chalk"), "the material",
                  tells="{It} is {v}.|{It} consists of {v}.|Material of {it}: {v}.",
                  asks="What is {it}?|What material is {it}?|What's in {it}?",
                  again="And what is it?|What material?",
                  says="{It} is {v}.|It's {v}.|{It} consists of {v}."),
            Topic("date collected", "date", "", a_day(2024, 2025), "the collection date",
                  tells="{It} was taken on {v}.|{It} was collected in the field on {v}.|Collected: {v}.",
                  asks="When was {it} taken?|On what date was {it} collected?|When did {it} come in from the field?",
                  again="And when was it taken?|On what date was it collected?",
                  says="{It} was taken on {v}.|On {v}.|It was collected on {v}."),
            Topic("analyst", "name", "", someone, "the analyst",
                  tells="{It} is being tested by {v}.|{v} is in charge of {it}.|Analyst on {it}: {v}.",
                  asks="Who is testing {it}?|Who's in charge of {it}?|Which analyst has {it}?",
                  again="And who's testing it?|Who has it?",
                  says="{v} is testing {it}.|That's {v}.|{v} has it."),
            Topic("weight", "measure", "g", between(5, 500, 5), "the weight",
                  tells="{It} weighs {v}.|We received {v} of {it}.|The jar with {it} holds {v}.",
                  asks="How much of {it} do we have?|What does {it} weigh?|How many grams is {it}?",
                  again="And how much of it do we have?|What does it weigh?",
                  says="You have {v} of {it}.|{It} weighs {v}.|{v} in the jar."),
            Topic("storage temperature", "count", "degree", between(2, 25), "the storage temperature",
                  tells="Keep {it} at {v}.|{It} is stored at {v}.|{It} must not be warmer than {v}.",
                  asks="At what temperature is {it} kept?|How cold must {it} be stored?|What's the storage temperature of {it}?",
                  again="And at what temperature is it kept?|How cold must it be?",
                  says="{It} is kept at {v}.|At {v}.|Store it at {v}."),
            Topic("testing time", "span", "day", between(2, 30), "the time until the result",
                  tells="The result for {it} is due {v} after it arrives.|Testing {it} takes {v}.",
                  asks="How long until the result for {it} is in?|How many days does testing {it} take?|"
                       "How long will {it} take to test?",
                  again="And how long until the result?|How many days does testing take?",
                  says="Testing {it} takes {v}.|The result is due after {v}.|{v}.",
                  sums={"start": "{it} arrived at the lab", "end": "the result is due"}),
        ],
        asides=["Label every tube before it goes in the fridge.", "Wear gloves when you handle samples.",
                "Results are entered in the register on the day they are known."])


@world
def order_book(rng):
    return World(
        docs="the order book|our <order|sales> records|the dispatch log", title="Order book",
        items=codes(rng, rng.randint(3, 5), "order", 1000, 9999),
        topics=[
            Topic("customer", "name", "", someone, "the customer",
                  tells="{It} was placed by {v}.|{v} placed {it}.|Customer on {it}: {v}.",
                  asks="Who placed {it}?|Whose order is {it}?|Which customer is {it} for?",
                  again="And who placed it?|Whose order is it?",
                  says="{It} was placed by {v}.|The customer is {v}.|{v} placed it."),
            Topic("order total", "money", "", cents(15, 4000, 5), "the total",
                  tells="{It} comes to {v} with tax.|The invoice for {it} is {v}.|{It} totals {v}.",
                  asks="What does {it} come to?|How much is {it} worth?|What's the total of {it}?",
                  again="And what does it come to?|What's the total?",
                  says="{It} comes to {v}.|The total is {v}.|{v} with tax."),
            Topic("delivery date", "date", "", a_day(2026, 2027), "the delivery date",
                  tells="{It} is to be delivered on {v}.|We promised {it} for {v}.|{It} ships out on {v}.",
                  asks="When does {it} go out?|When is {it} delivered?|What date did we promise {it} for?",
                  again="And when does it go out?|When is it delivered?",
                  says="{It} goes out on {v}.|On {v}.|It was promised for {v}."),
            Topic("number of parcels", "count", "parcel", between(1, 24), "the number of parcels",
                  tells="{It} is packed in {v}.|{It} leaves the warehouse as {v}.|{It} goes out in {v}.",
                  asks="How many parcels is {it}?|In how many parcels does {it} ship?|How many boxes go out for {it}?",
                  again="And how many parcels?|In how many boxes does it ship?",
                  says="{It} is {v}.|It goes out in {v}.|{v}."),
            Topic("shipping weight", "measure", "kg", tenths(1, 180), "the shipping weight",
                  tells="{It} weighs {v} in all.|Total weight of {it}: {v}.|{It} comes to {v} on the scale.",
                  asks="How heavy is {it}?|What does {it} weigh altogether?|What's the shipping weight of {it}?",
                  again="And how heavy is it?|What does it weigh?",
                  says="{It} weighs {v}.|{v} in all.|It comes to {v}."),
            Topic("paid", "yes", "", one_of(True, False), "the payment",
                  tells=("{It} has been paid in full.|Payment for {it} came in.",
                         "{It} is still unpaid.|No payment has come in for {it} yet."),
                  asks="Has {it} been paid?|Did the money for {it} come in?|Is {it} paid for?",
                  again="And has it been paid?|Did the money come in?",
                  says=("Yes, {it} has been paid.|Yes, the money came in.", "No, {it} is still unpaid.|No, nothing has come in yet.")),
        ],
        asides=["Orders are packed in the order they come in.", "Every parcel carries the order number.",
                "Returns are booked as new entries."],
        sign=rng.choice(["$", "€", "£"]))


@world
def grant_schemes(rng):
    return World(
        docs="the grant <guide|overview>|our funding notes|the list of grants", title="Grants",
        items=[f"the {n}" for n in rng.sample(["Greenway Fund", "Small Workshop Grant", "Harbour Trust award", "Makers' Fund",
                                               "Rural Shops Grant", "Clean Energy bursary", "Apprentice Fund",
                                               "Heritage Crafts award", "Start-Up Grant"], rng.randint(3, 5))],
        topics=[
            Topic("maximum award", "money", "", lambda r: r.randrange(2, 150) * 500, "the largest award",
                  tells="{It} pays out at most {v}.|Awards from {it} go up to {v}.|"
                        "The ceiling for {it} is {v} per applicant.",
                  asks="How much can we get from {it}?|What's the most {it} pays?|What's the largest award under {it}?",
                  again="And how much can we get?|What's the most it pays?",
                  says="{It} pays up to {v}.|At most {v}.|The ceiling is {v}."),
            Topic("closing date", "date", "", a_day(2026, 2027), "the closing date",
                  tells="Applications for {it} close on {v}.|{It} accepts applications until {v}.|Closing date: {v}.",
                  asks="When does {it} close?|What's the deadline for {it}?|By when must we apply for {it}?",
                  again="And when does it close?|What's the deadline?",
                  says="{It} closes on {v}.|Apply by {v}.|The deadline is {v}."),
            Topic("own share", "percent", "", between(10, 60, 5), "the own contribution",
                  tells="The applicant pays {v} of the costs under {it}.|{It} expects you to fund {v} yourself.|"
                        "{It} needs an own share of {v}.",
                  asks="How much of the cost do we pay ourselves under {it}?|What share do we cover with {it}?|"
                       "What own share does {it} ask for?",
                  again="And how much do we pay ourselves?|What own share does it ask?",
                  says="You pay {v} yourselves.|{It} asks for {v}.|The own share is {v}.", sums={"of": "the cost of our project"}),
            Topic("adviser", "name", "", someone, "the adviser",
                  tells="Questions on {it} go to {v}.|{v} advises on {it}.|Speak to {v} about {it}.",
                  asks="Who can help with {it}?|Who advises on {it}?|Who do I talk to about {it}?",
                  again="And who advises on it?|Who do I talk to?",
                  says="{v} advises on {it}.|Talk to {v}.|That's {v}."),
            Topic("funding period", "span", "month", one_of(3, 6, 9, 12, 15, 18, 24, 30, 36, 48), "the funding period",
                  tells="{It} funds work for {v}.|Money from {it} must be spent within {v}.|{It} covers a period of {v}.",
                  asks="How long does {it} fund us for?|Over how many months does {it} run?|How long do we have to spend {it}?",
                  again="And how long does it run?|For how many months?",
                  says="{It} runs for {v}.|For {v}.|The money must be spent within {v}.",
                  sums={"start": "the money from {it} came in", "end": "the money must be spent"}),
            Topic("partner needed", "yes", "", one_of(True, False), "the rule on partners",
                  tells=("{It} is only open to projects with a partner.|Applicants to {it} must name a partner firm.",
                         "{It} is open to single applicants.|No partner is needed for {it}."),
                  asks="Do we need a partner for {it}?|Must we find a partner to apply for {it}?|Does {it} require a partner?",
                  again="And do we need a partner?|Is a partner required?",
                  says=("Yes, {it} needs a partner.|Yes, you have to name a partner firm.",
                        "No, {it} needs no partner.|No, you can apply on your own.")),
        ],
        asides=["Late applications are not read.", "Keep every receipt for the final report.", "Decisions are sent by letter."],
        sign=rng.choice(["$", "€", "£"]))


@world
def conference_programme(rng):
    topics_ = rng.sample(["soil sensors", "rainwater tanks", "solar roofs", "small dairies", "timber frames",
                          "bee keeping", "repair cafés", "cargo bikes", "seed banks", "wool dyeing", "vertical farms"], 4)
    return World(
        docs="the conference programme|the <programme|schedule>|our conference booklet", title="Conference programme",
        items=(["the keynote"] + [f"the talk on {t}" for t in topics_])[:rng.randint(3, 5)],
        topics=[
            Topic("start time", "time", "", a_time(8, 18, 15), "the start time",
                  tells="{It} begins at {v}.|{It} is on at {v}.|{It} opens its session at {v}.",
                  asks="What time does {it} start?|When is {it} on?|When does {it} begin?",
                  again="And when does it start?|What time is it on?",
                  says="{It} starts at {v}.|At {v}.|It's on at {v}."),
            Topic("length", "span", "minute", between(15, 120, 5), "the length",
                  tells="{It} runs for {v}.|Allow {v} for {it}, questions included.|{It} has a slot of {v}.",
                  asks="How long is {it}?|How long does {it} go on?|How many minutes is {it}?",
                  again="And how long is it?|How long does it go on?",
                  says="{It} runs for {v}.|{v}, questions included.|It lasts {v}.",
                  sums={"begin": "{it} starts", "done": "it is over"}),
            Topic("hall", "text", "", lambda r: f"{r.choice(['Hall', 'Room', 'Studio'])} {r.choice('ABCDEFGH')}", "the hall",
                  tells="{It} takes place in {v}.|Go to {v} for {it}.|{It} will be held in {v}.",
                  asks="Where is {it}?|Which hall is {it} in?|Where do I go for {it}?",
                  again="And where is it?|Which hall?",
                  says="{It} is in {v}.|Go to {v}.|In {v}."),
            Topic("speaker", "name", "", someone, "the speaker",
                  tells="{It} is given by {v}.|{v} gives {it}.|Speaker: {v}.",
                  asks="Who gives {it}?|Who's speaking at {it}?|Who is the speaker for {it}?",
                  again="And who gives it?|Who's speaking?",
                  says="{v} gives {it}.|{It} is given by {v}.|The speaker is {v}."),
            Topic("number of seats", "count", "person", between(30, 600, 10), "the number of seats",
                  tells="{It} has room for {v}.|Up to {v} can attend {it}.|Seating for {it}: {v}.",
                  asks="How many seats are there for {it}?|How many people can attend {it}?|How big is the room for {it}?",
                  again="And how many seats?|How many people can attend?",
                  says="There's room for {v}.|Up to {v} can attend.|{It} has room for {v}.", sums={"fits": "visitor"}),
            Topic("recorded", "yes", "", one_of(True, False), "anything about a recording",
                  tells=("{It} will be filmed and put online.|A recording of {it} will be available.",
                         "{It} will not be recorded.|There will be no recording of {it}."),
                  asks="Will {it} be recorded?|Can I watch {it} later?|Is {it} filmed?",
                  again="And will it be recorded?|Can I watch it later?",
                  says=("Yes, {it} will be recorded.|Yes, you can watch it later.",
                        "No, {it} won't be recorded.|No, there's no recording.")),
        ],
        asides=["Badges must be worn at all times.", "Lunch is served in the foyer.", "The programme may change at short notice."])


@world
def shift_plan(rng):
    return World(
        docs="the shift plan|our <rota|shift schedule>|the plant rota", title="Shift plan",
        items=[f"the {s} shift" for s in rng.sample(["red", "blue", "green", "yellow", "white", "orange", "grey"],
                                                     rng.randint(3, 4))],
        topics=[
            Topic("start time", "time", "", a_time(0, 24, 30), "the start time",
                  tells="Workers on {it} clock in at {v}.|{It} begins at {v} sharp.|Handover to {it} is at {v}.",
                  asks="When does {it} start?|What time do I clock in for {it}?|When is handover to {it}?",
                  again="And when does it start?|What time do I clock in?",
                  says="{It} starts at {v}.|Clock in at {v}.|At {v}."),
            Topic("shift length", "span", "hour", lambda r: F(r.randint(8, 24), 2), "the length",
                  tells="{It} lasts {v}, breaks included.|{It} is a stretch of {v}.|Staff on {it} work {v}.",
                  asks="How long is {it}?|How many hours is {it}?|How long do I work on {it}?",
                  again="And how long is it?|How many hours?",
                  says="{It} lasts {v}.|You work {v}.|{v}, breaks included.",
                  sums={"begin": "I start {it}", "done": "it ends"}),
            Topic("supervisor", "name", "", someone, "the supervisor",
                  tells="{It} is run by {v}.|{v} supervises {it}.|Supervisor on {it}: {v}.",
                  asks="Who supervises {it}?|Who's in charge on {it}?|Who runs {it}?",
                  again="And who supervises it?|Who's in charge?",
                  says="{v} supervises {it}.|{v} runs it.|That's {v}."),
            Topic("crew size", "count", "person", between(2, 40), "the crew size",
                  tells="{It} is staffed by {v}.|{v} are rostered on {it}.|{It} needs a crew of {v}.",
                  asks="How many people work {it}?|How big is the crew on {it}?|How many are rostered on {it}?",
                  again="And how many people work it?|How big is the crew?",
                  says="{It} has {v}.|{v} are rostered.|A crew of {v}."),
            Topic("extra pay", "percent", "", between(5, 60, 5), "the extra pay",
                  tells="{It} pays {v} on top of the base rate.|Hours on {it} earn a bonus of {v}.",
                  asks="How much extra does {it} pay?|What's the bonus for {it}?|What do I get on top for {it}?",
                  again="And how much extra does it pay?|What's the bonus?",
                  says="{It} pays {v} extra.|{v} on top.|The bonus is {v}.", sums={"of": "the base pay for the shift"}),
            Topic("break length", "span", "minute", between(10, 75, 5), "the length of the break",
                  tells="{It} has a break of {v}.|The break on {it} is {v}.|Workers on {it} stop for {v} halfway.",
                  asks="How long is the break on {it}?|How much break do I get on {it}?|How long do we stop on {it}?",
                  again="And how long is the break?|How long do we stop?",
                  says="The break is {v}.|You get {v}.|{It} has a break of {v}."),
        ],
        asides=["Swaps must be agreed with the supervisor.", "Sign the sheet when you arrive.", "The canteen is open on every shift."])


@world
def farm_fields(rng):
    return World(
        docs="the farm <field book|records>|our field notes|the cropping plan", title="Field book",
        items=[f"the {n}" for n in rng.sample(["Long Meadow", "Mill Field", "Top Paddock", "Brook Field", "Stony Acre",
                                               "Church Field", "Windmill Ground", "Hollow Field", "Ash Meadow", "Far Leas"],
                                              rng.randint(3, 5))],
        topics=[
            Topic("area", "measure", "hectares", tenths(1, 45), "the area",
                  tells="{It} covers {v}.|{It} is {v} in size.|Area of {it}: {v}.",
                  asks="How big is {it}?|How many hectares is {it}?|What's the area of {it}?|How large is {it}?",
                  again="And how big is it?|How many hectares?",
                  says="{It} covers {v}.|It's {v}.|{v}."),
            Topic("crop", "text", "", one_of("winter wheat", "spring barley", "oats", "oilseed rape", "potatoes", "sugar beet",
                                            "field beans", "clover ley", "rye", "linseed", "maize", "grass for hay", "peas"),
                  "the crop",
                  tells="{It} is down to {v} this year.|This season {it} carries {v}.|We grow {v} in {it}.",
                  asks="What's growing in {it}?|What crop is in {it} this year?|What did we plant in {it}?",
                  again="And what's growing there?|What crop is in it?",
                  says="{It} has {v} this year.|It's {v}.|You grow {v} there."),
            Topic("sowing date", "date", "", a_day(2024, 2025), "the sowing date",
                  tells="{It} was sown on {v}.|Drilling of {it} finished on {v}.",
                  asks="When was {it} sown?|On what date did we drill {it}?|When did sowing finish in {it}?",
                  again="And when was it sown?|When did we drill it?",
                  says="{It} was sown on {v}.|On {v}.|Sowing finished on {v}."),
            Topic("expected yield", "measure", "tonnes", tenths(1, 12), "the expected yield per hectare",
                  tells="We expect {v} a hectare from {it}.|{It} should bring in about {v} per hectare.|"
                        "Forecast yield for {it}: {v} a hectare.",
                  asks="What yield do we expect from {it}?|How much per hectare will {it} give?|"
                       "What's the forecast harvest per hectare for {it}?",
                  again="And the expected yield?|How much per hectare?",
                  says="About {v} a hectare from {it}.|{It} should give {v} per hectare.|The forecast is {v} a hectare."),
            Topic("worked by", "name", "", someone, "the farmer",
                  tells="{It} is worked by {v}.|{v} looks after {it}.",
                  asks="Who works {it}?|Who looks after {it}?|Whose job is {it}?",
                  again="And who works it?|Who looks after it?",
                  says="{v} works {it}.|{v} looks after it.|That's {v}."),
            Topic("irrigated", "yes", "", one_of(True, False), "irrigation",
                  tells=("{It} has irrigation pipes laid.|{It} can be watered from the reservoir.",
                         "{It} is not irrigated.|{It} relies on rain alone."),
                  asks="Is {it} irrigated?|Can we water {it}?|Does {it} have irrigation?",
                  again="And is it irrigated?|Can we water it?",
                  says=("Yes, {it} is irrigated.|Yes, it can be watered.", "No, {it} relies on rain.|No, it isn't irrigated.")),
        ],
        asides=["Gates must be shut behind you.", "Spraying is noted in the spray log.", "Hedges are cut after the harvest."])


@world
def farm_animals(rng):
    kind, lo, hi, feed = rng.choice([("goat", 30, 110, 3), ("sheep", 40, 140, 3), ("cow", 380, 900, 25), ("pony", 150, 400, 10),
                                     ("donkey", 160, 420, 9), ("pig", 60, 320, 5), ("llama", 90, 210, 4)])
    names = rng.sample(["Bramble", "Clover", "Juno", "Pepper", "Thistle", "Hazel", "Moss", "Barley", "Fern", "Nutmeg",
                        "Biscuit", "Rowan"], rng.randint(3, 5))
    return World(
        docs="the herd book|our animal records|the farm register", title=f"{cap(kind)} register",
        items=names, pronoun="",
        topics=[
            Topic("weight", "measure", "kg", between(lo, hi), "the weight",
                  tells="{It} weighed {v} at the last weighing.|{It} came to {v} on the scale.|Weight of {it}: {v}.",
                  asks="How heavy is {it}?|What does {it} weigh?|How much did {it} weigh last time?",
                  again="And how heavy?|What does that one weigh?",
                  says="{It} weighs {v}.|{v} at the last weighing.|{It} came to {v}."),
            Topic("born", "date", "", a_day(2012, 2025), "the date of birth",
                  tells="{It} was born on {v}.|{It} came into the world on {v}.|Born: {v}.",
                  asks="When was {it} born?|What's {its} date of birth?|On what date was {it} born?",
                  again="And when was that one born?|What's the date of birth?",
                  says="{It} was born on {v}.|On {v}.|{Its} birthday is {v}."),
            Topic("daily feed", "measure", "kg", lambda r: F(r.randint(5, feed * 10), 10), "the daily feed",
                  tells="{It} gets {v} of feed a day.|Feed {it} {v} daily.|Daily ration for {it}: {v}.",
                  asks="How much does {it} eat a day?|How much feed does {it} get?|What's {its} daily ration?",
                  again="And how much feed a day?|What's the daily ration?",
                  says="{It} gets {v} a day.|{v} of feed daily.|Feed {it} {v} a day."),
            Topic("ear tag", "text", "", lambda r: f"tag {r.choice('ABCDEFGH')}{r.randint(1000, 9999)}", "the ear tag",
                  tells="{It} wears {v}.|{It} is registered under {v}.|{Its} ear carries {v}.",
                  asks="What's {its} tag number?|Which tag does {it} wear?|Under which tag is {it} registered?",
                  again="And the tag number?|Which tag?",
                  says="{It} wears {v}.|{It} has {v}.|It's {v}."),
            Topic("keeper", "name", "", someone, "the keeper",
                  tells="{It} is in the care of {v}.|{v} feeds and checks {it}.|Keeper of {it}: {v}.",
                  asks="Who looks after {it}?|Who's {its} keeper?|Who feeds {it}?",
                  again="And who looks after that one?|Who feeds it?",
                  says="{v} looks after {it}.|{v} is the keeper.|That's {v}."),
            Topic("halter-trained", "yes", "", one_of(True, False), "the halter training",
                  tells=("{It} is halter-trained and leads well.|{It} walks on a halter.",
                         "{It} has not been halter-trained.|{It} will not walk on a halter yet."),
                  asks="Is {it} halter-trained?|Can {it} be led on a halter?|Will {it} walk on a halter?",
                  again="And is that one halter-trained?|Can it be led?",
                  says=("Yes, {it} is halter-trained.|Yes, {it} leads well.", "No, {it} isn't halter-trained.|No, not yet.")),
        ],
        asides=[f"Every {kind} on the farm is listed here.", "Visitors must not feed the animals.", "Water troughs are checked twice a day.", "Sick animals go to the end pen."])


@world
def bakery_wholesale(rng):
    return World(
        docs="the bakery's <wholesale|trade> sheet|the trade price list|our bakery order sheet", title="Wholesale sheet",
        items=[f"the {n}" for n in rng.sample(["sourdough loaf", "cardamom bun", "rye roll", "cinnamon twist", "seeded baguette",
                                               "almond croissant", "spelt loaf", "cheese scone", "fruit bun", "olive focaccia"],
                                              rng.randint(3, 5))],
        topics=[
            Topic("tray price", "money", "", cents(6, 60, 50), "the trade price per tray",
                  tells="{It} goes to the trade at {v} a tray.|Trade price for {it}: {v} per tray.|"
                        "Cafés pay {v} per tray for {it}.",
                  asks="What do cafés pay per tray for {it}?|What's the trade price of {it}?|How much is {it} wholesale, per tray?",
                  again="And the price per tray?|What does a tray cost?",
                  says="{It} is {v} a tray.|{v} per tray.|A full tray costs {v}.", sums={"each": "tray"}),
            Topic("pieces per tray", "count", "piece", between(6, 40), "the number on a tray",
                  tells="{It} is baked {v} to a tray.|We pack {it} {v} to a tray.|Trays for {it} are filled with {v} each.",
                  asks="How many to a tray for {it}?|How many pieces per tray does {it} come in?|How is {it} packed on the trays?",
                  again="And how many to a tray?|How many on a tray?",
                  says="A tray holds {v}.|{v} to a tray.|{It} comes {v} to a tray."),
            Topic("shelf life", "span", "day", between(1, 9), "the shelf life",
                  tells="{It} keeps for {v} after baking.|Sell {it} within {v} of the bake.|{It} stays fresh for {v}.",
                  asks="How long does {it} keep?|How many days can {it} be sold?|How long does {it} stay fresh?",
                  again="And how long does it keep?|How long does it stay fresh?",
                  says="{It} keeps for {v}.|Sell it within {v}.|It stays fresh for {v}.",
                  sums={"start": "{it} was baked", "end": "it should be sold"}),
            Topic("order cut-off", "time", "", a_time(10, 20, 30), "the order cut-off",
                  tells="Orders for {it} must reach us by {v} the day before.|{It} can be ordered until {v} for the next morning.",
                  asks="By what time must I order {it}?|How late can I order {it} for the next day?|"
                       "What's the cut-off for ordering {it}?",
                  again="And by when must I order it?|What's the cut-off?",
                  says="Order {it} by {v} the day before.|By {v}.|The cut-off is {v}."),
            Topic("piece weight", "measure", "g", between(40, 900, 10), "the weight of one piece",
                  tells="Weight of {it} after baking: {v}.|{It} is scaled at {v} before baking.|{It} comes out at {v}.",
                  asks="How heavy is {it}?|What does {it} weigh?|How many grams is {it}?",
                  again="And how heavy is it?|What does it weigh?",
                  says="{It} weighs {v}.|It's {v}.|{It} comes out at {v}."),
            Topic("vegan", "yes", "", one_of(True, False), "anything on vegan ingredients",
                  tells=("{It} contains no egg, milk or butter.|{It} is fully vegan.",
                         "{It} is made with butter and egg.|{It} is not vegan."),
                  asks="Is {it} vegan?|Is {it} free of milk and egg?|Can a vegan customer eat {it}?",
                  again="And is it vegan?|Is it free of milk and egg?",
                  says=("Yes, {it} is vegan.|Yes, there's no egg, milk or butter in it.", "No, {it} has butter and egg.|No, it isn't vegan.")),
        ],
        asides=["Trays are collected on the next delivery.", "Prices are before tax.", "Special orders must be agreed in advance."],
        sign=rng.choice(["$", "€", "£"]))


@world
def release_notes(rng):
    return World(
        docs="the release notes|our <changelog|release history>|the product release notes", title="Release notes",
        items=[f"version {a}.{b}" for a, b in sorted(rng.sample([(a, b) for a in range(2, 7) for b in range(0, 10)], rng.randint(3, 5)))],
        topics=[
            Topic("release date", "date", "", a_day(2019, 2025), "the release date",
                  tells="{It} was released on {v}.|{It} shipped on {v}.|Released: {v}.",
                  asks="When did {it} come out?|When was {it} released?|What's the release date of {it}?",
                  again="And when did it come out?|When was it released?",
                  says="{It} came out on {v}.|On {v}.|{It} was released on {v}."),
            Topic("number of bugs fixed", "count", "bug", between(3, 160), "the number of bugs fixed",
                  tells="{It} fixes {v}.|We closed {v} in {it}.|{v} were fixed for {it}.",
                  asks="How many bugs does {it} fix?|How many bugs were closed in {it}?|How many fixes went into {it}?",
                  again="And how many bugs does it fix?|How many fixes?",
                  says="{It} fixes {v}.|{v} were fixed.|It closed {v}."),
            Topic("download size", "count", "megabyte", between(40, 2400, 10), "the download size",
                  tells="The installer for {it} is {v}.|{It} is a download of {v}.|{It} weighs in at {v}.",
                  asks="How big is the download for {it}?|What's the size of {it}?|How many megabytes is {it}?",
                  again="And how big is the download?|What size is it?",
                  says="{It} is {v}.|The installer is {v}.|The download is {v}."),
            Topic("support period", "span", "month", one_of(6, 9, 12, 18, 24, 30, 36, 48, 60, 72), "the support period",
                  tells="{It} receives security updates for {v} after release.|We support {it} for {v}.|"
                        "Support for {it} lasts {v} from its release.",
                  asks="How long is {it} supported?|For how many months does {it} get updates?|How long will {it} get fixes?",
                  again="And how long is it supported?|For how long does it get updates?",
                  says="{It} is supported for {v}.|For {v}.|It gets updates for {v}.",
                  sums={"start": "{it} came out", "end": "support ends"}),
            Topic("codename", "text", "", one_of("Marigold", "Driftwood", "Lantern", "Pebble", "Quillon", "Tinderbox",
                                                "Sandpiper", "Juniper", "Halyard", "Bellwether", "Gossamer", "Kingfisher",
                                                "Larkspur", "Nettle", "Ostrich"), "the codename",
                  tells="{It} was developed under the codename {v}.|Inside the team {it} was called {v}.",
                  asks="What was {it} called inside the team?|What's the codename of {it}?|Under what name was {it} built?",
                  again="And its codename?|What was it called inside the team?",
                  says="{It} was called {v}.|The codename was {v}.|{v}."),
            Topic("restart needed", "yes", "", one_of(True, False), "anything about a restart",
                  tells=("Installing {it} needs a restart.|After {it} is installed the computer must be restarted.",
                         "{It} installs without a restart.|No restart is needed after installing {it}."),
                  asks="Do I need to restart after installing {it}?|Does {it} need a restart?|Will {it} make me restart?",
                  again="And does it need a restart?|Do I have to restart?",
                  says=("Yes, {it} needs a restart.|Yes, you'll have to restart.", "No, {it} installs without a restart.|No restart is needed.")),
        ],
        asides=["Read the notes before you upgrade.", "Back up your settings first.", "Known problems are listed at the end."])


@world
def insurance_claims(rng):
    return World(
        docs="the insurance <claims file|claim papers>|our claims <log|register>|the insurer's letters", title="Insurance claims",
        items=codes(rng, rng.randint(3, 5), "claim", 10000, 99999),
        topics=[
            Topic("amount claimed", "money", "", cents(120, 40000, 500), "the amount claimed",
                  tells="We are claiming {v} under {it}.|{It} is for {v}.|The sum asked for in {it} is {v}.",
                  asks="How much are we claiming in {it}?|How much is {it} for?|What sum does {it} ask for?",
                  again="And how much is it for?|What's the sum?",
                  says="{It} is for {v}.|You're claiming {v}.|The sum is {v}."),
            Topic("date of loss", "date", "", a_day(2023, 2025), "the date of the loss",
                  tells="The damage in {it} happened on {v}.|{It} covers a loss on {v}.|Date of loss for {it}: {v}.",
                  asks="When did the damage in {it} happen?|What's the date of loss on {it}?|On what day did the loss for {it} occur?",
                  again="And when did it happen?|What's the date of loss?",
                  says="The damage happened on {v}.|On {v}.|The date of loss is {v}."),
            Topic("cause", "text", "", one_of("storm damage to the roof", "a burst pipe in the store room", "a broken shop window",
                                             "water in the cellar", "a fallen tree on the fence", "a stolen laptop",
                                             "a dented delivery van", "a fire in the bins", "frost damage to the pipes",
                                             "a flooded workshop floor", "a broken freezer", "hail damage to the greenhouse"),
                  "the cause",
                  tells="{It} concerns {v}.|{It} was opened after {v}.|Reason for {it}: {v}.",
                  asks="What is {it} about?|What happened in {it}?|What's the cause behind {it}?",
                  again="And what's it about?|What happened?",
                  says="{It} is about {v}.|It concerns {v}.|{It} was opened after {v}."),
            Topic("handler", "name", "", someone, "the claims handler",
                  tells="The insurer's handler for {it} is {v}.|{v} is dealing with {it}.|{It} sits with {v} at the insurer.",
                  asks="Who's handling {it}?|Who at the insurer deals with {it}?|Who's our contact for {it}?",
                  again="And who's handling it?|Who deals with it?",
                  says="{v} is handling {it}.|That's {v}.|{v} at the insurer."),
            Topic("excess", "money", "", lambda r: r.randrange(2, 60) * 50, "the excess",
                  tells="The excess on {it} is {v}.|We pay the first {v} of {it} ourselves.|{It} carries an excess of {v}.",
                  asks="What's the excess on {it}?|How much of {it} do we pay ourselves?|How big is the excess for {it}?",
                  again="And the excess?|How much do we pay ourselves?",
                  says="The excess is {v}.|You pay the first {v}.|{It} has an excess of {v}."),
            Topic("accepted", "yes", "", one_of(True, False), "the insurer's decision",
                  tells=("The insurer has accepted {it}.|{It} was approved and will be paid.",
                         "{It} has not been accepted yet.|The insurer is still looking into {it}."),
                  asks="Has {it} been accepted?|Did the insurer approve {it}?|Is {it} going to be paid?",
                  again="And has it been accepted?|Did they approve it?",
                  says=("Yes, {it} has been accepted.|Yes, the insurer approved it.",
                        "No, {it} hasn't been accepted yet.|Not yet: the insurer is still looking into it.")),
        ],
        asides=["Photos of the damage are kept with each claim.", "Keep every receipt for repairs.",
                "The broker is copied on all letters."],
        sign=rng.choice(["$", "€", "£"]))


@world
def tenders(rng):
    jobs = rng.sample(["school roof", "harbour fence", "library heating", "park lighting", "town hall windows",
                       "depot paving", "pool tiling", "bus shelter repairs", "bridge painting", "market canopy"], rng.randint(3, 5))
    return World(
        docs="the tender notices|our <tender|bid> folder|the procurement notices", title="Tender notice",
        items=[f"the tender for the {j}" for j in jobs],
        topics=[
            Topic("closing date", "date", "", a_day(2026, 2027), "the closing date",
                  tells="Bids for {it} close on {v}.|{It} closes on {v}.|Submissions to {it} are accepted until {v}.",
                  asks="When does {it} close?|What's the last day to bid on {it}?|By what date must our bid for {it} be in?",
                  again="And when does it close?|What's the last day to bid?",
                  says="{It} closes on {v}.|Bids are due by {v}.|The last day is {v}."),
            Topic("closing hour", "time", "", a_time(9, 17, 30), "the closing time",
                  tells="Bids for {it} must be in by {v} on the closing day.|{It} closes at {v} on its last day.",
                  asks="At what time does {it} close?|By what hour must the bid for {it} be in?|What time on the last day does {it} close?",
                  again="And at what time does it close?|By what hour?",
                  says="{It} closes at {v}.|By {v} on the last day.|At {v}."),
            Topic("estimated value", "money", "", lambda r: r.randrange(10, 900) * 1000, "the estimated value",
                  tells="{It} is valued at about {v}.|The council puts {it} at {v}.|Estimated value of {it}: {v}.",
                  asks="What is {it} worth?|What's the estimated value of {it}?|How big is {it} in money?",
                  again="And what is it worth?|What's the estimated value?",
                  says="{It} is worth about {v}.|About {v}.|The estimate is {v}."),
            Topic("number of lots", "count", "lot", between(2, 16), "the number of lots",
                  tells="{It} is split into {v}.|{It} comes in {v}.|Bidders on {it} may go for any of its {v}.",
                  asks="How many lots does {it} have?|Into how many lots is {it} split?|How many parts is {it} divided into?",
                  again="And how many lots?|Into how many parts is it split?",
                  says="{It} has {v}.|It's split into {v}.|{v}."),
            Topic("bid validity", "span", "day", one_of(30, 45, 60, 90, 120, 150, 180), "the bid validity period",
                  tells="A bid on {it} must stay open for {v}.|Bidders on {it} are held to their price for {v}.",
                  asks="How long must our bid for {it} stay open?|For how long are we held to our price on {it}?|"
                       "How long is a bid on {it} binding?",
                  again="And how long must the bid stay open?|For how long is it binding?",
                  says="The bid must stay open for {v}.|For {v}.|You're held to your price for {v}.",
                  sums={"start": "we handed in our bid for {it}", "end": "the bid stops being binding"}),
            Topic("contact", "name", "", someone, "the contact",
                  tells="Questions about {it} go to {v}.|{v} answers questions on {it}.|The buyer for {it} is {v}.",
                  asks="Who answers questions on {it}?|Who's the contact for {it}?|Who do we ask about {it}?",
                  again="And who's the contact?|Who do we ask?",
                  says="Ask {v}.|{v} answers questions on {it}.|The contact is {v}."),
            Topic("site visit", "yes", "", one_of(True, False), "the rule on a site visit",
                  tells=("Bidders on {it} must visit the site first.|A site visit is required before bidding on {it}.",
                         "No site visit is needed for {it}.|{It} can be bid on without a site visit."),
                  asks="Do we have to visit the site for {it}?|Is a site visit required for {it}?|Must we see the site before bidding on {it}?",
                  again="And is a site visit needed?|Do we have to see the site?",
                  says=("Yes, {it} requires a site visit.|Yes, you must visit the site first.",
                        "No, {it} needs no site visit.|No, a visit isn't required.")),
        ],
        asides=["Late bids are returned unopened.", "Bids are sent through the procurement portal.",
                "All questions and answers are shared with every bidder."],
        sign=rng.choice(["$", "€", "£"]))


@world
def cleaning_rota(rng):
    return World(
        docs="the cleaning <rota|schedule>|our cleaning plan|the caretaker's sheet", title="Cleaning schedule",
        items=[f"the {a}" for a in rng.sample(["canteen", "reception area", "server room", "stairwell", "loading bay",
                                               "main office", "board room", "workshop floor", "first aid room", "print room"],
                                              rng.randint(3, 5))],
        topics=[
            Topic("monthly cost", "money", "", cents(40, 900, 500), "the monthly cost",
                  tells="Cleaning {it} costs us {v} a month.|The contractor bills {v} monthly for {it}.|"
                        "{It} adds {v} a month to the cleaning bill.",
                  asks="What does cleaning {it} cost a month?|How much do we pay each month for {it}?|"
                       "What's the monthly bill for {it}?",
                  again="And what does it cost a month?|What's the monthly bill?",
                  says="Cleaning {it} costs {v} a month.|{v} a month.|The contractor bills {v} monthly.", sums={"each": "month"}),
            Topic("start of cleaning", "time", "", a_time(5, 22, 30), "the start time",
                  tells="Cleaning of {it} starts at {v}.|The cleaners arrive in {it} at {v}.|{It} is closed for cleaning from {v}.",
                  asks="What time is {it} cleaned?|When do the cleaners arrive in {it}?|From what time is {it} closed for cleaning?",
                  again="And at what time?|When do the cleaners arrive?",
                  says="Cleaning starts at {v}.|At {v}.|The cleaners arrive at {v}."),
            Topic("cleaning time", "span", "minute", between(10, 120, 5), "the cleaning time",
                  tells="A full clean of {it} takes {v}.|Allow {v} for {it}.|{It} takes the team {v}.",
                  asks="How long does cleaning {it} take?|How much time does {it} need?|How long are the cleaners in {it}?",
                  again="And how long does it take?|How much time does it need?",
                  says="Cleaning {it} takes {v}.|{v}.|Allow {v}.", sums={"begin": "the cleaners start on {it}", "done": "they are finished"}),
            Topic("cleaner", "name", "", someone, "the cleaner",
                  tells="{It} is looked after by {v}.|{v} cleans {it}.|Cleaner for {it}: {v}.",
                  asks="Who cleans {it}?|Who looks after {it}?|Which cleaner does {it}?",
                  again="And who cleans it?|Who looks after it?",
                  says="{v} cleans {it}.|That's {v}.|{It} is looked after by {v}."),
            Topic("weekly visits", "count", "visit", between(1, 10), "the number of visits a week",
                  tells="{It} gets {v} a week.|{It} has {v} on the rota each week.|{It} is down for {v} weekly.",
                  asks="How often is {it} cleaned each week?|How many cleaning visits does {it} get a week?|How many times a week is {it} done?",
                  again="And how often a week?|How many visits a week?",
                  says="{It} gets {v} a week.|{v} a week.|{v} weekly."),
            Topic("key needed", "yes", "", one_of(True, False), "the rule on a key",
                  tells=("The cleaners need a key from reception for {it}.|{It} is locked; the key is at reception.",
                         "{It} is left open for the cleaners.|No key is needed for {it}."),
                  asks="Do the cleaners need a key for {it}?|Is {it} locked?|Does {it} need a key from reception?",
                  again="And do they need a key?|Is it locked?",
                  says=("Yes, {it} needs a key from reception.|Yes, it's locked.", "No, {it} is left open.|No key is needed.")),
        ],
        asides=["Report spills to the caretaker at once.", "Cleaning products are kept in the store under the stairs.",
                "Bins are emptied by the night team."],
        sign=rng.choice(["$", "€", "£"]))


@world
def job_openings(rng):
    return World(
        docs="the job <ads|openings>|our vacancy list|the recruitment notes", title="Vacancies",
        items=[f"the {j} job" for j in rng.sample(["warehouse assistant", "night porter", "bookkeeper", "van driver",
                                                   "receptionist", "machine operator", "sales assistant", "gardener",
                                                   "pastry chef", "IT technician", "office manager"], rng.randint(3, 5))],
        topics=[
            Topic("salary", "money", "", lambda r: r.randrange(88, 260) * 250, "the salary",
                  tells="{It} pays {v} a year.|The salary for {it} is {v} before tax.|We offer {v} a year for {it}.",
                  asks="What does {it} pay?|What's the salary for {it}?|How much would I earn in {it}?",
                  again="And what does it pay?|What's the salary?",
                  says="{It} pays {v} a year.|{v} a year.|The salary is {v}."),
            Topic("weekly hours", "count", "hour", between(12, 45), "the weekly hours",
                  tells="{It} is {v} a week.|The contract for {it} is for {v} per week.|{It} asks for {v} weekly.",
                  asks="How many hours a week is {it}?|How many hours does {it} involve each week?|What are the weekly hours for {it}?",
                  again="And how many hours a week?|What are the hours?",
                  says="{It} is {v} a week.|{v} per week.|It's {v} a week."),
            Topic("closing date", "date", "", a_day(2026, 2027), "the closing date",
                  tells="Applications for {it} close on {v}.|Apply for {it} by {v}.|{It} is open for applications until {v}.",
                  asks="When do applications for {it} close?|By when must I apply for {it}?|What's the closing date for {it}?",
                  again="And when do applications close?|By when must I apply?",
                  says="Applications close on {v}.|Apply by {v}.|{It} closes on {v}."),
            Topic("hiring manager", "name", "", someone, "the hiring manager",
                  tells="{It} reports to {v}.|{v} is hiring for {it}.|Applications for {it} are read by {v}.",
                  asks="Who is hiring for {it}?|Who would I report to in {it}?|Who reads the applications for {it}?",
                  again="And who's hiring?|Who would I report to?",
                  says="{v} is hiring.|You'd report to {v}.|That's {v}."),
            Topic("probation period", "span", "week", between(4, 26), "the probation period",
                  tells="{It} starts with {v} of probation.|Probation in {it} lasts {v}.",
                  asks="How long is the probation for {it}?|How many weeks of probation does {it} have?|"
                       "How long am I on trial in {it}?",
                  again="And how long is the probation?|How long am I on trial?",
                  says="The probation is {v}.|{v} of probation.|It lasts {v}.",
                  sums={"start": "I start {it}", "end": "the probation ends"}),
            Topic("remote work", "yes", "", one_of(True, False), "the rule on working from home",
                  tells=("{It} can be done partly from home.|Some home working is possible in {it}.",
                         "{It} is on site only.|{It} has to be done on site."),
                  asks="Can I work from home in {it}?|Is home working possible in {it}?|Does {it} allow home working?",
                  again="And can I work from home?|Is home working possible?",
                  says=("Yes, {it} can be partly done from home.|Yes, some home working is possible.",
                        "No, {it} is on site only.|No, it has to be done on site.")),
        ],
        asides=["Send a letter and a short CV.", "Interviews are held in person.", "We reply to every applicant."],
        sign=rng.choice(["$", "€", "£"]))


@world
def tool_hire(rng):
    return World(
        docs="the hire shop's price list|our hire terms|the tool hire <catalogue|sheet>", title="Tool hire",
        items=[f"the {t}" for t in rng.sample(["scaffold tower", "floor sander", "cement mixer", "pressure washer",
                                               "carpet cleaner", "tile cutter", "post hole borer", "plate compactor",
                                               "wallpaper steamer", "log splitter"], rng.randint(3, 5))],
        topics=[
            Topic("day rate", "money", "", cents(8, 140, 50), "the day rate",
                  tells="{It} hires out at {v} a day.|One day with {it} costs {v}.|Daily hire of {it}: {v}.",
                  asks="What does {it} cost to hire for a day?|What's the day rate for {it}?|How much is {it} per day?",
                  again="And the day rate?|What does a day cost?",
                  says="{It} is {v} a day.|{v} per day.|A day costs {v}.", sums={"each": "day"}),
            Topic("deposit", "money", "", lambda r: r.randrange(2, 25) * 25, "the deposit",
                  tells="We hold a deposit of {v} on {it}.|{It} needs {v} down as a deposit.|Deposit for {it}: {v}, paid back on return.",
                  asks="What deposit do they take for {it}?|How much do I leave down for {it}?|Is there a deposit on {it}, how much?",
                  again="And the deposit?|How much do I leave down?",
                  says="The deposit is {v}.|{v}, paid back on return.|You leave {v} down."),
            Topic("collection from", "time", "", a_time(6, 11, 30), "the earliest collection time",
                  tells="{It} can be picked up from {v}.|Collect {it} at the counter from {v}.",
                  asks="From what time can I collect {it}?|How early can I pick up {it}?|When can I fetch {it}?",
                  again="And from what time can I collect it?|How early can I pick it up?",
                  says="From {v}.|You can pick it up from {v}.|{It} is ready from {v}."),
            Topic("weight", "measure", "kg", between(8, 90), "the weight",
                  tells="{It} weighs {v}.|Plan for {v} when you load {it}.|{It} is a load of {v}.",
                  asks="How heavy is {it}?|What does {it} weigh, roughly?|What does {it} weigh?",
                  again="And how heavy is it?|What does it weigh?",
                  says="{It} weighs {v}.|It's {v}.|{It} comes to {v}."),
            Topic("delivery", "yes", "", one_of(True, False), "anything about delivery",
                  tells=("We can deliver {it} to your door.|{It} can be brought out by our van.",
                         "{It} must be collected from the shop.|We do not deliver {it}."),
                  asks="Can {it} be delivered?|Will they bring {it} to me?|Do they bring {it} out by van?",
                  again="And can it be delivered?|Will they bring it out?",
                  says=("Yes, {it} can be delivered.|Yes, the van can bring it.", "No, {it} has to be collected.|No, you collect it from the shop.")),
            Topic("training", "text", "", one_of("a short safety talk", "a written guide", "a ten-minute demonstration",
                                                "a safety video", "a test run at the counter", "a printed checklist",
                                                "a walk-through with staff", "a laminated instruction card",
                                                "a pair of safety goggles", "a signed safety form"),
                  "the instruction given",
                  tells="{It} is handed over with {v}.|Every hire of {it} starts with {v}.|You get {v} with {it}.",
                  asks="What instruction comes with {it}?|What do I get shown when I hire {it}?|What guidance comes with {it}?",
                  again="And what instruction comes with it?|What do I get shown?",
                  says="{It} comes with {v}.|You get {v}.|Every hire starts with {v}."),
        ],
        asides=["Bring photo identity when you collect.", "Cleaning is charged if a tool comes back dirty.",
                "Late returns are charged as an extra day."],
        sign=rng.choice(["$", "€", "£"]))
