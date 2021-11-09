//! Transactional Undo/Redo command history, atomic project persistence, and WAL autosave recovery.

pub mod branching_history;
pub mod command;
pub mod diff;
pub mod persist;
pub mod stack;

pub use branching_history::{BranchingHistoryTree, HistoryNode};
pub use command::{EditAction, UndoEntry};
pub use diff::{diff_projects, ProjectDiff};
pub use persist::{load_project, save_project_atomic, AutosaveWal, WalRecoveryReport};
pub use stack::UndoStack;
