use std::path::PathBuf;
use std::sync::Arc;

use super::{CommandError, Engine};
use crate::pcb::board::Board;
use crate::pcb::zone_fill::{fill_board_zones_with_progress, fill_board_zones_without_teardrops_with_progress};
use crate::progress_reporter::ProgressReporter;

pub struct ZoneFillInput {
    path: PathBuf,
    board: Arc<Board>,
    keep_nets: bool,
    revision: u64,
}

impl Engine {
    pub fn zone_fill_input(&self) -> Result<ZoneFillInput, CommandError> {
        let Some((path, board)) = &self.design().board else {
            return Err(CommandError::Refused("the project has no board".to_string()));
        };
        Ok(ZoneFillInput { path: path.clone(), board: board.clone(), keep_nets: self.design().keep_nets_on_commit, revision: self.revision() })
    }
}

impl ZoneFillInput {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn run(self, progress: &ProgressReporter) -> Option<Board> {
        let mut filled = (*self.board).clone();
        if self.keep_nets {
            fill_board_zones_without_teardrops_with_progress(&mut filled, &self.path, progress);
        } else {
            fill_board_zones_with_progress(&mut filled, &self.path, progress);
        }
        (!progress.is_cancelled()).then_some(filled)
    }
}
