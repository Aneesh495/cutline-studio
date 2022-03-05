//! Transactional Undo/Redo command history, atomic project persistence, and WAL autosave recovery.

pub mod autosave_index;
pub mod branching_history;
pub mod command;
pub mod diff;
pub mod persist;
pub mod snapshot_diff_report;
pub mod stack;

pub use autosave_index::{AutosaveIndex, AutosaveSlotRecord};
pub use branching_history::{BranchingHistoryTree, HistoryNode};
pub use command::{EditAction, UndoEntry};
pub use diff::{diff_projects, ProjectDiff};
pub use persist::{load_project, save_project_atomic, AutosaveWal, WalRecoveryReport};
pub use snapshot_diff_report::{format_project_diff_markdown, SnapshotChangeSummary};
pub use stack::UndoStack;
