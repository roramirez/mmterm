pub mod grid;
pub mod kitty_keyboard;
mod parser;
pub mod sixel;
pub use grid::{Color, Grid};
pub use parser::TerminalParser;
