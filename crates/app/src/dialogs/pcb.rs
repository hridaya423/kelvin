mod create_array;
mod footprint_properties;
mod move_exact;
mod outset;
mod push_pad;
mod update_pcb;

use super::Dialog;

pub use create_array::CREATE_ARRAY;
pub use footprint_properties::FOOTPRINT_PROPERTIES;
pub use move_exact::MOVE_EXACT;
pub use outset::OUTSET;
pub use push_pad::PUSH_PAD;
pub use update_pcb::UPDATE_PCB;

pub static DIALOGS: [&Dialog; 6] = [&MOVE_EXACT, &CREATE_ARRAY, &OUTSET, &PUSH_PAD, &UPDATE_PCB, &FOOTPRINT_PROPERTIES];

const LENGTH: &str = "A length in nanometres.";
const ANGLE: &str = "An angle in degrees.";
