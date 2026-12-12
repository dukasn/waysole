mod color;
mod edit;
mod grid;
mod parser;
mod pty;
mod snapshot;
mod view;
mod width;

pub use color::resolve_indexed_color;
#[cfg(test)]
pub use grid::CellKind;
pub use grid::TerminalEvent;
pub use grid::{Cell, TermColor, TerminalGrid};
#[cfg(test)]
pub use parser::VtParser;
pub use pty::PtyHandle;

#[cfg(test)]
#[path = "tests/invariants.rs"]
mod invariant_tests;
