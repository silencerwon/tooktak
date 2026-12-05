//! Core library for Tooktak: data model, file format, and task store.

pub mod error;
pub mod format;
pub mod model;
pub mod order;
pub mod query;
pub mod slug;
pub mod store;
pub mod validate;

pub use error::{Error, Problem, ProblemKind};
pub use model::{Due, Status, Task};
pub use query::{DueFilter, Filter};
pub use store::{LoadReport, NewTask, Store, StoredTask};

/// Timestamp type used across the crate.
pub type Timestamp = chrono::DateTime<chrono::FixedOffset>;
