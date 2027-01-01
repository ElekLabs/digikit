//! A knob of the firmware: the stock parameter row behind its code ([`stock_row`]) and where that row lies ([`StockRows`]).
#![cfg_attr(not(test), no_std)]

mod stock_row;
mod table;

pub use stock_row::{check, is_knob, machine, names, StockNames, StockRow};
pub use stock_row::{NAME_WORD, OWNER_NAME_WORD, SHORT_NAME_WORD};
pub use table::{row_of, StockRows};
