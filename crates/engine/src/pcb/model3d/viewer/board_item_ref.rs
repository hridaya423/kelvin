// Port of KiCad 10.0.8 3d-viewer/3d_rendering/raytracing/shapes2D/object_2d.cpp (OBJECT_2D::GetBoardItem): the board
// item that a 2D layer object belongs to.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardItemRef {
    Footprint(u32),
    Pad { footprint: u32, pad: u32 },
    Field(u32),
    Track(u32),
    Zone(u32),
    Other,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemRuns {
    starts: Vec<(usize, BoardItemRef)>,
}

impl ItemRuns {
    pub fn mark(&mut self, first_object: usize, item: BoardItemRef) {
        self.starts.push((first_object, item));
    }

    pub fn item_at(&self, object: usize) -> Option<BoardItemRef> {
        let after = self.starts.partition_point(|(first, _)| *first <= object);
        after.checked_sub(1).map(|index| self.starts[index].1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_object_belongs_to_the_last_item_marked_at_or_before_it() {
        let mut runs = ItemRuns::default();
        runs.mark(0, BoardItemRef::Track(4));
        runs.mark(3, BoardItemRef::Zone(1));
        runs.mark(3, BoardItemRef::Other);
        runs.mark(5, BoardItemRef::Pad { footprint: 2, pad: 7 });
        assert_eq!(runs.item_at(2), Some(BoardItemRef::Track(4)));
        assert_eq!(runs.item_at(3), Some(BoardItemRef::Other));
        assert_eq!(runs.item_at(9), Some(BoardItemRef::Pad { footprint: 2, pad: 7 }));
        assert_eq!(ItemRuns::default().item_at(0), None);
    }
}
