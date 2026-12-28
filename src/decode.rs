//! Reads messages and the data in them, with the layouts of their definitions.

mod formats;
mod message;
mod numbers;
mod property_list;
mod vectors;

pub use formats::{FormatPiece, examples, read_format};
pub use message::{Piece, decode};
pub use vectors::{Call, ReadMessage, read_vector};

pub(crate) use formats::first_layout;
pub(crate) use numbers::{read_numbers, read_u32};
