//! A module's records arrive (checked, then filled into the reserved rows) and leave (rows given back, the place of an absent module kept).
pub mod apply;
pub mod check;
pub mod parking;
pub mod records;
pub mod unload;
pub mod validate;
