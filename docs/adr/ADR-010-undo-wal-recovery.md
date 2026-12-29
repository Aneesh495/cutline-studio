# ADR-010: Transactional Undo Stack and WAL Autosave Crash Recovery

## Status
Accepted

## Context
Timeline ripple trims, J/L cuts, and nested sequence edits mutate multiple clips across tracks. Partial failure or power loss mid-save must never corrupt project documents.

## Decision
Execute all edits through `UndoStack::apply`, which validates candidate mutations before swapping project state, supports compound undo groups, writes incremental records to `project.wal.jsonl`, and commits full saves atomically via temp-file + `sync_all` + rename. On restart, `AutosaveWal::recover` replays valid WAL entries and safely discards incomplete trailing writes.

## Consequences
- Negative trims or nested sequence cycles fail atomically with zero partial state mutation.
- Interrupted sessions recover exact project state verified by SHA-256 checkpoints.
