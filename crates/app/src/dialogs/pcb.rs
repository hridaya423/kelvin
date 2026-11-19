mod create_array;
mod move_exact;
mod outset;

use super::Dialog;

pub use create_array::CREATE_ARRAY;
pub use move_exact::MOVE_EXACT;
pub use outset::OUTSET;

pub static DIALOGS: [&Dialog; 3] = [&MOVE_EXACT, &CREATE_ARRAY, &OUTSET];

const LENGTH: &str = "A length in nanometres.";
const ANGLE: &str = "An angle in degrees.";
