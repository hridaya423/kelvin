// Port of KiCad 10.0.8 common/dialogs/eda_reorderable_list_dialog.cpp: the lists Available and Enabled of the dialog and the four buttons that move items between them.

pub struct Reorderable {
    pub available: Vec<String>,
    pub enabled: Vec<String>,
    pub selected_available: isize,
    pub selected_enabled: isize,
}

impl Reorderable {
    pub fn new(all_items: &[String], enabled_items: &[String]) -> Reorderable {
        let mut lists = Reorderable { available: all_items.to_vec(), enabled: enabled_items.to_vec(), selected_available: 0, selected_enabled: 0 };
        lists.update_items();
        lists
    }

    pub fn update_items(&mut self) {
        let enabled = &self.enabled;
        self.available.retain(|item| !enabled.contains(item));
    }

    pub fn can_add(&self) -> bool {
        !self.available.is_empty()
    }

    pub fn can_remove(&self) -> bool {
        !self.enabled.is_empty()
    }

    pub fn on_add_item(&mut self) -> bool {
        let Some(at) = index(self.selected_available, self.available.len()) else { return false };
        let item = self.available.remove(at);
        let pos = ((self.selected_enabled + 1).max(0) as usize).min(self.enabled.len());
        self.enabled.insert(pos, item);
        true
    }

    pub fn on_remove_item(&mut self) -> bool {
        let Some(at) = index(self.selected_enabled, self.enabled.len()).filter(|&at| at != 0) else { return false };
        let item = self.enabled.remove(at);
        self.selected_enabled = self.selected_enabled.min(self.enabled.len() as isize - 1);
        let pos = (self.selected_available.max(0) as usize).min(self.available.len());
        self.available.insert(pos, item);
        true
    }

    pub fn on_move_up(&mut self) -> bool {
        let Some(at) = index(self.selected_enabled, self.enabled.len()).filter(|&at| at != 0) else { return false };
        self.enabled.swap(at, at - 1);
        self.selected_enabled -= 1;
        self.update_items();
        true
    }

    pub fn on_move_down(&mut self) -> bool {
        let Some(at) = index(self.selected_enabled, self.enabled.len()).filter(|&at| at + 1 != self.enabled.len()) else { return false };
        self.enabled.swap(at, at + 1);
        self.selected_enabled += 1;
        self.update_items();
        true
    }
}

fn index(selected: isize, len: usize) -> Option<usize> {
    usize::try_from(selected).ok().filter(|&at| at < len)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

#[test]
    fn reorderable_lists() {
        let label = "the_available_list_leaves_out_the_enabled_items_and_keeps_the_order_of_the_rest";
        let lists = Reorderable::new(&items(&["Name", "Description", "Value", "Footprint"]), &items(&["Value", "Name"]));
        assert_eq!((lists.available, lists.enabled), (items(&["Description", "Footprint"]), items(&["Value", "Name"])), "{label}");
        let label = "add_puts_the_chosen_item_after_the_chosen_enabled_item_and_refuses_with_no_choice";
        let mut lists = Reorderable::new(&items(&["A", "B", "C", "D"]), &items(&["A"]));
        lists.selected_available = 1;
        assert!(lists.on_add_item(), "{label}");
        assert_eq!((lists.available.clone(), lists.enabled.clone()), (items(&["B", "D"]), items(&["A", "C"])), "{label}");
        lists.selected_available = -1;
        assert!(!lists.on_add_item(), "{label}: no chosen item rings the bell");
        let label = "remove_refuses_the_first_enabled_item_and_returns_the_others_to_the_available_list";
        let mut lists = Reorderable::new(&items(&["A", "B", "C", "D"]), &items(&["A", "B", "C"]));
        assert!(!lists.on_remove_item(), "{label}: the first item stays enabled");
        lists.selected_enabled = 2;
        assert!(lists.on_remove_item(), "{label}");
        assert_eq!((lists.available.clone(), lists.enabled.clone(), lists.selected_enabled), (items(&["C", "D"]), items(&["A", "B"]), 1), "{label}");
        let label = "up_and_down_swap_neighbours_and_move_the_choice_with_the_item";
        let mut lists = Reorderable::new(&items(&["A", "B", "C"]), &items(&["A", "B", "C"]));
        assert!(!lists.on_move_up(), "{label}: the first item cannot move up");
        lists.selected_enabled = 1;
        assert!(lists.on_move_up(), "{label}");
        assert_eq!((lists.enabled.clone(), lists.selected_enabled), (items(&["B", "A", "C"]), 0), "{label}");
        lists.selected_enabled = 2;
        assert!(!lists.on_move_down(), "{label}: the last item cannot move down");
        lists.selected_enabled = 0;
        assert!(lists.on_move_down(), "{label}");
        assert_eq!((lists.enabled.clone(), lists.selected_enabled), (items(&["A", "B", "C"]), 1), "{label}");
    }

}
