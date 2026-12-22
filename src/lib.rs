//! miyar - an open AMD control panel for Linux and Windows.
//!
//! Three things, no GUI, no driver, no telemetry:
//!   compat  - is this Radeon card / Ryzen part supported, and by what
//!   sensors - live clocks, temperatures, power and fan from sysfs/hwmon
//!   report  - machine state and what is holding it back
//!
//! See README.md for what is verified and what is not.

pub mod cli;
pub mod compat;
pub mod fixtures;
pub mod json;
pub mod linux_sysfs;
pub mod model;
pub mod report;
pub mod style;
pub mod win_cim;
