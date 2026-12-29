//! Transactional Undo/Redo command history, atomic project persistence, and WAL autosave recovery.

pub mod command;
pub mod persist;
pub mod stack;

pub use command::{EditAction, UndoEntry};
pub use persist::{load_project, save_project_atomic, AutosaveWal, WalRecoveryReport};
pub use stack::UndoStack;
