//! Core library for Tooktak: data model, file format, and task store.

pub mod attach;
pub mod conflicts;
pub mod dates;
pub mod error;
pub mod extract;
pub mod format;
pub mod model;
pub mod order;
pub mod query;
pub mod reconcile;
pub mod slug;
pub mod store;
pub mod syncplan;
pub mod trash;
pub mod uid;
pub mod validate;

pub use conflicts::Conflict;
pub use error::{Error, Problem, ProblemKind};
pub use model::{Due, Status, Task};
pub use query::{DueFilter, DueState, Filter};
pub use reconcile::Reconciled;
pub use store::{LoadReport, NewTask, Store, StoredTask, TaskEdit};

/// Timestamp type used across the crate.
pub type Timestamp = chrono::DateTime<chrono::FixedOffset>;
