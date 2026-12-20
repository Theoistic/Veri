//! The starting library, quantities and dates.
//!
//! The functions are those of library.md and the units those of units.md.
//! Each list is kept as data in one place, `table` and `unit_table`.

mod algebra;
pub(crate) mod algorithms;
mod calendar;
mod call;
mod collection;
mod date;
mod number;
pub mod scaled;
mod table;
mod text;
mod unit;
mod unit_table;

pub use table::{Cost, FUNCTIONS, Function, Stated};
pub use unit_table::{
    CURRENCIES, KINDS, Kind, KindRow, REJECTED, Ratio, Rejected, UNITS, Unit, unit,
};

pub use date::{
    DAY_SECONDS, Date, MAX_OFFSET_MINUTES, MAX_YEAR, MIN_YEAR, Moment, add_days, add_months,
    date_diff, date_step, day_number, days_in_month, dim_date_step, dim_time_step, fmt_date,
    fmt_offset, fmt_time, from_day_number, is_leap_year, is_valid_date, make_date, make_time,
    offset_minutes, time_diff, time_parts, time_step, weekday,
};
pub use unit::{
    BaseKind, CompoundUnit, DeclaredBy, Dimension, MAX_EXPONENT, Measure, Problem, Quantity,
    QuantityError, UnitRegistry, dim_add, dim_compare, dim_convert, dim_div, dim_div_mod, dim_mul,
    dim_pow, dim_sub,
};
mod precheck;
mod signature;
pub use call::{LibCx, LibError, LibResult, call};
pub use number::empty_quantity_sum;
pub use precheck::{LiteralProblem, NAT_NEEDS, check_literals, precheck, whole_literal_problem};
pub use scaled::{Scaled, ScaledError};
pub use signature::{
    CallProblem, Chosen, ORDERED, SigType, Signature, TypeVar, forms, is_library_function,
    library_names, resolve_call, signatures,
};
pub use text::contains_piece;
