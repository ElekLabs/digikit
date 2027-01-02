//! A module's records arrive (checked, then filled into the reserved rows) and leave (rows given back, the place of an absent module kept).
pub mod apply;
pub mod check;
mod machine_params;
pub mod parking;
pub mod record_rules;
pub mod records;
pub mod row_lowering;
pub mod unload;
