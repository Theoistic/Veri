# Veri built-in units

*A lightweight language for logic, reasoning and exact computation, designed to be written by language models.*

This is the table of units that ship with the language. It fixes which spellings count as a unit in a unit position ([grammar.md](grammar.md) section 4.3), what kind of quantity each one measures, and its exact size. The code keeps the same table as data in `verilang-core/src/library/unit_table.rs`, and a test compares the two.

Status: Draft for implementation.

## 1. Rules

- **Every factor is exact.** Each unit is defined as an exact fraction of another. Nothing in this table is rounded, so no conversion ever loses precision.
- **Spellings are case-sensitive.** `km` is a unit; `Km` and `KM` are errors with the hint `did you mean: km`. This is what keeps `mL` and `ML` or `K` and `k` from being confused.
- **A unit has a symbol, a word, or both.** Words are accepted in the singular and the plural, and in both English spellings where they differ: `metre`, `metres`, `meter`, `meters`.
- **Words of more than one part use an underscore:** `nautical_mile`, `us_gallon`.
- **A name directly after a number is always a unit.** `3 kg` is a quantity. If the name is not a known spelling, as in `3 x`, the error is `unknown_unit`, a reading error (section 8). If it is a known spelling that is also a value name in scope, as in `2 h` after `let h = 5`, the error is `unit_or_name` ([grammar.md](grammar.md) section 4.3). To multiply, write `3 * x`.
- **A unit stops before a call.** After the first unit, a `*` or `/` continues the unit only if the next token is a known spelling that is not directly followed by `(`. A name followed by `(` is always a call, so `5 USD * min(a, b)` multiplies by the result of the function `min`.
- **An answer is printed with the spelling the program used.** Each unit in a result keeps the spelling the program first used for it (section 2). Three results have a unit the program did not spell: `date - date` prints in `days`, `moment - moment` in `s`, and `time - time` in `min`.
- **A quantity whose number does not end as a decimal prints as `(n unit) / d`.** `1 km / 3` prints `(1 km) / 3`. This is valid Veri and reads back as the same value.
- **A quantity's number is exact: a fraction, or an exact constant.** A constant is any exact number Veri has without a unit: a root, `pi`, `exp(1)`, the values of `sin` and `cos` it keeps, and their sums and products. `pi * r^2` with `r = 3 m` is the area `pi * 9 m^2`, and `sqrt(2) * 3 m` is a length. Such a quantity adds, multiplies, divides, takes whole powers, `sqrt`, `abs` and `in` like any other, and compares as its constant does without the unit. A symbol is never part of one: after `symbol x`, `x * 3 m` is `symbols_left`. A scale with an offset (`degC`, `degF`), date and time arithmetic and `hours_minutes` take only a fraction: elsewhere the error is `no_exact_root`, with the hint to round it first. The printed form is in [output.md](output.md) section 2.
- **A name with two common meanings is not a unit.** `gallon`, `pint`, `ton` and others differ between the US and imperial systems. The plain word is rejected with a hint that names the choices (section 8).
- **`in` is not the inch.** It is a reserved word, and it must be followed by a unit. Otherwise the error is `not_a_unit`, or `unknown_unit` for a spelling listed in section 8 or one that differs from a unit only in case. The inch is `inch` or `inches`.

## 2. Kinds

A kind is what a unit measures. Two quantities can be added or compared only if they have the same kind. In a signature, or anywhere else a type is written, the common kinds have names. Every kind can also be written `Quantity in unit_expr`, which accepts every quantity of the same kind as that unit.

| Kind | Type | Base unit | Built from |
| --- | --- | --- | --- |
| Length | `Length` | `m` | |
| Mass | `Mass` | `kg` | |
| Duration | `Duration` | `s` | |
| Area | `Area` | `m^2` | `Length` squared |
| Volume | `Volume` | `m^3` | `Length` cubed |
| Speed | `Speed` | `m/s` | `Length` per `Duration` |
| Energy | `Energy` | `J` | `Mass` times `Length` squared per `Duration` squared |
| Power | `Power` | `W` | `Mass` times `Length` squared per `Duration` cubed |
| Pressure | `Pressure` | `Pa` | `Mass` per `Length` times `Duration` squared |
| Temperature | `Temperature` | `K` | A base kind; see section 7 |
| Temperature change | `TemperatureChange` | `delta_K` | A base kind; see section 7 |
| Money | `Money in USD`, and so on | the currency itself | One kind per currency |
| Calendar step | `Quantity in months` | `months` | Not a duration; see section 5 |
| Data | `Data` | `bit` | |
| Data rate | `DataRate` | `bit/s` | `Data` per `Duration` |
| Declared unit | `Quantity in apples`, and so on | the unit as declared | One kind per unit declared without a factor |

Any other combination, such as `kg/m^3` or `USD/h`, is a valid quantity with a compound kind. It has no type name of its own, and a type writes it as `Quantity in unit_expr`: `Quantity in kg/m^3`, `Quantity in USD/h`, `Quantity in EUR/USD`. `Quantity in km/h` accepts every speed, whatever its units.

Built-in type and kind names, such as `Length` and `TemperatureChange`, cannot be declared again: the error is `name_taken`, with the message `… is built in`.

### Multiplying and dividing

`*` and `/` on quantities follow one rule.

- Each named unit is one atom with an exponent: `km/h` is `km` to the power 1 and `h` to the power -1.
- Atoms of the same kind merge into the one seen first; the other is converted to it.
- An atom whose exponent reaches zero disappears.
- If the result has no dimension left, it is a plain `Number`.
- Nothing else is simplified. A program that wants another unit converts with `in`.

A compound unit prints its atoms in order of first appearance: those with positive exponents first, joined by `*`, then each with a negative exponent after a `/`, as in `kg*m/s^2`. If every exponent is negative, the first is written with its sign: `s^-1`. Each atom prints with the spelling the program first used for it, unchanged for singular or plural.

| Written | Result |
| --- | --- |
| `10 km / 2 km` | `5` |
| `10 km / 500 m` | `20` |
| `2 m * 3 m` | `6 m^2` |
| `90 min * 80 km/h` | `120 km` |
| `120 kilometres / 1.5 hours` | `80 kilometres/hours` |
| `6 / 3 s` | `2 s^-1` |
| `50 USD * 0.92 EUR/USD` | `46 EUR` |

## 3. Metric

### Length

| Symbol | Words | Exactly |
| --- | --- | --- |
| `nm` | `nanometre(s)`, `nanometer(s)` | 1/1 000 000 000 m |
| | `micrometre(s)`, `micrometer(s)` | 1/1 000 000 m |
| `mm` | `millimetre(s)`, `millimeter(s)` | 1/1000 m |
| `cm` | `centimetre(s)`, `centimeter(s)` | 1/100 m |
| `dm` | `decimetre(s)`, `decimeter(s)` | 1/10 m |
| `m` | `metre(s)`, `meter(s)` | base |
| `km` | `kilometre(s)`, `kilometer(s)` | 1000 m |

### Mass

| Symbol | Words | Exactly |
| --- | --- | --- |
| | `microgram(s)` | 1/1 000 000 g |
| `mg` | `milligram(s)` | 1/1000 g |
| `g` | `gram(s)` | 1/1000 kg |
| `kg` | `kilogram(s)`, `kilo(s)` | base |
| `t` | `tonne(s)` | 1000 kg |

### Volume

| Symbol | Words | Exactly |
| --- | --- | --- |
| `mL` | `millilitre(s)`, `milliliter(s)` | 1/1000 L |
| `cL` | `centilitre(s)`, `centiliter(s)` | 1/100 L |
| `dL` | `decilitre(s)`, `deciliter(s)` | 1/10 L |
| `L` | `litre(s)`, `liter(s)` | 1/1000 m^3 |

Cubic lengths need no entry: `cm^3` and `m^3` are unit expressions.

### Area

| Symbol | Words | Exactly |
| --- | --- | --- |
| `ha` | `hectare(s)` | 10 000 m^2 |

Square lengths need no entry: `m^2` and `km^2` are unit expressions.

### Speed

| Symbol | Exactly |
| --- | --- |
| `kph` | 1 km/h |

### Energy

| Symbol | Words | Exactly |
| --- | --- | --- |
| `J` | `joule(s)` | 1 kg*m^2/s^2 |
| `kJ` | `kilojoule(s)` | 1000 J |
| `Wh` | `watt_hour(s)` | 3600 J |
| `kWh` | `kilowatt_hour(s)` | 1000 Wh |
| `cal` | `calorie(s)` | 4.184 J |
| `kcal` | `kilocalorie(s)` | 1000 cal |

`cal` is the thermochemical calorie. A food label's "Calorie" is a `kcal`.

### Power

| Symbol | Words | Exactly |
| --- | --- | --- |
| `W` | `watt(s)` | 1 J/s |
| `kW` | `kilowatt(s)` | 1000 W |

### Pressure

| Symbol | Words | Exactly |
| --- | --- | --- |
| `Pa` | `pascal(s)` | 1 J/m^3 |
| `kPa` | `kilopascal(s)` | 1000 Pa |
| | `bar(s)` | 100 000 Pa |

An energy, a power or a pressure is the same kind as the compound unit it equals: `1 W * 1 h in kWh` is `0.001 kWh`, and `1 kg*m^2/s^2 = 1 J` is true.

### Data

| Symbol | Words | Exactly |
| --- | --- | --- |
| | `bit(s)` | base |
| `kbit` | `kilobit(s)` | 1000 bit |
| `Mbit` | `megabit(s)` | 1000 kbit |
| `Gbit` | `gigabit(s)` | 1000 Mbit |
| `B` | `byte(s)` | 8 bit |
| `kB` | `kilobyte(s)` | 1000 B |
| `MB` | `megabyte(s)` | 1000 kB |
| `GB` | `gigabyte(s)` | 1000 MB |
| `TB` | `terabyte(s)` | 1000 GB |
| `KiB` | `kibibyte(s)` | 1024 B |
| `MiB` | `mebibyte(s)` | 1024 KiB |
| `GiB` | `gibibyte(s)` | 1024 MiB |
| `TiB` | `tebibyte(s)` | 1024 GiB |

### Data rate

| Symbol | Exactly |
| --- | --- |
| `kbps` | 1 kbit/s |
| `Mbps` | 1 Mbit/s |
| `Gbps` | 1 Gbit/s |

## 4. Time

| Symbol | Words | Exactly |
| --- | --- | --- |
| | `nanosecond(s)` | 1/1 000 000 000 s |
| | `microsecond(s)` | 1/1 000 000 s |
| `ms` | `millisecond(s)` | 1/1000 s |
| `s` | `second(s)`, `sec`, `secs` | base |
| `min` | `minute(s)`, `mins` | 60 s |
| `h` | `hour(s)`, `hr`, `hrs` | 3600 s |
| `d` | `day(s)` | 86 400 s |
| `wk` | `week(s)` | 7 d |

A day is always 86 400 seconds. There are no leap seconds and no daylight saving in the language.

## 5. Calendar steps

| Words | Exactly |
| --- | --- |
| `month(s)` | base |
| `year(s)` | 12 months |
| `decade(s)` | 10 years |
| `century`, `centuries` | 100 years |

- A calendar step can be added to or subtracted from a `Date` or a `Moment`, and added to another calendar step. In a type it is written `Quantity in months`.
- It cannot be converted to days or any other duration, because months and years vary in length. `1 year in days` is the error `cannot_convert`, with the hint `subtract two dates to count days`.
- Adding months to a date that would land past the end of a month gives the last day of that month: `date(2026, 1, 31) + 1 month` is `date(2026, 2, 28)`.
- On a moment the date is clamped in the same way, and the time and the offset do not change.

## 6. Imperial and US customary

### Length

| Symbol | Words | Exactly |
| --- | --- | --- |
| | `inch`, `inches` | 0.0254 m |
| `ft` | `foot`, `feet` | 12 inches |
| `yd` | `yard(s)` | 3 ft |
| `mi` | `mile(s)` | 1760 yd, which is 1609.344 m |
| `nmi` | `nautical_mile(s)` | 1852 m |

### Mass

| Symbol | Words | Exactly |
| --- | --- | --- |
| `oz` | `ounce(s)` | 1/16 lb |
| `lb` | `pound(s)`, `lbs` | 0.45359237 kg |
| `st` | `stone(s)` | 14 lb |
| | `short_ton(s)` | 2000 lb |
| | `long_ton(s)` | 2240 lb |

### Area

| Words | Exactly |
| --- | --- |
| `acre(s)` | 43 560 ft^2, which is 4046.8564224 m^2 |

### Volume, US

| Words | Exactly |
| --- | --- |
| `us_gallon(s)` | 231 inch^3, which is 3.785411784 L |
| `us_quart(s)` | 1/4 us_gallon |
| `us_pint(s)` | 1/8 us_gallon |
| `us_cup(s)` | 1/16 us_gallon |
| `us_fluid_ounce(s)` | 1/128 us_gallon |
| `us_tablespoon(s)` | 1/2 us_fluid_ounce |
| `us_teaspoon(s)` | 1/3 us_tablespoon |

### Volume, imperial

| Words | Exactly |
| --- | --- |
| `imperial_gallon(s)` | 4.54609 L |
| `imperial_quart(s)` | 1/4 imperial_gallon |
| `imperial_pint(s)` | 1/8 imperial_gallon |
| `imperial_fluid_ounce(s)` | 1/160 imperial_gallon |

### Speed

| Symbol | Words | Exactly |
| --- | --- | --- |
| `mph` | | 1 mi/h |
| `kn` | `knot(s)` | 1 nmi/h |

Other speeds are unit expressions: `km/h`, `m/s`, `ft/s`.

### Pressure

| Symbol | Exactly |
| --- | --- |
| `psi` | 4.4482216152605 kg*m/s^2/inch^2 |

That is the force of gravity, 9.80665 m/s^2, on one pound, per square inch.

## 7. Temperature and currency

### Temperature

| Symbol | Words | Exactly |
| --- | --- | --- |
| `K` | `kelvin` | base |
| `degC` | `celsius` | K minus 273.15 |
| `degF` | `fahrenheit` | degC times 9/5, plus 32 |

### Temperature change

| Symbol | Exactly |
| --- | --- |
| `delta_K` | base |
| `delta_degC` | 1 delta_K |
| `delta_degF` | 5/9 delta_K |

Temperature and temperature change are two base kinds.

- A temperature minus a temperature is a change in the first operand's scale: `25 degC - 68 degF` is `5 delta_degC`.
- A temperature plus or minus a change is a temperature.
- A change plus or minus a change is a change.
- A temperature plus a temperature is an error.
- A temperature cannot be multiplied, divided or used in a compound unit. The one exception: a temperature in `K` may be multiplied or divided by a number, and stays a temperature in `K`: `2 * 300 K` is `600 K`. Likewise `abs(t)` and `-t` are refused for a temperature in `degC` or `degF` and allowed in `K`; a minus written before a literal, `-5 degC`, is part of the reading.
- Compound units use the change units: `delta_degC/h`, never `degC/h`. `(30 degC - 20 degC) / 2 h` is `5 delta_degC/h`.
- Each of these errors is `kind_mismatch`, with the hint `use delta_degC for a change in temperature`.

### Currency

Each currency is a kind of its own, written as its three-letter ISO 4217 code. There are no words such as `dollars` and no exchange rates. The symbols `$`, `€` and `£` are slips (section 8).

Thirty currencies are built in:

```
USD EUR GBP JPY CHF CAD AUD NZD
SEK NOK DKK ISK PLN CZK HUF RON
TRY CNY HKD SGD KRW INR IDR THB
MXN BRL ZAR ILS AED SAR
```

A program can declare any other with `unit`, for example `unit BTC` or `unit VND`. A host declares units with `Session::declare_unit`, which takes the text of a `unit` statement without its keyword: `Session::declare_unit("BTC")`, `Session::declare_unit("apple or apples")` or `Session::declare_unit("dozen = 12 apples")`. Host units can be used in tool signatures.

Declaring a currency that is already built in is allowed and changes nothing. This is the one exception to the rule that a name cannot be declared twice. It exists so that a program which declares the currencies it uses runs the same on every version of the runtime, whether or not that version already knows the code.

- Amounts are exact numbers. The language does not round to cents; a program that wants two decimals asks for them.
- A rate is an ordinary compound quantity that the question or a tool supplies: `0.92 EUR/USD`, of the type `Quantity in EUR/USD`. Multiplying `50 USD` by it gives `46 EUR` (section 2).

## 8. Names that are rejected with a hint

A name directly after a number is always read as a unit. If it is not a known spelling, the error is `unknown_unit` (`unknown unit: …`), a reading error. Its hint is the first of these that applies ([grammar.md](grammar.md) section 4.3, "Quantities and units", states the rule):

1. the hint in the table below;
2. `did you mean: …`, for a known spelling that differs only in case, or, when the spelling written has at least three characters, is within edit distance 1 of it, or 2 when it has at least six: `3 Km` gives `did you mean: km`;
3. otherwise `to multiply write: 3 * x`, with the program's own number and name, as for `3 x`.

| Written | Error | Hint |
| --- | --- | --- |
| `gallon`, `gallons` | `unknown_unit` | `say which: us_gallon or imperial_gallon` |
| `quart`, `quarts` | `unknown_unit` | `say which: us_quart or imperial_quart` |
| `pint`, `pints` | `unknown_unit` | `say which: us_pint or imperial_pint` |
| `fluid_ounce`, `fluid_ounces` | `unknown_unit` | `say which: us_fluid_ounce or imperial_fluid_ounce` |
| `cup`, `cups` | `unknown_unit` | `use us_cup` |
| `tablespoon`, `tablespoons` | `unknown_unit` | `use us_tablespoon` |
| `teaspoon`, `teaspoons` | `unknown_unit` | `use us_teaspoon` |
| `ton`, `tons` | `unknown_unit` | `say which: tonne (1000 kg), short_ton or long_ton` |
| `l` | `unknown_unit` | `use L for litre` |
| `kmh` | `unknown_unit` | `use km/h` |
| `mpg` | `unknown_unit` | `say which: mi/us_gallon or mi/imperial_gallon` |
| `tsp` | `unknown_unit` | `use us_teaspoon` |
| `tbsp` | `unknown_unit` | `use us_tablespoon` |
| `gal` | `unknown_unit` | `say which: us_gallon or imperial_gallon` |
| `floz` | `unknown_unit` | `say which: us_fluid_ounce or imperial_fluid_ounce` |
| `yr`, `yrs` | `unknown_unit` | `use year` |
| `sqft` | `unknown_unit` | `use ft^2` |
| `sqm` | `unknown_unit` | `use m^2` |
| `cc` | `unknown_unit` | `use cm^3` |
| `pct`, `percent` | `unknown_unit` | `write 5%` |
| `dollar`, `dollars`, `buck`, `bucks` | `unknown_unit` | `use USD` |
| `euro`, `euros` | `unknown_unit` | `use EUR` |
| `cent`, `cents` | `unknown_unit` | `write 0.05 USD` |
| `C` | `unknown_unit` | `use degC` |
| `F` | `unknown_unit` | `use degF` |
| `$`, `€`, `£` | `slip` | `use the currency code after the number: 5 USD` |
| `°`, as in `°C` or `°F` | `slip` | `use degC, degF` |

`in` must be followed by a unit. A spelling after `in` that is listed in the table above, or that differs from a known spelling only in case, is `unknown_unit` with the hints above: `d in Km` gives `did you mean: km`. Edit distance is not used after `in`. Anything else after `in` is `not_a_unit`, so `x in xs` and `x in set` give the membership hint below. Its hint is the first of these that applies:

1. after `solve … for x`: `solve takes no range; use find for whole numbers or estimate for a numerical root`;
2. before `offset(`: `to change the offset write: at_offset(…, offset(…))`;
3. before a name, a number, a text or a bracket: `to test membership write: xs contains x`, with the program's own values, so `1 in [1, 2]` gives `to test membership write: [1, 2] contains 1`;
4. after a bare number with nothing that can start a value after `in`: `for inches write: 5 inch`, with the program's own number.

## 9. Tests this table requires

- One corpus case per row: a conversion to the base unit, with the exact expected output.
- Round trip: converting any unit to any other of its kind and back gives the starting value exactly.
- Every rejected spelling in section 8, singular and plural, has an error case in `corpus/errors/`. So does each of the three hints of `unknown_unit`, each of the four hints of `not_a_unit`, a spelling after `in` that differs from a unit only in case, and the calendar-step hint of `cannot_convert`.
- Each example in the table of section 2, and each temperature rule in section 7, has a corpus case with the exact expected output.
- A quantity whose number does not end as a decimal prints as `(n unit) / d`, and the printed text reads back as the same value.
- A spelling directly followed by `(` is a call: `5 USD * min(a, b)` has a corpus case.
- No built-in spelling equals a reserved word, and no two rows share a spelling. A test over the table checks both.
