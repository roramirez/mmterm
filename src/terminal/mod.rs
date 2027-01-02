pub mod grid;
pub mod image;
pub mod inline_image;
mod parser;
pub mod sixel;
pub use grid::{Color, Grid};
pub use parser::TerminalParser;
