//! The starting library, quantities and dates.
//!
//! The functions are those of library.md and the units those of units.md.
//! Each list is kept as data in one place, `table` and `unit_table`.

mod collection;
mod date;
mod number;
mod table;
mod text;
mod unit;
mod unit_table;

pub use table::{Cost, FUNCTIONS, Function, Stated};
pub use unit_table::{
    CURRENCIES, KINDS, Kind, KindRow, REJECTED, Ratio, Rejected, UNITS, Unit, unit,
};
