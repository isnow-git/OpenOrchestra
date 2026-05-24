//! # openorchestra-executor
//!
//! DAG executor with parallelism, retries, and budget enforcement for OpenOrchestra.
//!
//! Implementation lands progressively across the project phases.

#![warn(missing_docs)]
#![warn(clippy::all)]
#![warn(clippy::pedantic)]
#![warn(clippy::nursery)]
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::missing_errors_doc)]
#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![cfg_attr(not(test), warn(clippy::expect_used))]

// Public modules will be added as implementation lands.
