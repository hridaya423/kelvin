mod board_footprint_properties;
mod cleanup_graphics;
mod cleanup_tracks;
mod create_array;
mod delete_items;
mod edit_text_and_graphics;
mod exchange_footprints;
mod edit_tracks_and_vias;
mod footprint_properties;
mod move_exact;
mod outset;
mod pad_properties;
mod push_pad;
mod rule_area_properties;
mod swap_layers;
mod teardrops;
mod unused_pads;
mod update_pcb;
pub mod zone_manager;
mod zone_properties;

use super::Dialog;

pub use board_footprint_properties::BOARD_FOOTPRINT_PROPERTIES;
pub use cleanup_graphics::CLEANUP_GRAPHICS;
pub use cleanup_tracks::CLEANUP_TRACKS_AND_VIAS;
pub use create_array::CREATE_ARRAY;
pub use delete_items::DELETE_ITEMS;
pub use edit_text_and_graphics::EDIT_TEXT_AND_GRAPHICS;
pub use exchange_footprints::{CHANGE_FOOTPRINTS, UPDATE_FOOTPRINTS};
pub use edit_tracks_and_vias::EDIT_TRACKS_AND_VIAS;
pub use footprint_properties::FOOTPRINT_PROPERTIES;
pub use move_exact::MOVE_EXACT;
pub use outset::OUTSET;
pub use pad_properties::{BOARD_PAD_PROPERTIES, FOOTPRINT_PAD_PROPERTIES};
pub use push_pad::PUSH_PAD;
pub use rule_area_properties::RULE_AREA_PROPERTIES;
pub use swap_layers::SWAP_LAYERS;
pub use teardrops::TEARDROPS;
pub use unused_pads::UNUSED_PADS;
pub use update_pcb::UPDATE_PCB;
pub use zone_manager::{ZONE_MANAGER, pick as zone_manager_pick};
pub use zone_properties::{COPPER_ZONE_PROPERTIES, NON_COPPER_ZONE_PROPERTIES, open_zone_properties};

pub static DIALOGS: [&Dialog; 23] = [&MOVE_EXACT, &CREATE_ARRAY, &OUTSET, &PUSH_PAD, &UPDATE_PCB, &FOOTPRINT_PROPERTIES, &EDIT_TEXT_AND_GRAPHICS, &DELETE_ITEMS, &SWAP_LAYERS, &EDIT_TRACKS_AND_VIAS, &UNUSED_PADS, &COPPER_ZONE_PROPERTIES, &NON_COPPER_ZONE_PROPERTIES, &BOARD_FOOTPRINT_PROPERTIES, &TEARDROPS, &BOARD_PAD_PROPERTIES, &FOOTPRINT_PAD_PROPERTIES, &RULE_AREA_PROPERTIES, &UPDATE_FOOTPRINTS, &CHANGE_FOOTPRINTS, &ZONE_MANAGER, &CLEANUP_GRAPHICS, &CLEANUP_TRACKS_AND_VIAS];

const LENGTH: &str = "A length in nanometres.";
const ANGLE: &str = "An angle in degrees.";
