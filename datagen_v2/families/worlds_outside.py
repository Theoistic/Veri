"""Worlds outside the home and the office: places, travel, study, clubs, history and stories, all invented.

See `lookup_worlds` for what a world is. Nothing is registered here but worlds.
"""

from __future__ import annotations

from fractions import Fraction as F

from lookup_worlds import (World, Topic, a_day, a_time, between, cents, full_names, one_of, places, someone, tenths,
                           world)


def _place_name(suffixes):
    """A draw for a name: an invented place and one of the suffixes, "Dunby Square"."""
    return lambda r: places(r, 1)[0] + r.choice(suffixes)


_HOUSES = ("Larkspur Ashgrove Bellmoor Copperbeech Driftwood Elmstead Foxglove Greystone Hollybank Ivybridge "
           "Juniper Kingfisher Lindenhof Moorlands Nightjar Oakhurst Pinewood Quayside Rowan Saltmarsh").split()


@world
def hiking_trails(rng):
    kinds = ["Loop", "Ridge Walk", "Trail", "Valley Path", "Coast Path", "Forest Walk"]
    return World(
        docs="the trail guide|my hiking notes|the <walking|hiking> guide|our walking club's guide", title="Trail guide",
        items=[f"the {p} {rng.choice(kinds)}" for p in places(rng, rng.randint(3, 5))],
        topics=[
            Topic("distance", "measure", "km", lambda r: F(r.randint(30, 280), 10), "the distance",
                  tells="{It} is {v} long from end to end.|The full walk along {it} covers {v}.|"
                        "Walkers cover {v} on {it}.",
                  asks="How many kilometres is {it}?|What distance does {it} cover?|"
                       "How far is it from one end of {it} to the other?|How long is {it} in kilometres?",
                  again="And the distance?|How far is it in kilometres?",
                  says="{It} is {v} long.|It covers {v}.|The walk is {v} from end to end."),
            Topic("total climb", "measure", "m", between(80, 1400, 10), "the total climb",
                  tells="Over its length {it} climbs {v}.|Expect {v} of ascent on {it}.|{It} gains {v} in height.",
                  asks="How much climbing is there on {it}?|How much height does {it} gain?|"
                       "What's the total ascent of {it}?|How many metres of ascent does {it} have?",
                  again="And how much does it climb?|How much ascent is there?",
                  says="{It} climbs {v} in all.|There's {v} of ascent on {it}.|You gain {v} on the way."),
            Topic("walking time", "span", "hour", between(2, 9), "the walking time",
                  tells="Allow {v} to walk {it}.|Most walkers finish {it} in about {v}.",
                  asks="How long does it take to walk {it}?|How many hours should I allow for {it}?|"
                       "How long will {it} take me?",
                  again="And how long does it take?|How many hours should I allow?",
                  says="Allow {v} for {it}.|{It} takes about {v}.|Plan on {v} of walking.",
                  sums={"begin": "I set off on {it}", "done": "I reach the end"}),
            Topic("dogs", "yes", "", one_of(True, False), "the rule on dogs",
                  tells=("Dogs are welcome on {it} if kept on a lead.|{It} is open to dogs on a lead.",
                         "Dogs are not allowed on {it}, as the path crosses grazing land.|{It} is closed to dogs all year."),
                  asks="Can I bring my dog on {it}?|Are dogs allowed on {it}?|Is {it} all right for dogs?",
                  again="And dogs?|Can I take the dog?",
                  says=("Yes, dogs are allowed on {it} on a lead.|Yes, {it} is fine for dogs on a lead.",
                        "No, dogs aren't allowed on {it}.|No, {it} is closed to dogs.")),
            Topic("starting point", "text", "", one_of("the car park by the old mill", "the church gate",
                                                       "the bus turning circle", "the lake jetty",
                                                       "the back of the village hall", "the stone bridge",
                                                       "the forest office", "the railway crossing"), "the starting point",
                  tells="{It} starts at {v}.|The walk along {it} begins at {v}.|{It} can be picked up at {v}.",
                  asks="Where does {it} start?|Where's the starting point of {it}?|Where do I pick up {it}?",
                  again="And where does it start?|Where do I begin?",
                  says="{It} starts at {v}.|You start at {v}."),
            Topic("waymarks", "text", "", one_of("blue arrows", "yellow discs", "red stripes on posts", "white acorns",
                                                 "green squares", "orange triangles", "painted stones"), "the waymarks",
                  tells="{It} is waymarked with {v}.|Follow {v} all the way round {it}.",
                  asks="How is {it} marked?|What markers do I follow on {it}?|What are the waymarks on {it}?",
                  again="And how is it marked?|What do I follow?",
                  says="{It} is marked with {v}.|Follow {v}."),
        ],
        asides=["Wear proper boots in wet weather.", "Close every gate behind you.",
                "The guide was walked again last autumn.", "Take water: there are no taps on the way."])


@world
def campsites(rng):
    return World(
        docs="the campsite <list|guide|brochure>|my camping notes|our holiday folder", title="Campsite guide",
        items=[f"the {p} campsite" for p in places(rng, rng.randint(3, 5))],
        topics=[
            Topic("pitch fee", "money", "", cents(8, 45, 50), "the pitch fee",
                  tells="A tent pitch at {it} costs {v} a night.|{It} charges {v} per pitch per night.",
                  asks="How much is a pitch at {it}?|What does {it} charge for a tent pitch?|"
                       "How much does a night at {it} cost?",
                  again="And the pitch fee?|What does a night cost?",
                  says="A pitch at {it} is {v} a night.|{It} charges {v} a night.", sums={"each": "night"}),
            Topic("check-in time", "time", "", a_time(11, 18, 30), "the check-in time",
                  tells="Arrivals at {it} are from {v}.|{It} lets campers in from {v}.|Check-in at {it} opens at {v}.",
                  asks="When can I check in at {it}?|What time can I arrive at {it}?|"
                       "From what time does {it} take arrivals?",
                  again="And when can I check in?|What time can I arrive?",
                  says="Check-in at {it} is from {v}.|You can arrive from {v}."),
            Topic("pitches", "count", "pitch", between(12, 140), "the number of pitches",
                  tells="{It} has {v} in all.|There are {v} at {it}, most of them on grass.",
                  asks="How many pitches does {it} have?|How many pitches are there at {it}?|"
                       "How many tents can {it} take?",
                  again="And how many pitches?|How many pitches has it got?",
                  says="{It} has {v}.|There are {v} at {it}.", sums={"fits": "tent"}),
            Topic("warden", "name", "", someone, "the warden",
                  tells="The warden at {it} is {v}.|{v} looks after {it}.|Questions about {it} go to {v}, the warden.",
                  asks="Who's the warden at {it}?|Who looks after {it}?|Who's in charge of {it}?",
                  again="And who's the warden?|Who looks after it?",
                  says="{v} is the warden at {it}.|The warden is {v}."),
            Topic("distance to the shop", "measure", "km", lambda r: F(r.randint(2, 90), 10), "the distance to the shop",
                  tells="The nearest shop is {v} from {it}.|{It} lies {v} from the nearest shop.",
                  asks="How far is the shop from {it}?|How far do I have to go from {it} to buy food?|"
                       "How far is {it} from the nearest shop?",
                  again="And how far is the shop?|How far to the nearest shop?",
                  says="The nearest shop is {v} from {it}.|It's {v} to the shop."),
            Topic("campfires", "yes", "", one_of(True, False), "the rule on campfires",
                  tells=("Campfires are allowed at {it} in the fire rings.|{It} permits campfires in marked rings.",
                         "No open fires are allowed at {it}.|{It} does not permit campfires."),
                  asks="Can I light a fire at {it}?|Are campfires allowed at {it}?|Does {it} allow campfires?",
                  again="And can we have a campfire?|Are fires allowed?",
                  says=("Yes, campfires are allowed at {it}.|Yes, in the fire rings at {it}.",
                        "No, {it} doesn't allow campfires.|No, open fires aren't allowed at {it}.")),
        ],
        asides=["Quiet hours are kept at every site.", "Book ahead in the summer holidays.",
                "Rubbish goes in the bins by the gate."])


@world
def ferries(rng):
    return World(
        docs="the ferry timetable|the <harbour|ferry> notices|my travel notes", title="Ferry timetable",
        items=[f"the {p} ferry" for p in places(rng, rng.randint(3, 5))],
        topics=[
            Topic("crossing time", "span", "minute", between(15, 150, 5), "the crossing time",
                  tells="Crossing time on {it}: {v}.|{It} takes {v} to cross.|{It} reaches the far side in {v}.",
                  asks="How long is the crossing on {it}?|How long does {it} take to get across?|"
                       "How many minutes is the trip on {it}?",
                  again="And how long is the crossing?|How long does it take to cross?",
                  says="The crossing on {it} takes {v}.|{It} gets across in {v}.",
                  sums={"begin": "I board {it}", "done": "we dock on the other side"}),
            Topic("fare", "money", "", cents(3, 30, 50), "the fare",
                  tells="A single foot passenger ticket for {it} costs {v}.|{It} carries foot passengers for {v} each way.",
                  asks="What's the fare on {it}?|How much is a ticket for {it}?|"
                       "What does it cost to take {it} as a foot passenger?",
                  again="And the fare?|How much is a ticket?",
                  says="A single ticket for {it} is {v}.|The fare is {v} each way.", sums={"each": "ticket"}),
            Topic("first sailing", "time", "", a_time(5, 10, 5), "the time of the first sailing",
                  tells="The first sailing of {it} leaves at {v}.|{It} makes its first run of the day at {v}.",
                  asks="What time is the first sailing of {it}?|How early does {it} start running?|"
                       "When does {it} leave first thing in the morning?",
                  again="And the first sailing?|When's the first boat?",
                  says="{Its} first sailing is at {v}.|The first one leaves at {v}."),
            Topic("car spaces", "count", "car", between(8, 90), "the number of car spaces",
                  tells="{It} carries up to {v} on the vehicle deck.|The vehicle deck of {it} has room for {v}.",
                  asks="How many cars does {it} take?|How many cars fit on {it}?|How big is the car deck on {it}?",
                  again="And how many cars?|How many cars fit on it?",
                  says="{It} takes up to {v}.|There's room for {v}.", sums={"fits": "car", "lots": "crossing"}),
            Topic("captain", "name", "", someone, "the captain",
                  tells="{It} is skippered by {v}.|The master of {it} is {v}.",
                  asks="Who is the captain of {it}?|Who skippers {it}?|Who's in command of {it}?",
                  again="And the captain?|Who skippers it?",
                  says="{v} is the captain of {it}.|{It} is skippered by {v}."),
            Topic("bicycles", "yes", "", one_of(True, False), "the rule on bicycles",
                  tells=("Bicycles travel free on {it}.|{It} takes bicycles at no charge.",
                         "Bicycles cannot be carried on {it}.|{It} has no room for bicycles."),
                  asks="Can I take my bike on {it}?|Are bicycles allowed on {it}?|Does {it} carry bikes?",
                  again="And bikes?|Can I bring a bike?",
                  says=("Yes, bikes go free on {it}.|Yes, {it} takes bicycles.",
                        "No, {it} doesn't take bicycles.|No, bikes can't go on {it}.")),
            Topic("departure point", "text", "", one_of("the north pier", "the old fish quay", "the slipway by the inn",
                                                        "the end of the breakwater", "the stone jetty",
                                                        "the pontoon behind the harbour office", "the south pier"),
                  "the departure point",
                  tells="{It} sails from {v}.|Board {it} at {v}.",
                  asks="Where does {it} leave from?|Where do I board {it}?|Which pier does {it} go from?",
                  again="And where does it leave from?|Where do I board?",
                  says="{It} leaves from {v}.|You board at {v}."),
        ],
        asides=["Sailings may be cancelled in high winds.", "Be at the pier ten minutes early.",
                "Tickets are sold on board."],
        sign=rng.choice(["$", "€", "£"]))


@world
def bus_lines(rng):
    return World(
        docs="the bus timetable|the route sheets|the <town|bus> transport guide", title="Route sheet",
        items=[f"the {n} bus" for n in rng.sample(range(2, 99), rng.randint(3, 5))],
        topics=[
            Topic("frequency", "span", "minute", one_of(5, 6, 7, 8, 10, 12, 15, 18, 20, 24, 25, 30, 35, 40, 45, 50),
                  "the time between buses",
                  tells="{It} runs every {v} during the day.|In the daytime {it} comes every {v}.",
                  asks="How often does {it} run?|How frequent is {it}?|How long do I wait between buses on {it}?",
                  again="And how often does it run?|How often does it come?",
                  says="{It} runs every {v}.|There's one every {v}."),
            Topic("last departure", "time", "", a_time(21, 24, 5), "the last departure",
                  tells="{It} makes its last run at {v}.|The last departure on {it} is at {v}.",
                  asks="When is the last departure on {it}?|How late does {it} run?|When does {it} stop running at night?",
                  again="And the last bus?|How late does it run?",
                  says="The last departure on {it} is at {v}.|{It} makes its last run at {v}."),
            Topic("fare", "money", "", cents(1, 4, 10), "the fare",
                  tells="A single ride on {it} costs {v}.|{It} charges {v} a ride, paid to the driver.",
                  asks="How much is a ticket on {it}?|What's the fare for {it}?|What does a ride on {it} cost?",
                  again="And the fare?|How much is a ride?",
                  says="A ride on {it} costs {v}.|The fare is {v}.", sums={"each": "ride"}),
            Topic("last stop", "name", "", _place_name([" Square", " station", " Park", " Harbour", " Green"]),
                  "the last stop",
                  tells="{It} ends at {v}.|The last stop on {it} is {v}.|{It} terminates at {v}.",
                  asks="Where does {it} end?|What's the last stop on {it}?|Where does {it} go to?",
                  again="And where does it end?|What's the last stop?",
                  says="{It} ends at {v}.|The last stop is {v}."),
            Topic("journey time", "span", "minute", between(12, 75), "the journey time",
                  tells="From the first stop to the last, {it} takes {v}.|A full trip on {it} lasts {v}.",
                  asks="How long does {it} take end to end?|How long is a full trip on {it}?|"
                       "How long does {it} take from the first stop to the last?",
                  again="And the whole trip?|How long does it take end to end?",
                  says="{It} takes {v} end to end.|A full trip is {v}.",
                  sums={"begin": "I get on {it} at the first stop", "done": "I reach the last stop"}),
            Topic("ramp", "yes", "", one_of(True, False), "wheelchair access",
                  tells=("{It} runs low-floor vehicles with a ramp.|{It} has a fold-out ramp at the middle door.",
                         "{It} still runs older vehicles with steps.|{It} has no wheelchair ramp yet."),
                  asks="Is {it} wheelchair accessible?|Does {it} have a ramp?|Can I get a wheelchair onto {it}?",
                  again="And wheelchairs?|Does it have a ramp?",
                  says=("Yes, {it} has a ramp for wheelchairs.|Yes, {it} runs low-floor vehicles.",
                        "No, {it} has no wheelchair ramp.|No, {it} still has steps.")),
        ],
        asides=["Times may change on public holidays.", "Please have the exact fare ready.",
                "Night buses are listed on a separate sheet."],
        sign=rng.choice(["$", "€", "£"]))


@world
def hotels(rng):
    kinds = ["Hotel", "Inn", "Lodge", "Guesthouse"]
    return World(
        docs="my booking <letters|confirmations>|the hotel bookings|our trip folder", title="Booking confirmation",
        items=[f"the {h} {rng.choice(kinds)}" for h in rng.sample(_HOUSES, rng.randint(3, 5))],
        topics=[
            Topic("room rate", "money", "", cents(45, 260, 500), "the room rate",
                  tells="Your room at {it} is booked at {v} per night.|{It} quotes {v} a night for a double room.",
                  asks="What does a night at {it} cost?|How much is a room at {it}?|What's the nightly rate at {it}?",
                  again="And the rate per night?|What does a night cost there?",
                  says="A night at {it} is {v}.|The room costs {v} a night.", sums={"each": "night"}),
            Topic("checkout time", "time", "", a_time(9, 13, 15), "the checkout time",
                  tells="Rooms at {it} must be vacated by {v}.|{It} asks guests to check out by {v}.",
                  asks="When do I have to check out of {it}?|What's the checkout time at {it}?|"
                       "By what time must I leave my room at {it}?",
                  again="And checkout?|When do I have to leave the room?",
                  says="Checkout at {it} is at {v}.|You have to be out by {v}."),
            Topic("floors", "count", "floor", between(2, 14), "the number of floors",
                  tells="{It} has {v}, with a lift to each.|{It} is spread over {v}.",
                  asks="How many floors does {it} have?|How many storeys is {it}?|How tall is {it}, in floors?",
                  again="And how many floors?|How many floors has it got?",
                  says="{It} has {v}.|It's {v} high."),
            Topic("breakfast", "yes", "", one_of(True, False), "the breakfast terms",
                  tells=("Breakfast is included in the rate at {it}.|{It} serves breakfast at no extra charge.",
                         "Breakfast is not included at {it}.|{It} charges separately for breakfast."),
                  asks="Is breakfast included at {it}?|Do I get breakfast at {it}?|Does the rate at {it} include breakfast?",
                  again="And breakfast?|Is breakfast included?",
                  says=("Yes, breakfast is included at {it}.|Yes, {it} includes breakfast.",
                        "No, breakfast isn't included at {it}.|No, {it} charges extra for breakfast.")),
            Topic("distance to the station", "measure", "km", lambda r: F(r.randint(2, 60), 10),
                  "the distance to the station",
                  tells="{It} is {v} from the railway station.|The station is {v} away from {it} on foot.",
                  asks="How far is {it} from the station?|How far do I walk from the station to {it}?|"
                       "What's the distance from {it} to the station?",
                  again="And how far is the station?|How far is it to the station?",
                  says="{It} is {v} from the station.|The station is {v} away."),
            Topic("manager", "name", "", someone, "the manager",
                  tells="If you need anything, ask for {v}, who manages {it}.|{It} is managed by {v}.",
                  asks="Who manages {it}?|Who is the manager at {it}?|Who's in charge at {it}?",
                  again="And the manager?|Who runs it?",
                  says="{v} manages {it}.|The manager is {v}."),
        ],
        asides=["We look forward to welcoming you.", "Please tell us if you will arrive late.",
                "Parking can be booked at the front desk."],
        sign=rng.choice(["$", "€", "£"]))


@world
def islands(rng):
    return World(
        docs="the island gazetteer|my sailing notes|the <archipelago|island> guide", title="Island gazetteer",
        items=[rng.choice([f"{p} Island", f"the Isle of {p}"]) for p in places(rng, rng.randint(3, 5))],
        topics=[
            Topic("population", "count", "resident", between(12, 2400), "the number of residents",
                  tells="{It} has {v} all year round.|The last count found {v} on {it}.",
                  asks="How many people live on {it}?|What's the population of {it}?|How many residents does {it} have?",
                  again="And how many people live there?|What's the population?",
                  says="{It} has {v}.|{v} live on {it}."),
            Topic("highest point", "measure", "m", between(20, 900), "the height of the highest point",
                  tells="The highest point of {it} stands {v} above the sea.|{Its} highest hill rises to {v}.",
                  asks="How high does {it} rise above the sea?|How high is the highest point on {it}?|"
                       "How tall is the highest hill on {it}?",
                  again="And how high does it rise?|How high is its highest point?",
                  says="{Its} highest point is {v} above the sea.|It rises to {v}."),
            Topic("coastline", "measure", "km", between(4, 80), "the length of the coastline",
                  tells="{Its} coastline runs to {v}.|A walk all the way round {it} is {v}.",
                  asks="How long is the coast of {it}?|How far is it to walk round {it}?|How long is {its} coastline?",
                  again="And the coastline?|How far is it all the way round?",
                  says="{Its} coastline is {v}.|It's {v} all the way round."),
            Topic("harbour", "name", "", _place_name([" Quay", " Landing", " Cove", " Haven"]), "the harbour",
                  tells="Boats to {it} land at {v}.|{Its} only harbour is {v}, on the east side.",
                  asks="Where do boats land on {it}?|What's the harbour on {it} called?|Where's the harbour on {it}?",
                  again="And where do the boats land?|Where's the harbour?",
                  says="Boats land at {v}.|{Its} harbour is {v}."),
            Topic("reserve date", "date", "", a_day(1950, 2023), "the date of protection",
                  tells="{It} became a nature reserve on {v}.|By an order of {v}, {it} was made a nature reserve.",
                  asks="When did {it} become a nature reserve?|Since when has {it} been protected?|"
                       "On what date was {it} made a reserve?",
                  again="And when did it become a reserve?|Since when has it been protected?",
                  says="{It} became a nature reserve on {v}.|It's been protected since {v}."),
            Topic("cars", "yes", "", one_of(True, False), "the rule on cars",
                  tells=("Visitors may bring cars to {it}.|{It} has a few roads open to visitors' cars.",
                         "No cars are allowed on {it}.|{It} is closed to visitors' cars."),
                  asks="Can I take my car to {it}?|Are cars allowed on {it}?|Can I drive on {it}?",
                  again="And cars?|Can I bring a car?",
                  says=("Yes, cars are allowed on {it}.|Yes, you can drive on {it}.",
                        "No, cars aren't allowed on {it}.|No, {it} is car-free.")),
        ],
        asides=["Landing is at your own risk.", "Seabird colonies must not be disturbed.",
                "Fresh water is scarce on the outer islands."])


@world
def lighthouses(rng):
    return World(
        docs="the lighthouse register|my coast notes|the <coastal|harbour> lights book", title="Coastal lights register",
        items=[f"the {p} lighthouse" for p in places(rng, rng.randint(3, 5))],
        topics=[
            Topic("height", "measure", "m", between(9, 62), "the height of the tower",
                  tells="The tower of {it} stands {v} tall.|{It} rises {v} from base to lantern.",
                  asks="How tall is {it}?|How high is the tower of {it}?|What's the height of {it}?",
                  again="And how tall is it?|How high is the tower?",
                  says="{It} is {v} tall.|The tower stands {v} high."),
            Topic("steps", "count", "step", between(60, 320), "the number of steps",
                  tells="A climb of {v} leads to the lantern of {it}.|{It} has {v} up to the gallery.",
                  asks="How many steps does {it} have?|How many stairs are there up {it}?|"
                       "How many steps do I climb to the top of {it}?",
                  again="And how many steps?|How many stairs to the top?",
                  says="{It} has {v}.|There are {v} to the top."),
            Topic("range", "count", "nautical mile", between(8, 28), "the range of the light",
                  tells="The light of {it} can be seen {v} out to sea.|{Its} beam reaches {v}.",
                  asks="How far can the light of {it} be seen?|What's the range of {it}?|"
                       "How far out to sea does {it} shine?",
                  again="And the range?|How far can the light be seen?",
                  says="The light of {it} is seen {v} out.|Its range is {v}."),
            Topic("first lit", "date", "", a_day(1820, 1960), "the date of the first lighting",
                  tells="{It} was first lit on {v}.|The lamp of {it} first shone on {v}.",
                  asks="When was {it} first lit?|When did {it} first shine?|On what date was {it} lit for the first time?",
                  again="And when was it first lit?|When did it first shine?",
                  says="{It} was first lit on {v}.|It first shone on {v}."),
            Topic("last keeper", "name", "", someone, "the last keeper",
                  tells="The last keeper of {it} was {v}.|{v} kept {it} until the light went automatic.",
                  asks="Who was the last keeper of {it}?|Who kept {it} last?|Who was {its} last keeper?",
                  again="And the last keeper?|Who kept it last?",
                  says="{v} was the last keeper of {it}.|The last keeper was {v}."),
            Topic("signal", "text", "", one_of("one white flash every five seconds", "two red flashes",
                                               "a steady green light", "three white flashes in a group",
                                               "a long white flash", "white and red in turn", "a quick green flash"),
                  "the light signal",
                  tells="{It} shows {v}.|At night {it} gives {v}.",
                  asks="What light does {it} show?|How can I tell {it} at night?|What's the signal of {it}?",
                  again="And its light?|What does it show at night?",
                  says="{It} shows {v}.|It gives {v}."),
            Topic("visitors", "yes", "", one_of(True, False), "the visiting rules",
                  tells=("Visitors can climb {it} in summer.|{It} is open to visitors from spring to autumn.",
                         "{It} is not open to visitors.|The tower of {it} is closed to the public."),
                  asks="Can I go up {it}?|Is {it} open to visitors?|Can visitors climb {it}?",
                  again="And can I go up?|Is it open to visitors?",
                  says=("Yes, {it} is open to visitors.|Yes, you can climb {it}.",
                        "No, {it} isn't open to visitors.|No, {it} is closed to the public.")),
        ],
        asides=["All lights in this register are now automatic.", "Heights are measured from the ground.",
                "The register is kept by the harbour board."])


@world
def bridges(rng):
    return World(
        docs="the bridge register|the council's bridge records|my notes on the bridges", title="Bridge register",
        items=[f"the {p} Bridge" for p in places(rng, rng.randint(3, 5))],
        topics=[
            Topic("length", "measure", "m", between(40, 1200, 5), "the length",
                  tells="{It} spans {v} from bank to bank.|The main span of {it} measures {v}.",
                  asks="How long is {it}?|How far does {it} span?|What's the length of {it}?",
                  again="And how long is it?|How far does it span?",
                  says="{It} spans {v}.|It's {v} from bank to bank."),
            Topic("opening date", "date", "", a_day(1880, 2023), "the opening date",
                  tells="{It} opened to traffic on {v}.|The first crossing of {it} was made on {v}.",
                  asks="When did {it} open?|When was {it} opened to traffic?|On what date did {it} first open?",
                  again="And when did it open?|When was it opened?",
                  says="{It} opened on {v}.|It opened to traffic on {v}."),
            Topic("toll", "money", "", cents(1, 9, 10), "the toll",
                  tells="Cars pay a toll of {v} to cross {it}.|{It} charges {v} for each car.",
                  asks="What's the toll on {it}?|How much does it cost to drive over {it}?|What does a car pay to cross {it}?",
                  again="And the toll?|How much to drive over?",
                  says="The toll on {it} is {v}.|A car pays {v} to cross.", sums={"each": "crossing"}),
            Topic("weight limit", "count", "tonne", between(3, 44), "the weight limit",
                  tells="{It} takes vehicles up to {v}.|A weight limit of {v} applies on {it}.",
                  asks="What's the weight limit on {it}?|How heavy a vehicle can cross {it}?|How much weight can {it} take?",
                  again="And the weight limit?|How heavy a vehicle can cross?",
                  says="{It} has a limit of {v}.|Vehicles up to {v} can cross."),
            Topic("designer", "name", "", someone, "the designer",
                  tells="{It} was designed by {v}.|The engineer behind {it} was {v}.",
                  asks="Who designed {it}?|Who was the engineer of {it}?|Whose design is {it}?",
                  again="And who designed it?|Who was the engineer?",
                  says="{v} designed {it}.|It was designed by {v}."),
            Topic("material", "text", "", one_of("hewn granite", "riveted iron", "pre-cast concrete", "oak timber",
                                                 "red brick", "welded steel", "local limestone"), "the material",
                  tells="{It} is built of {v}.|The builders of {it} used {v}.",
                  asks="What is {it} made of?|What's {it} built from?|How is {it} built?",
                  again="And what is it made of?|What's it built from?",
                  says="{It} is built of {v}.|It's made of {v}."),
            Topic("footpath", "yes", "", one_of(True, False), "the footpath",
                  tells=("{It} has a footpath on both sides.|Walkers can cross {it} on a raised path.",
                         "{It} has no footpath.|Walkers may not cross {it}."),
                  asks="Can I walk across {it}?|Is there a footpath on {it}?|Can people on foot cross {it}?",
                  again="And on foot?|Is there a footpath?",
                  says=("Yes, {it} has a footpath.|Yes, you can walk across {it}.",
                        "No, {it} has no footpath.|No, walkers can't cross {it}.")),
        ],
        asides=["Every bridge is inspected each spring.", "Report damage to the roads office.",
                "Lengths are given between the abutments."],
        sign=rng.choice(["$", "€", "£"]))


@world
def castles(rng):
    return World(
        docs="the heritage booklet|my castle notes|the <heritage|local history> society booklet", title="Heritage booklet",
        items=[f"{p} Castle" for p in places(rng, rng.randint(3, 5))],
        topics=[
            Topic("founding date", "date", "", a_day(1080, 1500), "the date building began",
                  tells="The first stone of {it} was laid on {v}.|By the old records, {it} was begun on {v}.",
                  asks="When was the first stone of {it} laid?|When did building start on {it}?|When was {it} begun?",
                  again="And when was it begun?|When was the first stone laid?",
                  says="The first stone of {it} was laid on {v}.|Building began on {v}."),
            Topic("towers", "count", "tower", between(2, 18), "the number of towers",
                  tells="{It} keeps {v} along its walls.|{v} still stand along the walls of {it}.",
                  asks="How many towers does {it} have?|How many towers are still standing at {it}?|"
                       "How many towers has {it} got?",
                  again="And how many towers?|How many towers are left?",
                  says="{It} has {v}.|{v} still stand at {it}."),
            Topic("entry fee", "money", "", cents(4, 22, 50), "the entry fee",
                  tells="Adults pay {v} to enter {it}.|Admission to {it} is {v} for an adult.",
                  asks="How much does it cost to get into {it}?|What's the entry fee for {it}?|"
                       "How much is an adult ticket for {it}?",
                  again="And the ticket?|What does it cost to get in?",
                  says="An adult ticket for {it} is {v}.|Entry is {v}.", sums={"each": "ticket"}),
            Topic("last tour", "time", "", a_time(14, 18, 15), "the time of the last tour",
                  tells="The last guided tour of {it} sets off at {v}.|{It} runs its last guided tour at {v}.",
                  asks="When is the last guided tour of {it}?|What time does the last tour of {it} start?|"
                       "How late can I join a tour of {it}?",
                  again="And the last tour?|When does the last tour start?",
                  says="The last tour of {it} starts at {v}.|The last one sets off at {v}."),
            Topic("builder", "name", "", someone, "the builder",
                  tells="{It} was raised by {v}, a wool merchant.|{v} had {it} built to guard the ford.",
                  asks="Who built {it}?|Who had {it} built?|Who raised {it}?",
                  again="And who built it?|Who had it built?",
                  says="{v} built {it}.|It was built by {v}."),
            Topic("moat", "yes", "", one_of(True, False), "the moat",
                  tells=("{It} is still ringed by a moat.|A water-filled moat surrounds {it}.",
                         "{It} never had a moat.|There is no moat at {it}."),
                  asks="Does {it} have a moat?|Is there a moat round {it}?|Is {it} surrounded by water?",
                  again="And a moat?|Does it have a moat?",
                  says=("Yes, {it} has a moat.|Yes, a moat surrounds {it}.",
                        "No, {it} has no moat.|No, there's no moat at {it}.")),
            Topic("wall thickness", "measure", "m", tenths(1, 6), "the thickness of the walls",
                  tells="The walls of {it} are {v} thick at the base.|{Its} walls reach {v} in thickness.",
                  asks="How thick are the walls of {it}?|How thick are {its} walls?|"
                       "What's the thickness of the walls at {it}?",
                  again="And how thick are the walls?|How thick are its walls?",
                  says="{Its} walls are {v} thick.|The walls are {v} thick."),
        ],
        asides=["Children must be kept off the battlements.", "The booklet is sold at every gate.",
                "Some rooms close in winter."],
        sign=rng.choice(["$", "€", "£"]))


_SHIPS = ["Grey Petrel", "Saltwind", "Hollin May", "Brave Ostrel", "North Lantern", "Silver Wren", "Kittiwake Star",
          "Tamsin Rose", "Ellen Fair", "Windle Queen", "Marram", "Dawn Skerry"]


@world
def old_ships(rng):
    return World(
        docs="the maritime museum catalogue|my ship notes|the harbour trust's register", title="Historic ships register",
        items=[f"the {n}" for n in rng.sample(_SHIPS, rng.randint(3, 5))],
        topics=[
            Topic("launch date", "date", "", a_day(1840, 1950), "the launch date",
                  tells="{It} was launched on {v}.|{It} first took to the water on {v}.",
                  asks="When was {it} launched?|When did {it} first go into the water?|On what date was {it} launched?",
                  again="And when was it launched?|When did it first go into the water?",
                  says="{It} was launched on {v}.|It went into the water on {v}."),
            Topic("length", "measure", "m", between(14, 90), "the length",
                  tells="{It} measures {v} from bow to stern.|{Its} hull is {v} long.",
                  asks="How long is {it}?|What's {its} length?|How long is {it} from bow to stern?",
                  again="And how long is it?|What's its length?",
                  says="{It} is {v} long.|It measures {v} from bow to stern."),
            Topic("crew", "count", "sailor", between(4, 60), "the size of the crew",
                  tells="{It} sailed with a crew of {v}.|In service {it} needed {v} on board.",
                  asks="How big was the crew of {it}?|How many sailors did {it} carry?|How many crew did {it} need?",
                  again="And the crew?|How many sailors did it carry?",
                  says="{It} had a crew of {v}.|It carried {v}."),
            Topic("home port", "name", "", lambda r: places(r, 1)[0], "the home port",
                  tells="{It} was registered at {v}.|{Its} home port was {v}.",
                  asks="What was the home port of {it}?|Where was {it} registered?|Which port did {it} sail from?",
                  again="And its home port?|Where was it registered?",
                  says="{Its} home port was {v}.|It was registered at {v}."),
            Topic("cargo", "text", "", one_of("salt fish", "timber", "roofing slate", "grain", "coal", "wool bales",
                                              "passengers and mail", "barrels of herring"), "the cargo",
                  tells="{It} mostly carried {v}.|In trade {it} hauled {v} along the coast.",
                  asks="What did {it} carry?|What cargo did {it} haul?|What was {it} used to carry?",
                  again="And what did it carry?|What cargo did it carry?",
                  says="{It} carried {v}.|Mostly {v}."),
            Topic("sailing", "yes", "", one_of(True, False), "a note on sailing",
                  tells=("{It} still sails on summer weekends.|{It} is kept in sailing order.",
                         "{It} no longer sails and rests in dry dock.|{It} is on show ashore and does not sail."),
                  asks="Does {it} still sail?|Can {it} still go to sea?|Is {it} still in sailing order?",
                  again="And does it still sail?|Does it still go out?",
                  says=("Yes, {it} still sails.|Yes, {it} still goes out in summer.",
                        "No, {it} no longer sails.|No, {it} stays ashore.")),
        ],
        asides=["Visitors may go below deck with a guide.", "The register lists only ships still afloat or on show.",
                "Photographs of each ship hang in the museum hall."])


@world
def football_clubs(rng):
    return World(
        docs="the club yearbook|the <league|supporters'> handbook|my football notes", title="Club yearbook",
        items=[f"{p} {rng.choice(['FC', 'Athletic', 'Town', 'Albion', 'City'])}" for p in places(rng, rng.randint(3, 5))],
        pronoun="the club",
        topics=[
            Topic("founding date", "date", "", a_day(1878, 1990), "the founding date",
                  tells="{It} was founded on {v}.|{It} dates from a meeting held on {v}.",
                  asks="When was {it} founded?|On what date was {it} founded?|When did {it} start?",
                  again="And when was it founded?|When did it start?",
                  says="{It} was founded on {v}.|It goes back to {v}."),
            Topic("ground capacity", "count", "seat", between(800, 32000, 100), "the capacity of the ground",
                  tells="{Its} ground holds {v}.|The home ground of {it} has {v}.",
                  asks="How many seats does {its} ground have?|How big is the ground of {it}?|"
                       "How many fans fit in {its} stadium?",
                  again="And how many seats?|How many fans does the ground hold?",
                  says="{Its} ground has {v}.|The ground holds {v}.", sums={"fits": "fan"}),
            Topic("season ticket", "money", "", cents(90, 600, 500), "the price of a season ticket",
                  tells="A season ticket at {it} costs {v} for adults.|Adults pay {v} for a season ticket with {it}.|"
                        "{It} sells adult season tickets at {v}.",
                  asks="How much is a season ticket for {it}?|What does {it} charge for a season ticket?|"
                       "What's the price of a season ticket at {it}?",
                  again="And a season ticket?|What does a season ticket cost?",
                  says="A season ticket for {it} is {v}.|It's {v} for the season.", sums={"each": "season ticket"}),
            Topic("coach", "name", "", someone, "the coach",
                  tells="{It} is coached by {v}.|{v} took over as head coach of {it} last summer.",
                  asks="Who coaches {it}?|Who's the head coach of {it}?|Who's in charge of the team at {it}?",
                  again="And the coach?|Who's the coach?",
                  says="{v} coaches {it}.|The head coach is {v}."),
            Topic("colours", "text", "", one_of("green and white hoops", "all red", "blue with a white collar",
                                                "black and amber stripes", "sky blue and navy", "white with red sleeves",
                                                "orange and black"), "the club colours",
                  tells="{It} plays in {v}.|At home {it} wears {v}.",
                  asks="What colours does {it} play in?|What does {it} wear at home?|What's {its} home kit?",
                  again="And the colours?|What colours does it play in?",
                  says="{It} plays in {v}.|The home kit is {v}."),
            Topic("league titles", "count", "title", between(1, 24), "the number of league titles",
                  tells="{It} has won {v} in the county league.|{Its} trophy cabinet holds {v} from the county league.",
                  asks="How many league titles has {it} won?|How many times has {it} won the league?|"
                       "How many titles does {it} have?",
                  again="And how many titles?|How many times has it won the league?",
                  says="{It} has won {v}.|{v} so far."),
        ],
        asides=["Fixtures are printed at the back.", "All grounds have a family stand.",
                "The yearbook is put together by the supporters' trust."],
        sign=rng.choice(["$", "€", "£"]))


@world
def chess_tournaments(rng):
    kinds = ["Open", "Rapid", "Spring Cup", "Chess Festival", "Winter Classic", "Congress"]
    return World(
        docs="the tournament <entry forms|prospectus>|my chess club notes|the club's tournament list",
        title="Tournament prospectus",
        items=[f"the {p} {k}" for p, k in zip(places(rng, 4), rng.sample(kinds, 4))][:rng.randint(3, 4)],
        topics=[
            Topic("entry fee", "money", "", cents(10, 80, 100), "the entry fee",
                  tells="Entry to {it} is {v} per player.|Players pay {v} to enter {it}.|"
                        "The fee for {it} is {v}, payable at registration.",
                  asks="What's the entry fee for {it}?|How much does it cost to play in {it}?|How much do I pay to enter {it}?",
                  again="And the entry fee?|How much does it cost to enter?",
                  says="Entry to {it} is {v}.|The fee is {v} per player.", sums={"each": "player"}),
            Topic("rounds", "count", "round", between(3, 15), "the number of rounds",
                  tells="{It} is played over {v}.|{It} has {v}, one each evening.",
                  asks="How many rounds does {it} have?|How many games will I play at {it}?|Over how many rounds is {it} played?",
                  again="And how many rounds?|How many games is that?",
                  says="{It} has {v}.|There are {v}."),
            Topic("start date", "date", "", a_day(2026, 2027), "the start date",
                  tells="Round one of {it} is played on {v}.|{It} opens on {v}.",
                  asks="When does {it} start?|What's the first day of {it}?|On what date does {it} begin?",
                  again="And when does it start?|What's the first day?",
                  says="{It} starts on {v}.|Round one is on {v}."),
            Topic("player limit", "count", "player", between(16, 200, 4), "the player limit",
                  tells="{It} is limited to {v}.|No more than {v} may enter {it}.",
                  asks="How many players can enter {it}?|What's the player limit for {it}?|How many places are there in {it}?",
                  again="And the limit?|How many players can enter?",
                  says="{It} takes up to {v}.|The limit is {v}.", sums={"fits": "player"}),
            Topic("arbiter", "name", "", someone, "the arbiter",
                  tells="The chief arbiter of {it} is {v}.|{v} will act as arbiter at {it}.|{It} has {v} as chief arbiter.",
                  asks="Who is the arbiter at {it}?|Who's the chief arbiter for {it}?|Who will referee the games at {it}?",
                  again="And the arbiter?|Who's the arbiter?",
                  says="{v} is the arbiter at {it}.|The arbiter is {v}."),
            Topic("time control", "text", "", one_of("ninety minutes with no increment", "an hour plus thirty seconds a move",
                                                     "fifteen minutes plus ten seconds a move",
                                                     "two hours for the whole game", "twenty-five minutes flat",
                                                     "forty minutes plus five seconds a move"), "the time control",
                  tells="Games at {it} are played at {v}.|{It} uses a time control of {v}.",
                  asks="What's the time control at {it}?|How much time do players get at {it}?|"
                       "How long does each player have per game at {it}?",
                  again="And the time control?|How much time does each player get?",
                  says="{It} uses {v}.|Each player gets {v}."),
            Topic("first prize", "money", "", cents(100, 3000, 10000), "the first prize",
                  tells="The winner of {it} takes home {v}.|First prize at {it} is {v}.|{It} pays its winner {v}.",
                  asks="What's the first prize at {it}?|How much does the winner of {it} get?|What does {it} pay the winner?",
                  again="And the first prize?|How much does the winner get?",
                  says="First prize at {it} is {v}.|The winner gets {v}."),
        ],
        asides=["Mobile phones must be switched off in the playing hall.", "Sets and clocks are provided.",
                "Late entries are taken only if places remain."],
        sign=rng.choice(["$", "€", "£"]))


@world
def concerts(rng):
    groups = ["Quartet", "Trio", "Choir", "Brass Band", "Ensemble", "Chamber Orchestra", "Consort"]
    return World(
        docs="the concert listings|my ticket emails|the <festival|season> programme", title="Concert listings",
        items=[f"the {h} {rng.choice(groups)}" for h in rng.sample(_HOUSES, rng.randint(3, 5))],
        topics=[
            Topic("start time", "time", "", a_time(18, 22, 15), "the start time",
                  tells="{It} takes the stage at {v}.|{Its} concert begins at {v}.",
                  asks="When does {it} come on?|What time does the concert by {it} start?|When is {it} on stage?",
                  again="And when does it start?|What time does it begin?",
                  says="{It} comes on at {v}.|The concert starts at {v}."),
            Topic("length", "span", "minute", between(45, 150, 5), "the length of the concert",
                  tells="{Its} concert runs for {v} with no interval.|Expect {it} to perform for {v}.",
                  asks="How long does {it} perform for?|How long is the concert by {it}?|How many minutes is {it} on stage?",
                  again="And how long is it?|How long does it run?",
                  says="{It} performs for {v}.|The concert lasts {v}.",
                  sums={"begin": "{it} comes on", "done": "the concert is over"}),
            Topic("ticket price", "money", "", cents(12, 85, 50), "the ticket price",
                  tells="Tickets for {it} are {v}.|A ticket to hear {it} costs {v}.",
                  asks="How much are tickets for {it}?|What does a ticket for {it} cost?|How much is it to see {it}?",
                  again="And the tickets?|How much is a ticket?",
                  says="Tickets for {it} are {v}.|A ticket costs {v}.", sums={"each": "ticket"}),
            Topic("venue", "name", "", _place_name([" Town Hall", " Corn Exchange", " Chapel", " Assembly Rooms",
                                                    " Bandstand"]), "the venue",
                  tells="{It} performs at {v}.|{Its} concert is held at {v}.",
                  asks="Where is {it} playing?|Where's the concert by {it}?|What's the venue for {it}?",
                  again="And where is it?|What's the venue?",
                  says="{It} performs at {v}.|The concert is at {v}."),
            Topic("date", "date", "", a_day(2026, 2027), "the date of the concert",
                  tells="{It} performs on {v}.|{Its} next concert falls on {v}.",
                  asks="What date is the concert by {it}?|On what day does {it} perform?|When is {it} giving its concert?",
                  again="And the date?|What day is it?",
                  says="{It} performs on {v}.|The concert is on {v}."),
            Topic("seating", "yes", "", one_of(True, False), "the seating",
                  tells=("All seats for {it} are numbered.|{It} performs to a seated audience.",
                         "{Its} concert is standing only.|{It} performs to a standing crowd."),
                  asks="Is the concert by {it} seated?|Will I have a seat for {it}?|Are there seats at the concert by {it}?",
                  again="And is it seated?|Are there seats?",
                  says=("Yes, the concert by {it} is seated.|Yes, every seat for {it} is numbered.",
                        "No, {it} performs to a standing crowd.|No, the concert by {it} is standing only.")),
        ],
        asides=["Doors open half an hour before the start.", "Latecomers are seated between pieces.",
                "No recording is allowed."],
        sign=rng.choice(["$", "€", "£"]))


_SUBJECTS = ["Coastal Geology", "Medieval Trade", "Applied Statistics", "Field Botany", "Urban Planning",
             "Glass Chemistry", "Folk Music", "Soil Science", "Map Making", "Early Printing", "Tidal Engineering"]


@world
def university_courses(rng):
    return World(
        docs="the course catalogue|my study plan|the <faculty|university> handbook", title="Course catalogue",
        items=[f"{s} {rng.randrange(101, 400)}" for s in rng.sample(_SUBJECTS, rng.randint(3, 5))],
        pronoun="the course",
        topics=[
            Topic("credits", "count", "credit", between(2, 30), "the number of credits",
                  tells="{It} carries {v}.|Passing {it} earns {v}.",
                  asks="How many credits is {it} worth?|How many credits do I get for {it}?|What's {it} worth in credits?",
                  again="And the credits?|How many credits is it worth?",
                  says="{It} is worth {v}.|You get {v} for {it}."),
            Topic("weekly hours", "span", "hour", between(2, 16), "the weekly hours",
                  tells="{It} meets for {v} a week.|Students on {it} spend {v} a week in class.",
                  asks="How many hours a week is {it}?|How much class time does {it} have each week?|"
                       "How many teaching hours a week does {it} have?",
                  again="And how many hours a week?|How much class time is it?",
                  says="{It} meets for {v} a week.|It's {v} a week."),
            Topic("lecturer", "name", "", someone, "the lecturer",
                  tells="{It} is taught by {v}.|The lecturer for {it} is {v}.",
                  asks="Who teaches {it}?|Who's the lecturer for {it}?|Who gives the lectures in {it}?",
                  again="And who teaches it?|Who's the lecturer?",
                  says="{v} teaches {it}.|The lecturer is {v}."),
            Topic("places", "count", "student", between(12, 240, 2), "the number of places",
                  tells="{It} is capped at {v}.|There is room for {v} on {it}.",
                  asks="How many students can take {it}?|How many places are there on {it}?|How big is the class for {it}?",
                  again="And how many places?|How many students can take it?",
                  says="{It} takes {v}.|There's room for {v}.", sums={"fits": "student"}),
            Topic("assessment", "text", "", one_of("a written exam", "a field report", "an oral exam", "two essays",
                                                   "a group project", "a portfolio", "weekly quizzes"), "the assessment",
                  tells="{It} is assessed by {v}.|Grades on {it} come from {v}.",
                  asks="How is {it} assessed?|How is {it} graded?|What's the assessment for {it}?",
                  again="And the assessment?|How is it graded?",
                  says="{It} is assessed by {v}.|It's graded on {v}."),
            Topic("start date", "date", "", a_day(2026, 2027), "the start date",
                  tells="Teaching for {it} begins on {v}.|{It} starts on {v}.",
                  asks="When does {it} start?|What's the first day of {it}?|When do classes for {it} begin?",
                  again="And when does it start?|When do classes begin?",
                  says="{It} starts on {v}.|Classes begin on {v}."),
        ],
        asides=["Some courses need a placement test.", "Reading lists are sent a month ahead.",
                "Courses may move rooms at short notice."])


@world
def exam_rules(rng):
    return World(
        docs="the exam rules|the exam notice|my school letters", title="Exam regulations",
        items=rng.sample(["the algebra exam", "the geography exam", "the French oral", "the chemistry practical",
                          "the history paper", "the music theory exam", "the biology exam"], rng.randint(3, 5)),
        topics=[
            Topic("duration", "span", "minute", between(40, 200, 5), "the length",
                  tells="{It} lasts {v}.|Candidates have {v} to complete {it}.",
                  asks="How long is {it}?|How much time do we get for {it}?|How long does {it} last?",
                  again="And how long is it?|How much time do we get?",
                  says="{It} lasts {v}.|You get {v}.", sums={"begin": "{it} starts", "done": "it ends"}),
            Topic("calculator", "yes", "", one_of(True, False), "the rule on calculators",
                  tells=("{It} allows a basic calculator.|Calculators may be used in {it}.",
                         "{It} must be done without a calculator.|No calculators are allowed in {it}."),
                  asks="Can I use a calculator in {it}?|Are calculators allowed in {it}?|Is a calculator allowed for {it}?",
                  again="And a calculator?|Can I bring a calculator?",
                  says=("Yes, calculators are allowed in {it}.|Yes, you can use a calculator in {it}.",
                        "No, {it} is done without a calculator.|No, calculators aren't allowed in {it}.")),
            Topic("pass mark", "percent", "", between(35, 80), "the pass mark",
                  tells="The pass mark for {it} is {v}.|To pass {it}, candidates need {v} of the marks.|"
                        "{It} is passed with {v} or more.",
                  asks="What's the pass mark for {it}?|What score do I need to pass {it}?|What percentage do I need for {it}?",
                  again="And the pass mark?|What do I need to pass?",
                  says="The pass mark for {it} is {v}.|You need {v} to pass."),
            Topic("room", "text", "", one_of("the main hall", "the sports hall", "the library annexe", "the old chapel",
                                             "the drama studio", "the upstairs lab", "the dining room"), "the room",
                  tells="{It} is sat in {v}.|Candidates for {it} go to {v}.",
                  asks="Where is {it} held?|Which room is {it} in?|Where do I go for {it}?",
                  again="And where is it?|Which room is it in?",
                  says="{It} is held in {v}.|It's in {v}."),
            Topic("entry deadline", "date", "", a_day(2026, 2027), "the entry deadline",
                  tells="Entries for {it} close on {v}.|Register for {it} no later than {v}.|{It} takes no entries after {v}.",
                  asks="When do entries close for {it}?|What's the last day to register for {it}?|By when must I sign up for {it}?",
                  again="And the deadline?|When do entries close?",
                  says="Entries for {it} close on {v}.|The last day to register is {v}."),
            Topic("resit fee", "money", "", cents(15, 90, 500), "the resit fee",
                  tells="A resit of {it} costs {v}.|Candidates who fail {it} may resit it for {v}.",
                  asks="How much does it cost to resit {it}?|What's the resit fee for {it}?|What do I pay to take {it} again?",
                  again="And a resit?|How much is a resit?",
                  says="A resit of {it} costs {v}.|The resit fee is {v}.", sums={"each": "resit"}),
        ],
        asides=["Bags stay at the back of the room.", "Arrive fifteen minutes early.",
                "Phones must be handed in before the start."],
        sign=rng.choice(["$", "€", "£"]))


@world
def library_loans(rng):
    return World(
        docs="the library rules|the loan conditions|my library card leaflet", title="Library loan rules",
        items=rng.sample(["the audiobook", "the board game", "the DVD", "the magazine", "the e-reader", "the art print",
                          "the telescope", "the music score", "the travel guide", "the laptop"], rng.randint(3, 4)),
        topics=[
            Topic("loan period", "span", "day", between(3, 42), "the loan period",
                  tells="{It} may be borrowed for {v}.|The loan period for {it} is {v}.",
                  asks="How long can I keep {it}?|For how many days can I borrow {it}?|What's the loan period for {it}?",
                  again="And how long can I keep it?|What's the loan period?",
                  says="You can keep {it} for {v}.|The loan period is {v}.",
                  sums={"start": "I borrowed {it}", "end": "it is due back"}),
            Topic("late fee", "money", "", lambda r: F(r.randrange(10, 400, 10), 100), "the late fee",
                  tells="Overdue fines on {it} are {v} a day.|{It} costs {v} for every day it is late.",
                  asks="What's the late fee for {it}?|How much is the fine if {it} is late?|"
                       "What do I pay for each day {it} is overdue?",
                  again="And the fine?|How much if it's late?",
                  says="The fine for {it} is {v} a day.|It's {v} for each day late.", sums={"each": "day"}),
            Topic("renewals", "count", "time", between(1, 12), "the number of renewals",
                  tells="{It} can be renewed {v}.|Renew {it} up to {v} online.",
                  asks="How many times can I renew {it}?|How often can {it} be renewed?|How many renewals do I get on {it}?",
                  again="And renewals?|How many times can I renew it?",
                  says="{It} can be renewed {v}.|Up to {v}."),
            Topic("home use", "yes", "", one_of(True, False), "the rule on home use",
                  tells=("{It} may be taken home.|Members can take {it} home.",
                         "{It} must stay in the library.|{It} is for use in the reading room only."),
                  asks="Can I take {it} home?|Is {it} for home use?|Can {it} leave the library?",
                  again="And can I take it home?|Can it leave the library?",
                  says=("Yes, you can take {it} home.|Yes, {it} can go home with you.",
                        "No, {it} stays in the library.|No, {it} is for the reading room only.")),
            Topic("shelf", "text", "", one_of("at the counter", "on the ground floor", "in the basement stacks",
                                              "in the children's corner", "on the second floor", "behind the front desk",
                                              "in the local studies room"), "the shelf location",
                  tells="{It} is kept {v}.|You'll find {it} {v}.",
                  asks="Where is {it} kept?|Where do I find {it} in the library?|Where in the library is {it}?",
                  again="And where is it?|Where do I find it?",
                  says="{It} is kept {v}.|You'll find it {v}."),
        ],
        asides=["Loans can be renewed at the desk or online.", "Lost items must be paid for.",
                "Members need a valid card."],
        sign=rng.choice(["$", "€", "£"]))


@world
def zoo_animals(rng):
    names = rng.sample(["Pip", "Mango", "Tova", "Kiri", "Bosco", "Nell", "Juno", "Rumi", "Ozzy", "Sable"], 5)
    kinds = rng.sample(["tapir", "zebra", "snow leopard", "camel", "sea lion", "bison", "giraffe",
                        "elk", "okapi", "yak"], 5)
    return World(
        docs="the zoo's animal cards|the keeper notes|my zoo guide", title="Animal card",
        items=[f"{n} the {k}" for n, k in zip(names, kinds)][:rng.randint(3, 5)],
        topics=[
            Topic("feeding time", "time", "", a_time(9, 17, 15), "the feeding time",
                  tells="{It} is fed at {v} every day.|Keepers feed {it} at {v}.",
                  asks="When is {it} fed?|What time is feeding for {it}?|When can I watch {it} being fed?",
                  again="And feeding time?|When is it fed?",
                  says="{It} is fed at {v}.|Feeding is at {v}."),
            Topic("daily food", "measure", "kg", lambda r: F(r.randint(30, 160), 10), "the daily ration",
                  tells="{It} eats {v} of food a day.|The daily ration for {it} is {v}.",
                  asks="How much does {it} eat a day?|How much food does {it} get each day?|What's the daily ration for {it}?",
                  again="And how much does it eat?|How much food a day?",
                  says="{It} eats {v} a day.|The daily ration is {v}."),
            Topic("age", "span", "year", between(1, 24), "the age",
                  tells="{It} is {v} old.|{It} turned {v} old this spring.",
                  asks="How old is {it}?|What age is {it}?|How many years old is {it}?",
                  again="And how old is it?|What age is it?",
                  says="{It} is {v} old.|It's {v} old."),
            Topic("keeper", "name", "", someone, "the keeper",
                  tells="{It} is looked after by {v}.|{Its} keeper is {v}.",
                  asks="Who looks after {it}?|Who is {its} keeper?|Which keeper cares for {it}?",
                  again="And the keeper?|Who looks after it?",
                  says="{v} looks after {it}.|The keeper is {v}."),
            Topic("enclosure", "text", "", one_of("the Rainforest House", "the Lakeside Paddock", "the Mountain Walk",
                                                  "the Night House", "the Savannah Yard", "the River Bank",
                                                  "the Bamboo Garden"), "the enclosure",
                  tells="{It} lives in {v}.|Visitors can see {it} in {v}.",
                  asks="Where does {it} live?|Where can I see {it}?|Which part of the zoo is {it} in?",
                  again="And where is it?|Where can I see it?",
                  says="{It} lives in {v}.|You'll find {it} in {v}."),
            Topic("born at the zoo", "yes", "", one_of(True, False), "the birthplace",
                  tells=("{It} was born at the zoo.|{It} has lived here since birth.",
                         "{It} came to the zoo from another park.|{It} was not born here."),
                  asks="Was {it} born at the zoo?|Has {it} always lived here?|Is {it} zoo-born?",
                  again="And was it born here?|Was it born at the zoo?",
                  says=("Yes, {it} was born at the zoo.|Yes, {it} has lived here since birth.",
                        "No, {it} came from another park.|No, {it} wasn't born here.")),
        ],
        asides=["Please do not feed the animals.", "Keeper talks are listed at the gate.",
                "Some animals rest out of sight at midday."])


@world
def museum_pieces(rng):
    return World(
        docs="the museum catalogue|my notes from the museum|the collection records", title="Collection record",
        items=rng.sample(["the Saltmarsh tapestry", "the silver chalice", "the carved oak chest", "the iron astrolabe",
                          "the painted harp", "the glass lantern", "the whalebone comb", "the jade seal",
                          "the pewter clock"], rng.randint(3, 5)),
        topics=[
            Topic("acquisition date", "date", "", a_day(1905, 2024), "the acquisition date",
                  tells="{It} entered the collection on {v}.|The museum acquired {it} on {v}.",
                  asks="When did the museum get {it}?|When was {it} added to the collection?|"
                       "Since when has the museum had {it}?",
                  again="And when did it arrive?|When was it added?",
                  says="{It} came to the museum on {v}.|It was acquired on {v}."),
            Topic("weight", "measure", "kg", lambda r: F(r.randint(2, 400), 10), "the weight",
                  tells="{It} has a recorded weight of {v}.|On the conservators' scale {it} came to {v}.",
                  asks="How heavy is {it}?|What does {it} weigh?|How much does {it} weigh?",
                  again="And its weight?|How heavy is it?",
                  says="{Its} recorded weight is {v}.|It weighs {v}."),
            Topic("display place", "text", "", one_of("in the long gallery", "in the treasury room", "in the east wing",
                                                      "beside the main stairs", "in Gallery Two", "in the map room",
                                                      "in the cellar vault"), "the display place",
                  tells="{It} is displayed {v}.|Visitors will find {it} {v}.",
                  asks="Where is {it} displayed?|Where in the museum can I see {it}?|Which part of the museum is {it} in?",
                  again="And where is it shown?|Where can I see it?",
                  says="{It} is shown {v}.|You'll find it {v}."),
            Topic("insured value", "money", "", cents(2000, 900000, 100000), "the insured value",
                  tells="{It} is insured for {v}.|The insurance value of {it} stands at {v}.",
                  asks="What is {it} insured for?|How much is {it} insured for?|What's the insurance value of {it}?",
                  again="And the insurance?|What's it insured for?",
                  says="{It} is insured for {v}.|The insured value is {v}."),
            Topic("donor", "name", "", someone, "the donor",
                  tells="{It} was given to the museum by {v}.|{v} donated {it} to the town.",
                  asks="Who gave {it} to the museum?|Who donated {it}?|Whose gift was {it}?",
                  again="And who gave it?|Who donated it?",
                  says="{v} gave {it} to the museum.|It was a gift from {v}."),
            Topic("age", "span", "year", between(60, 600, 10), "the age",
                  tells="{It} was made {v} ago.|Experts believe {it} was made {v} ago.",
                  asks="How old is {it}?|How long ago was {it} made?|What age is {it}?",
                  again="And how old is it?|How long ago was it made?",
                  says="{It} is {v} old.|It was made {v} ago."),
        ],
        asides=["Flash photography is not allowed.", "Records are checked against the stores each year.",
                "Some pieces are rotated off display."],
        sign=rng.choice(["$", "€", "£"]))


_RUNS = ["Blackcap", "Fox Gully", "Hare's Leap", "Ptarmigan", "Long Couloir", "Granite Bowl", "Owl Glade", "Cornice",
         "Larch Wood", "Chamois"]


@world
def ski_slopes(rng):
    lifts = ["Summit", "Pine", "Glacier", "Eagle", "Valley", "Sunrise", "Ridge", "Meadow"]
    return World(
        docs="the piste map|the resort guide|my ski trip notes", title="Piste guide",
        items=[f"the {n} run" for n in rng.sample(_RUNS, rng.randint(3, 5))],
        topics=[
            Topic("length", "measure", "m", between(400, 4800, 50), "the length",
                  tells="{It} is {v} long from top to bottom.|From the lift station {it} winds down for {v}.",
                  asks="How long is {it}?|What's the length of {it}?|How far is it from the top of {it} to the bottom?",
                  again="And how long is it?|How far is it to the bottom?",
                  says="{It} is {v} long.|It runs {v} top to bottom."),
            Topic("vertical drop", "measure", "m", between(90, 1100, 10), "the vertical drop",
                  tells="{It} falls {v} from start to finish.|The vertical drop on {it} is {v}.",
                  asks="How much vertical drop does {it} have?|How far does {it} fall from top to bottom?|"
                       "How many metres does {it} descend?",
                  again="And the drop?|How far does it fall?",
                  says="{It} drops {v}.|The vertical drop is {v}."),
            Topic("lift", "name", "", lambda r: f"the {r.choice(lifts)} {r.choice(['chair', 'gondola', 'drag lift', 'T-bar'])}",
                  "the lift",
                  tells="Skiers reach {it} by {v}.|{It} is served by {v}.",
                  asks="Which lift goes up to {it}?|What lift do I take for {it}?|How do I get up to {it}?",
                  again="And which lift?|What lift serves it?",
                  says="Take {v} for {it}.|{It} is served by {v}."),
            Topic("closing time", "time", "", a_time(13, 17, 15), "the closing time",
                  tells="{It} closes at {v} each day.|Patrols sweep {it} at {v}, after which it is closed.",
                  asks="When does {it} close?|What time is {it} shut for the day?|Until when is {it} open?",
                  again="And when does it close?|When is it shut?",
                  says="{It} closes at {v}.|It shuts at {v}."),
            Topic("snowmaking", "yes", "", one_of(True, False), "the snowmaking details",
                  tells=("{It} is covered by snow cannons.|Artificial snow keeps {it} open in thin winters.",
                         "{It} relies on natural snow only.|There are no snow cannons on {it}."),
                  asks="Does {it} have snowmaking?|Are there snow cannons on {it}?|Is {it} covered by artificial snow?",
                  again="And snowmaking?|Are there snow cannons?",
                  says=("Yes, {it} has snow cannons.|Yes, {it} has artificial snow.",
                        "No, {it} relies on natural snow.|No, there are no snow cannons on {it}.")),
            Topic("steepest gradient", "percent", "", between(12, 70), "the steepest gradient",
                  tells="At its steepest {it} reaches a gradient of {v}.|{Its} steepest pitch is {v}.",
                  asks="How steep is {it} at its steepest?|What's the steepest gradient on {it}?|"
                       "What's the maximum gradient of {it}?",
                  again="And the steepest part?|How steep does it get?",
                  says="{It} reaches {v} at its steepest.|The steepest pitch is {v}."),
        ],
        asides=["Runs may close without notice in high wind.", "Helmets are strongly advised.",
                "The piste map is reprinted each season."])


@world
def food_markets(rng):
    kinds = ["farmers' market", "street food market", "fish market", "flower market", "cheese market", "harvest market"]
    return World(
        docs="the market leaflets|the council's market list|my food shopping notes", title="Market guide",
        items=[f"the {p} {k}" for p, k in zip(places(rng, 5), rng.sample(kinds, 5))][:rng.randint(3, 5)],
        topics=[
            Topic("market day", "text", "", one_of("every Saturday", "on Thursday evenings", "on the first Sunday of the month",
                                                   "on Tuesdays and Fridays", "every Wednesday morning",
                                                   "on the last Saturday of the month", "daily except Mondays"),
                  "the market day",
                  tells="{It} is held {v}.|Stalls for {it} go up {v}.",
                  asks="When is {it} on?|On which days is {it} held?|What day is {it}?",
                  again="And when is it on?|What day is it held?",
                  says="{It} is held {v}.|It's {v}."),
            Topic("opening time", "time", "", a_time(6, 19, 30), "the opening time",
                  tells="Trading at {it} begins at {v}.|{It} opens to shoppers at {v}.",
                  asks="What time does {it} open?|When does trading start at {it}?|How early can I shop at {it}?",
                  again="And when does it open?|What time does trading start?",
                  says="{It} opens at {v}.|Trading starts at {v}."),
            Topic("stall fee", "money", "", cents(15, 120, 500), "the stall fee",
                  tells="Traders pay {v} for a stall at {it}.|A stall at {it} costs {v} a day.|"
                        "{It} lets stalls to traders at {v} a day.",
                  asks="How much does a stall at {it} cost?|What's the stall fee at {it}?|"
                       "What does {it} charge traders for a stall?",
                  again="And the stall fee?|How much is a stall?",
                  says="A stall at {it} costs {v}.|The stall fee is {v}.", sums={"each": "stall"}),
            Topic("stalls", "count", "stall", between(15, 160), "the number of stalls",
                  tells="{It} has room for {v}.|Up to {v} trade at {it}.",
                  asks="How many stalls are there at {it}?|How big is {it}, in stalls?|How many traders does {it} have room for?",
                  again="And how many stalls?|How many stalls does it have?",
                  says="{It} has {v}.|There are {v} at {it}."),
            Topic("organiser", "name", "", someone, "the organiser",
                  tells="{It} is organised by {v}.|Traders wishing to join {it} should write to {v}.",
                  asks="Who organises {it}?|Who runs {it}?|Who do I contact to get a stall at {it}?",
                  again="And the organiser?|Who runs it?",
                  says="{v} organises {it}.|It's run by {v}."),
            Topic("covered", "yes", "", one_of(True, False), "the weather cover",
                  tells=("{It} is held in a covered hall.|{It} goes ahead under cover whatever the weather.",
                         "{It} is held in the open air.|{It} has no roof and closes in heavy rain."),
                  asks="Is {it} under cover?|Is {it} indoors?|Will I stay dry at {it} if it rains?",
                  again="And is it covered?|Is it indoors?",
                  says=("Yes, {it} is under cover.|Yes, {it} is held indoors.",
                        "No, {it} is in the open air.|No, {it} has no roof.")),
        ],
        asides=["Bring your own bags.", "Most traders take cards.", "Dogs on leads are welcome."],
        sign=rng.choice(["$", "€", "£"]))


@world
def guided_tours(rng):
    return World(
        docs="the tour brochure|the tourist office leaflets|our holiday booking", title="Tour brochure",
        items=[f"the {t} tour" for t in rng.sample(["harbour", "old town", "ghost", "cathedral roof", "street art",
                                                     "night sky", "mill", "riverside", "rooftop", "tram depot"],
                                                    rng.randint(3, 5))],
        topics=[
            Topic("duration", "span", "minute", between(40, 180, 10), "the length",
                  tells="{It} takes about {v}.|Allow {v} for {it}.",
                  asks="How long is {it}?|How long does {it} take?|How much time should I set aside for {it}?",
                  again="And how long is it?|How long does it take?",
                  says="{It} takes {v}.|It lasts {v}.", sums={"begin": "{it} sets off", "done": "it finishes"}),
            Topic("price", "money", "", cents(6, 45, 50), "the price",
                  tells="Places on {it} cost {v} each.|{It} is priced at {v} a head.",
                  asks="How much is {it}?|What does a place on {it} cost?|What's the price of {it}?",
                  again="And the price?|What does a place cost?",
                  says="{It} costs {v} a head.|A place is {v}.", sums={"each": "place"}),
            Topic("group size", "count", "visitor", between(6, 40), "the group size",
                  tells="{It} takes groups of up to {v}.|No more than {v} join {it} at a time.",
                  asks="How many people can go on {it}?|How big are the groups on {it}?|What's the group limit for {it}?",
                  again="And the group size?|How many people can go?",
                  says="{It} takes up to {v}.|Groups are capped at {v}.", sums={"fits": "visitor", "lots": "group"}),
            Topic("meeting point", "text", "", one_of("the fountain in the square", "the steps of the old bank",
                                                      "the tourist office door", "the clock tower", "the harbour gates",
                                                      "the statue of the ferryman", "the market cross"), "the meeting point",
                  tells="{It} meets at {v}.|Join {it} at {v}.",
                  asks="Where does {it} meet?|Where do I join {it}?|Where's the meeting point for {it}?",
                  again="And where does it meet?|Where do I join it?",
                  says="{It} meets at {v}.|Meet at {v}."),
            Topic("guide", "name", "", someone, "the guide",
                  tells="{It} is led by {v}.|Your guide on {it} is {v}.",
                  asks="Who leads {it}?|Who's the guide on {it}?|Who takes {it}?",
                  again="And who leads it?|Who's the guide?",
                  says="{v} leads {it}.|The guide is {v}."),
            Topic("start time", "time", "", a_time(9, 21, 15), "the start time",
                  tells="{It} leaves at {v}.|{It} sets off at {v} sharp.",
                  asks="What time does {it} start?|When does {it} leave?|When does {it} set off?",
                  again="And what time does it start?|When does it leave?",
                  says="{It} starts at {v}.|It sets off at {v}."),
            Topic("step-free", "yes", "", one_of(True, False), "the access details",
                  tells=("{It} is step-free throughout.|{It} suits wheelchair users.",
                         "{It} includes steep steps.|{It} is not suitable for wheelchairs."),
                  asks="Is {it} step-free?|Can I do {it} in a wheelchair?|Is {it} suitable for wheelchairs?",
                  again="And is it step-free?|Can I do it in a wheelchair?",
                  says=("Yes, {it} is step-free.|Yes, {it} suits wheelchair users.",
                        "No, {it} has steep steps.|No, {it} isn't suitable for wheelchairs.")),
        ],
        asides=["Tours go ahead in light rain.", "Book at the tourist office.", "Comfortable shoes are advised."],
        sign=rng.choice(["$", "€", "£"]))


@world
def novel_characters(rng):
    return World(
        docs="my notes on <the novel|the book>|the character list|the reading group's notes", title="Character notes",
        items=full_names(rng, rng.randint(3, 5)), pronoun="",
        topics=[
            Topic("age", "span", "year", between(9, 88), "the age",
                  tells="At the start of the book {it} is {v} old.|{It} is {v} old when the story opens.",
                  asks="How old is {it}?|What age is {it} in the book?|How old is {it} when the story begins?",
                  again="And how old is the character?|What age is the character?",
                  says="{It} is {v} old.|{It} is {v} old when the story opens."),
            Topic("home town", "name", "", lambda r: places(r, 1)[0], "the home town",
                  tells="{It} grew up in {v}.|{It} comes from {v}, a fishing town.",
                  asks="Where does {it} come from?|Where did {it} grow up?|What's {its} home town?",
                  again="And where is the character from?|Where did the character grow up?",
                  says="{It} comes from {v}.|{Its} home town is {v}."),
            Topic("job", "text", "", one_of("a clockmaker", "a ferry pilot", "a schoolteacher", "a mapmaker", "a baker",
                                            "a lighthouse keeper", "a court clerk", "a bookbinder"), "the job",
                  tells="{It} works as {v}.|By trade {it} is {v}.",
                  asks="What does {it} do for a living?|What's {its} job?|What work does {it} do?",
                  again="And what does the character do?|What's the character's job?",
                  says="{It} is {v}.|{It} works as {v}."),
            Topic("first appearance", "text", "", lambda r: f"chapter {r.randint(1, 40)}", "the first appearance",
                  tells="{It} first appears in {v}.|Readers meet {it} in {v}.",
                  asks="In which chapter does {it} first appear?|When do we first meet {it}?|Where in the book does {it} turn up first?",
                  again="And where does the character first appear?|In which chapter do we meet the character?",
                  says="{It} first appears in {v}.|You meet {it} in {v}."),
            Topic("best friend", "name", "", someone, "the best friend",
                  tells="{Its} closest friend is {v}.|{It} confides in {v} throughout the book.",
                  asks="Who is {its} best friend?|Who does {it} confide in?|Who's {its} closest friend in the book?",
                  again="And the character's best friend?|Who does the character confide in?",
                  says="{Its} closest friend is {v}.|{It} confides in {v}."),
            Topic("leaves home", "yes", "", one_of(True, False), "the ending",
                  tells=("By the last chapter {it} has left home for good.|{It} leaves home in the final part of the book.",
                         "{It} never leaves home in the book.|{It} stays at home to the very end."),
                  asks="Does {it} leave home in the book?|Does {it} ever move away?|Does {it} leave home by the end?",
                  again="And does the character leave home?|Does the character move away?",
                  says=("Yes, {it} leaves home by the end.|Yes, {it} moves away.",
                        "No, {it} never leaves home.|No, {it} stays at home.")),
        ],
        asides=["The story is told in three parts.", "Some names change in the second edition.",
                "The group meets again next month."])


@world
def planets(rng):
    return World(
        docs="the star chart|my story bible|the worldbuilding notes", title="Star system notes",
        items=rng.sample(["Varnis", "Oleth", "Kestara", "Tumbrel", "Isca", "Morrow", "Pellan", "Quira", "Zethe",
                          "Aundra"], rng.randint(3, 5)),
        topics=[
            Topic("moons", "count", "moon", between(1, 20), "the number of moons",
                  tells="{It} has {v}.|{It} is circled by {v}.",
                  asks="How many moons does {it} have?|How many moons go round {it}?|How many moons circle {it}?",
                  again="And how many moons?|How many moons does it have?",
                  says="{It} has {v}.|It's circled by {v}."),
            Topic("day length", "span", "hour", between(9, 70), "the length of a day",
                  tells="A day on {it} lasts {v}.|{It} turns once every {v}.",
                  asks="How long is a day on {it}?|How long does {it} take to turn once?|How many hours is a day on {it}?",
                  again="And the day?|How long is a day there?",
                  says="A day on {it} lasts {v}.|It turns once every {v}."),
            Topic("year length", "span", "day", between(80, 2000), "the length of a year",
                  tells="{It} circles the star once every {v}.|A year on {it} is {v} long.",
                  asks="How long is a year on {it}?|How long does {it} take to go round the star?|How many days is a year on {it}?",
                  again="And a year?|How long is a year there?",
                  says="A year on {it} lasts {v}.|It goes round the star every {v}."),
            Topic("gravity", "percent", "", between(20, 250, 5), "the gravity",
                  tells="Gravity on {it} is {v} of the standard.|{It} pulls at {v} of standard gravity.",
                  asks="How strong is gravity on {it}?|What's the gravity like on {it}?|How much gravity does {it} have?",
                  again="And the gravity?|How strong is gravity there?",
                  says="Gravity on {it} is {v} of the standard.|It's {v} of standard gravity."),
            Topic("discoverer", "name", "", someone, "the discoverer",
                  tells="{It} was first charted by {v}.|{v} named {it} after a lost ship.",
                  asks="Who first charted {it}?|Who discovered {it}?|Who named {it}?",
                  again="And who charted it?|Who discovered it?",
                  says="{v} first charted {it}.|It was found by {v}."),
            Topic("rings", "yes", "", one_of(True, False), "the ring details",
                  tells=("{It} wears a broad ring of ice.|Bright rings circle {it}.",
                         "{It} has no rings.|No rings circle {it}."),
                  asks="Does {it} have rings?|Are there rings round {it}?|Is {it} ringed?",
                  again="And rings?|Does it have rings?",
                  says=("Yes, {it} has rings.|Yes, {it} is ringed.",
                        "No, {it} has no rings.|No, there are no rings round {it}.")),
            Topic("colour", "text", "", one_of("rust red", "pale green", "deep violet", "milky white", "copper brown",
                                               "ice blue", "banded gold and grey"), "the colour",
                  tells="Seen from space, {it} is {v}.|{It} shows {v} through a telescope.",
                  asks="What colour is {it}?|What does {it} look like from space?|What colour is {it} through a telescope?",
                  again="And its colour?|What colour is it?",
                  says="{It} is {v}.|It looks {v}."),
        ],
        asides=["All of this is made up for the story.", "The star itself is a small orange one.",
                "Names follow the old sailors' charts."])


@world
def textbook_chapters(rng):
    return World(
        docs="the textbook|my course book|the study guide", title="Textbook contents",
        items=[f"the {t} chapter" for t in rng.sample(["rivers", "weather", "fractions", "volcanoes", "trade routes",
                                                        "magnetism", "maps", "forces", "coastlines"], rng.randint(3, 5))],
        topics=[
            Topic("pages", "count", "page", between(8, 60), "the number of pages",
                  tells="{It} runs to {v}.|{It} fills {v} of the book.",
                  asks="How many pages is {it}?|How long is {it}, in pages?|How many pages does {it} have?",
                  again="And how many pages?|How many pages is it?",
                  says="{It} is {v} long.|It runs to {v}."),
            Topic("exercises", "count", "exercise", between(5, 60), "the number of exercises",
                  tells="{It} ends with {v}.|There are {v} at the end of {it}.",
                  asks="How many exercises are in {it}?|How many exercises does {it} have?|"
                       "How many practice questions come with {it}?",
                  again="And the exercises?|How many exercises are there?",
                  says="{It} has {v}.|There are {v}."),
            Topic("reading time", "span", "minute", between(20, 120, 5), "the reading time",
                  tells="{It} takes about {v} to read.|Set aside {v} to read {it}.",
                  asks="How long does {it} take to read?|How much time do I need to read {it}?|"
                       "How long will it take me to get through {it}?",
                  again="And how long to read it?|How long will it take?",
                  says="{It} takes {v} to read.|Allow {v}.",
                  sums={"begin": "I start reading {it}", "done": "I reach the end"}),
            Topic("author", "name", "", someone, "the author",
                  tells="{It} was written by {v}.|{v} wrote {it}.",
                  asks="Who wrote {it}?|Who's the author of {it}?|Who is {it} by?",
                  again="And who wrote it?|Who's the author?",
                  says="{v} wrote {it}.|It's by {v}."),
            Topic("test date", "date", "", a_day(2026, 2027), "the test date",
                  tells="The class test on {it} is set for {v}.|{It} will be tested on {v}.",
                  asks="When is the test on {it}?|When will we be tested on {it}?|What date is the test for {it}?",
                  again="And the test?|When is the test?",
                  says="The test on {it} is on {v}.|The test is on {v}."),
            Topic("answers", "yes", "", one_of(True, False), "the answers",
                  tells=("Answers for {it} are printed at the back.|{It} has its answers at the back of the book.",
                         "{It} has no printed answers.|The answers for {it} are kept by the teacher."),
                  asks="Are the answers to {it} in the book?|Does {it} come with answers?|"
                       "Can I check my answers for {it} in the book?",
                  again="And the answers?|Are the answers in the book?",
                  says=("Yes, the answers for {it} are at the back.|Yes, {it} has answers in the book.",
                        "No, {it} has no printed answers.|No, the teacher keeps the answers for {it}.")),
        ],
        asides=["Key words are printed in bold.", "Each chapter starts with a short summary.",
                "Diagrams are numbered within each chapter."])


@world
def village_festivals(rng):
    kinds = ["harvest fair", "lantern festival", "apple festival", "regatta", "midsummer fair", "cheese fair",
             "kite festival", "folk festival"]
    return World(
        docs="the festival committee minutes|the village newsletter|the parish notices", title="Festival committee minutes",
        items=[f"the {p} {k}" for p, k in zip(places(rng, 5), rng.sample(kinds, 5))][:rng.randint(3, 5)],
        topics=[
            Topic("date", "date", "", a_day(2026, 2027), "the date",
                  tells="The committee agreed to hold {it} on {v}.|{It} will take place on {v}.",
                  asks="When is {it}?|What date is {it} this year?|On what day is {it} held?",
                  again="And when is it?|What's the date?",
                  says="{It} is on {v}.|It takes place on {v}."),
            Topic("length", "span", "day", between(1, 16), "the number of days",
                  tells="The committee agreed that {it} should run for {v}.|{It} will last {v}.",
                  asks="How many days does {it} last?|How long does {it} run?|For how many days is {it} on?",
                  again="And how long does it last?|How many days is it on?",
                  says="{It} lasts {v}.|It runs for {v}.", sums={"start": "{it} opens", "end": "it is over"}),
            Topic("entry charge", "money", "", cents(1, 12, 50), "the entry charge",
                  tells="Entry to {it} was set at {v}.|Members voted to charge {v} for entry to {it}.|"
                        "{It} will charge {v} at the gate.",
                  asks="How much does it cost to get into {it}?|What's the entry charge for {it}?|How much are tickets for {it}?",
                  again="And the entry charge?|How much is it to get in?",
                  says="Entry to {it} is {v}.|It costs {v} to get in.", sums={"each": "ticket"}),
            Topic("chair", "name", "", someone, "the chair of the committee",
                  tells="{v} will chair the committee for {it}.|{It} is chaired this year by {v}.",
                  asks="Who chairs {it}?|Who's in charge of organising {it}?|Who heads the committee for {it}?",
                  again="And who chairs it?|Who's in charge?",
                  says="{v} chairs {it}.|The chair is {v}."),
            Topic("volunteers", "count", "volunteer", between(8, 120), "the number of volunteers",
                  tells="The committee asked for {v} to help at {it}.|{It} needs {v} to run.",
                  asks="How many volunteers does {it} need?|How many helpers are wanted for {it}?|"
                       "How many people are needed to run {it}?",
                  again="And how many volunteers?|How many helpers are needed?",
                  says="{It} needs {v}.|They're asking for {v}."),
            Topic("main event", "text", "", one_of("a tug of war across the stream", "a parade of decorated carts",
                                                   "a pie-baking contest", "a lantern walk at dusk", "a sheepdog show",
                                                   "a raft race on the millpond", "a bonfire on the green"), "the main event",
                  tells="The highlight of {it} will be {v}.|{It} closes with {v}.",
                  asks="What's the main event at {it}?|What's the highlight of {it}?|What's the big event at {it}?",
                  again="And the main event?|What's the highlight?",
                  says="The highlight of {it} is {v}.|It's {v}."),
        ],
        asides=["Apologies were received from two members.", "The minutes of the last meeting were approved.",
                "Any other business was held over."],
        sign=rng.choice(["$", "€", "£"]))


@world
def weather_stations(rng):
    return World(
        docs="the weather station log|the station register|my weather notes", title="Station log",
        items=[f"the {p} station" for p in places(rng, rng.randint(3, 5))],
        topics=[
            Topic("altitude", "measure", "m", between(5, 2400, 5), "the altitude",
                  tells="{It} sits {v} above sea level.|The instruments of {it} stand at {v}.",
                  asks="How high is {it}?|At what altitude is {it}?|How far above sea level is {it}?",
                  again="And its altitude?|How high up is it?",
                  says="{It} is {v} above sea level.|It sits at {v}."),
            Topic("rainfall", "count", "millimetre", between(300, 2800, 10), "the yearly rainfall",
                  tells="{It} logs {v} of rain in an average year.|Yearly rainfall at {it} averages {v}.",
                  asks="How much rain falls at {it} in a year?|What's the yearly rainfall at {it}?|How wet is it at {it}?",
                  again="And the rainfall?|How much rain does it get?",
                  says="{It} gets {v} of rain a year.|Yearly rainfall is {v}."),
            Topic("record high", "count", "degree", between(24, 44), "the record high",
                  tells="The highest temperature logged at {it} is {v}.|{It} once recorded {v}, its highest reading.",
                  asks="What's the hottest it has been at {it}?|What's the record high at {it}?|"
                       "What's the highest temperature recorded at {it}?",
                  again="And the record high?|What's the hottest it has been?",
                  says="The record high at {it} is {v}.|It once reached {v}."),
            Topic("observer", "name", "", someone, "the observer",
                  tells="Readings at {it} are taken by {v}.|{v} keeps the log at {it}.|{It} is looked after by {v}, who keeps the log.",
                  asks="Who takes the readings at {it}?|Who keeps the log at {it}?|Who's the observer at {it}?",
                  again="And who keeps the log?|Who takes the readings?",
                  says="{v} keeps the log at {it}.|The observer is {v}."),
            Topic("reading time", "time", "", a_time(6, 10, 15), "the time of the daily reading",
                  tells="{It} sends its morning report at {v}.|The daily reading at {it} is taken at {v}.",
                  asks="When is the daily reading at {it}?|What time does {it} send its report?|At what time is {it} read each day?",
                  again="And the reading time?|When is the reading taken?",
                  says="The reading at {it} is taken at {v}.|It reports at {v}."),
            Topic("staffed", "yes", "", one_of(True, False), "the staffing",
                  tells=("{It} is staffed all year.|An observer lives on site at {it}.",
                         "{It} runs unattended.|{It} is fully automatic, with no one on site."),
                  asks="Is {it} staffed?|Does anyone work at {it}?|Is there an observer on site at {it}?",
                  again="And is it staffed?|Is anyone on site?",
                  says=("Yes, {it} is staffed.|Yes, someone is on site at {it}.",
                        "No, {it} runs unattended.|No, {it} is automatic.")),
            Topic("first record", "date", "", a_day(1870, 2015), "the date of the first record",
                  tells="{It} began recording on {v}.|The first entry in the log of {it} is dated {v}.",
                  asks="When did {it} start recording?|When was {it} set up?|Since when has {it} kept records?",
                  again="And when did it start?|When was it set up?",
                  says="{It} began recording on {v}.|Its log starts on {v}."),
        ],
        asides=["All times are local.", "Gaps in the log are marked in red.", "Temperatures are in degrees Celsius."])


@world
def mountain_huts(rng):
    return World(
        docs="the hut directory|the alpine club handbook|my trekking notes", title="Hut directory",
        items=[f"the {n} hut" for n in rng.sample(["Kestrel", "Grey Col", "Ravenstone", "Snowfinch", "High Tarn",
                                                    "Iron Gap", "Storm Ridge", "Edelweiss"], rng.randint(3, 5))],
        topics=[
            Topic("beds", "count", "bed", between(8, 90), "the number of beds",
                  tells="{It} has {v} in shared rooms.|There are {v} at {it}, all in bunk rooms.",
                  asks="How many beds does {it} have?|How many people can sleep at {it}?|How many beds are there at {it}?",
                  again="And how many beds?|How many can sleep there?",
                  says="{It} has {v}.|There are {v} at {it}.", sums={"fits": "hiker"}),
            Topic("altitude", "measure", "m", between(1200, 3400, 10), "the altitude",
                  tells="{It} stands at {v}.|{It} lies {v} above sea level, just below the pass.",
                  asks="How high is {it}?|At what height is {it}?|What altitude is {it} at?",
                  again="And how high is it?|At what height is it?",
                  says="{It} stands at {v}.|It's at {v}."),
            Topic("night price", "money", "", cents(25, 95, 50), "the price of a night",
                  tells="A night at {it} with dinner costs {v}.|Half board at {it} is {v} per person.|"
                        "{It} charges {v} a night, dinner included.",
                  asks="How much is a night at {it}?|What does {it} charge per night?|What's the price of a night at {it}?",
                  again="And a night there?|How much per night?",
                  says="A night at {it} is {v}.|It's {v} a night with dinner.", sums={"each": "night"}),
            Topic("walk up", "span", "minute", between(45, 300, 15), "the time of the walk up",
                  tells="From the valley, the walk up to {it} takes {v}.|Allow {v} for the walk up to {it}.|{It} is {v} on foot from the valley.",
                  asks="How long is the walk up to {it}?|How long does it take to reach {it}?|How long is the climb to {it}?",
                  again="And the walk up?|How long does it take to get there?",
                  says="The walk up to {it} takes {v}.|Allow {v} from the valley.",
                  sums={"begin": "I set off from the valley", "done": "I get to the hut"}),
            Topic("keeper", "name", "", someone, "the hut keeper",
                  tells="{It} is kept by {v} through the summer.|Bookings for {it} go to {v}, the keeper.",
                  asks="Who keeps {it}?|Who runs {it}?|Who do I book {it} with?",
                  again="And who runs it?|Who's the keeper?",
                  says="{v} keeps {it}.|The keeper is {v}."),
            Topic("season", "span", "week", between(6, 26), "the length of the season",
                  tells="{It} opens for {v} each summer.|The season at {it} lasts {v}.",
                  asks="How long is {it} open each summer?|For how many weeks is {it} open?|How long is the season at {it}?",
                  again="And the season?|How many weeks is it open?",
                  says="{It} is open for {v}.|The season is {v}.",
                  sums={"start": "{it} opens for the summer", "end": "it closes"}),
        ],
        asides=["Bring a sleeping bag liner.", "Booking ahead is required in August.",
                "Paths above the huts are not cleared of snow."],
        sign=rng.choice(["€", "€", "£", "$"]))


@world
def bike_routes(rng):
    kinds = ["Cycleway", "Lanes Loop", "Rail Trail", "River Ride", "Orchard Ride"]
    return World(
        docs="the cycling map|the bike route leaflets|my cycling notes", title="Cycle route guide",
        items=[f"the {p} {k}" for p, k in zip(places(rng, 4), rng.sample(kinds, 4))][:rng.randint(3, 4)],
        topics=[
            Topic("distance", "measure", "km", between(12, 160), "the distance",
                  tells="{It} covers {v} from end to end.|Riders on {it} clock up {v}.",
                  asks="How far is {it}?|How many kilometres is {it}?|What distance is {it}?",
                  again="And the distance?|How far is it?",
                  says="{It} is {v}.|It covers {v}."),
            Topic("climbing", "measure", "m", between(50, 2200, 10), "the amount of climbing",
                  tells="{It} has {v} of climbing.|Riders face {v} of ascent on {it}.",
                  asks="How much climbing is on {it}?|How hilly is {it}?|How many metres of climbing does {it} have?",
                  again="And the climbing?|How much climbing is there?",
                  says="{It} has {v} of climbing.|You climb {v} in all."),
            Topic("surface", "text", "", one_of("smooth tarmac", "fine gravel", "packed earth", "old railway ballast",
                                                "cobbles and tarmac", "forest track", "boardwalk and gravel"), "the surface",
                  tells="{It} is mostly {v}.|Expect {v} along {it}.",
                  asks="What's the surface like on {it}?|What surface is {it}?|What will I be riding on along {it}?",
                  again="And the surface?|What's the surface like?",
                  says="{It} is mostly {v}.|Mostly {v}."),
            Topic("start town", "name", "", lambda r: places(r, 1)[0], "the start town",
                  tells="{It} begins in {v}.|Riders set off on {it} from {v}.",
                  asks="Where does {it} start?|Where do I begin {it}?|Which town does {it} start from?",
                  again="And where does it start?|Which town is the start?",
                  says="{It} starts in {v}.|You set off from {v}."),
            Topic("bike hire", "money", "", cents(8, 40, 50), "the price of bike hire",
                  tells="Bikes for {it} can be hired at the start for {v} a day.|{It} has bikes for hire at {v} a day.",
                  asks="How much is bike hire for {it}?|What does it cost to hire a bike for {it}?|"
                       "How much do I pay to rent a bike for {it}?",
                  again="And bike hire?|How much is a bike for the day?",
                  says="Bike hire for {it} is {v} a day.|A bike costs {v} a day.", sums={"each": "day"}),
            Topic("cafés", "count", "café", between(1, 15), "the number of cafés",
                  tells="{It} passes {v} on the way.|Along {it} you will find {v}.",
                  asks="How many cafés are there along {it}?|How many cafés does {it} pass?|"
                       "How many places to stop for coffee are on {it}?",
                  again="And the cafés?|How many cafés are on the way?",
                  says="{It} passes {v}.|There are {v} on the way."),
            Topic("traffic-free", "yes", "", one_of(True, False), "the traffic details",
                  tells=("{It} is traffic-free all the way.|{It} keeps clear of cars from start to end.",
                         "{It} shares some stretches with cars.|Parts of {it} run on busy roads."),
                  asks="Is {it} traffic-free?|Is {it} free of cars?|Is {it} away from traffic?",
                  again="And traffic?|Is it traffic-free?",
                  says=("Yes, {it} is traffic-free.|Yes, there are no cars on {it}.",
                        "No, {it} shares some roads with cars.|No, parts of {it} are on busy roads.")),
        ],
        asides=["Lights are needed after dark.", "Routes are signed in both directions.",
                "Trains along the valley carry bikes."],
        sign=rng.choice(["$", "€", "£"]))
