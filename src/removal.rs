use crate::Worktree;

/// The result of a removal operation or the dirty worktrees requiring approval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemovalOutcome<T> {
    Completed(T),
    NeedsConfirmation(Vec<Worktree>),
}
