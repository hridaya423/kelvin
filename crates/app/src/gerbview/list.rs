// Port of KiCad 10.0.8 gerbview/gerber_file_image_list.cpp (GetDisplayName, GetGerberLayerFromFilename, the two layer sorts).

use kelvin_engine::geom::stl_sort;
use kelvin_engine::gerber::FileFunction;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Order {
    BoardOutline,
    KeepOut,
    Mechanical,
    Drill,
    TopPaste,
    TopSilkScreen,
    TopSolderMask,
    TopCopper,
    Inner,
    BottomCopper,
    BottomSolderMask,
    BottomSilkScreen,
    BottomPaste,
    Unknown,
}

const EXTENSION_ORDER: &[(&str, Order)] = &[
    (".GM1", Order::BoardOutline),
    (".GM3", Order::BoardOutline),
    (".GBR", Order::BoardOutline),
    (".DIM", Order::BoardOutline),
    (".MIL", Order::BoardOutline),
    (".GML", Order::BoardOutline),
    ("EDGE.CUTS", Order::BoardOutline),
    (".FAB", Order::BoardOutline),
    (".GKO", Order::KeepOut),
    (".GM?", Order::Mechanical),
    (".GM??", Order::Mechanical),
    (".TXT", Order::Drill),
    (".XLN", Order::Drill),
    (".TAP", Order::Drill),
    (".DRD", Order::Drill),
    (".DRL", Order::Drill),
    (".NC", Order::Drill),
    (".XNC", Order::Drill),
    (".GTP", Order::TopPaste),
    (".CRC", Order::TopPaste),
    (".TSP", Order::TopPaste),
    ("F.PASTE", Order::TopPaste),
    (".SPT", Order::TopPaste),
    ("PT.PHO", Order::TopPaste),
    (".GTO", Order::TopSilkScreen),
    (".PLC", Order::TopSilkScreen),
    (".TSK", Order::TopSilkScreen),
    ("F.SILKS", Order::TopSilkScreen),
    (".SST", Order::TopSilkScreen),
    ("ST.PHO", Order::TopSilkScreen),
    (".GTS", Order::TopSolderMask),
    (".STC", Order::TopSolderMask),
    (".TSM", Order::TopSolderMask),
    ("F.MASK", Order::TopSolderMask),
    (".SMT", Order::TopSolderMask),
    ("MT.PHO", Order::TopSolderMask),
    (".GTL", Order::TopCopper),
    (".CMP", Order::TopCopper),
    (".TOP", Order::TopCopper),
    ("F.CU", Order::TopCopper),
    ("L1.PHO", Order::TopCopper),
    (".PHD", Order::TopCopper),
    (".ART", Order::TopCopper),
    (".GBL", Order::BottomCopper),
    (".SOL", Order::BottomCopper),
    (".BOT", Order::BottomCopper),
    ("B.CU", Order::BottomCopper),
    (".BOT", Order::BottomCopper),
    (".GBS", Order::BottomSolderMask),
    (".STS", Order::BottomSolderMask),
    (".BSM", Order::BottomSolderMask),
    ("B.MASK", Order::BottomSolderMask),
    (".SMB", Order::BottomSolderMask),
    ("MB.PHO", Order::BottomSolderMask),
    (".GBO", Order::BottomSilkScreen),
    (".PLS", Order::BottomSilkScreen),
    (".BSK", Order::BottomSilkScreen),
    ("B.SILK", Order::BottomSilkScreen),
    (".SSB", Order::BottomSilkScreen),
    ("SB.PHO", Order::BottomSilkScreen),
    (".GBP", Order::BottomPaste),
    (".CRS", Order::BottomPaste),
    (".BSP", Order::BottomPaste),
    ("B.PASTE", Order::BottomPaste),
    (".SMB", Order::BottomPaste),
    ("MB.PHO", Order::BottomPaste),
    (".GPI", Order::Unknown),
    (".GI?", Order::Inner),
    (".GI??", Order::Inner),
    (".G?", Order::Inner),
    (".G??", Order::Inner),
    (".G?L", Order::Inner),
    (".G??L", Order::Inner),
];

fn matches(text: &[char], mask: &[char]) -> bool {
    text.len() == mask.len() && text.iter().zip(mask).all(|(t, m)| *m == '?' || t == m)
}

/// `GetGerberLayerFromFilename`: the order class of a file name and the extension that matched it.
pub fn layer_from_filename(filename: &str) -> (Order, String) {
    let chars: Vec<char> = filename.chars().collect();
    for &(mask, order) in EXTENSION_ORDER {
        let mask: Vec<char> = mask.chars().collect();
        let start = chars.len().saturating_sub(mask.len());
        let tail: Vec<char> = chars[start..].iter().flat_map(|c| c.to_uppercase()).collect();
        if matches(&tail, &mask) {
            return (order, tail.into_iter().collect());
        }
    }
    (Order::Unknown, String::new())
}

fn layer_number(extension: &str) -> u64 {
    let digits: String = extension.chars().map(|c| if c.is_ascii_digit() { c } else { ' ' }).collect();
    digits.trim_start().chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)
}

/// `sortFileExtension`, a strict weak order: whether `a` sorts before `b`.
pub fn before_by_extension(a: &str, b: &str) -> bool {
    let ((a_layer, a_extension), (b_layer, b_extension)) = (layer_from_filename(a), layer_from_filename(b));
    if a_layer == Order::Inner && b_layer == Order::Inner {
        return layer_number(&a_extension) < layer_number(&b_extension);
    }
    a_layer < b_layer
}

/// `sortZorder`: whether `a` sorts before `b`.
pub fn before_by_z_order(a: Option<&FileFunction>, b: Option<&FileFunction>) -> bool {
    match (a, b) {
        (None, _) => false,
        (Some(_), None) => true,
        (Some(a), Some(b)) => {
            let (a, b) = (a.z_order(), b.z_order());
            if a.0 != b.0 { a.0 > b.0 } else { a.1 > b.1 }
        }
    }
}

/// `GetDisplayName( aIdx, false, true )`: the layer number and the file name with its X2 function.
pub fn display_name(slot: usize, file_name: &str, function: Option<&FileFunction>, name_only: bool) -> String {
    const MAX_LEN: usize = 30;
    let chars: Vec<char> = file_name.chars().collect();
    let file_name = if chars.len() > MAX_LEN {
        format!("{}...{}", chars[..2].iter().collect::<String>(), chars[chars.len() - (MAX_LEN - 5)..].iter().collect::<String>())
    } else {
        file_name.to_owned()
    };
    let name = match function {
        Some(f) if f.is_drill_file() => format!("{file_name} ({},{},{},{})", f.file_type(), f.drill_layer_pair(), f.lp_type(), f.route_type()),
        Some(f) => format!("{file_name} ({}, {})", f.file_type(), f.layer_id()),
        None => file_name,
    };
    if name_only { name } else { format!("{} {name}", slot + 1) }
}

/// `SortImagesByFunction`: MSVC's `std::sort` over every slot, with the empty slots after the images.
pub fn sort_slots<T: Clone>(slots: &mut [Option<T>], before: impl Fn(&T, &T) -> bool) {
    stl_sort::sort_by(slots, |a, b| match (a, b) {
        (Some(a), Some(b)) => before(a, b),
        (Some(_), None) => true,
        _ => false,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use kelvin_engine::gerber::Attribute;

    fn function(params: &[&str]) -> FileFunction {
        FileFunction::new(&Attribute { params: std::iter::once(".FileFunction").chain(params.iter().copied()).map(str::to_owned).collect() })
    }

    #[test]
    fn file_names_find_their_order_class() {
        assert_eq!(layer_from_filename("board-F_Cu.gbr").0, Order::BoardOutline);
        assert_eq!(layer_from_filename("board.GTL").0, Order::TopCopper);
        assert_eq!(layer_from_filename("board.g2"), (Order::Inner, ".G2".to_owned()));
        assert_eq!(layer_from_filename("board-PTH.drl").0, Order::Drill);
        assert_eq!(layer_from_filename("board.gbrjob").0, Order::Unknown);
    }

    #[test]
    fn extension_sort_puts_inner_layers_by_number() {
        let mut slots = vec![Some("a.g3"), None, Some("a.gbl"), Some("a.g1"), Some("a.gtl"), Some("a.drl")];
        sort_slots(&mut slots, |a, b| before_by_extension(a, b));
        assert_eq!(slots, vec![Some("a.drl"), Some("a.gtl"), Some("a.g1"), Some("a.g3"), Some("a.gbl"), None]);
    }

    #[test]
    fn z_order_sort_puts_top_layers_first() {
        let top = function(&["Copper", "L1", "Top"]);
        let inner = function(&["Copper", "L2", "Inr"]);
        let bottom = function(&["Copper", "L4", "Bot"]);
        let mask = function(&["Soldermask", "Top"]);
        let silk = function(&["Legend", "Bot"]);
        let mut slots = vec![Some(Some(&bottom)), Some(Some(&silk)), Some(None), Some(Some(&top)), Some(Some(&mask)), Some(Some(&inner))];
        sort_slots(&mut slots, |a, b| before_by_z_order(*a, *b));
        let names: Vec<String> = slots.iter().map(|s| s.unwrap().map_or("none".to_owned(), |f| f.identity())).collect();
        assert_eq!(names, ["Soldermask,Top", "Copper,L1,Top", "Copper,L2,Inr", "Copper,L4,Bot", "Legend,Bot", "none"]);
    }

    #[test]
    fn display_names_follow_getdisplayname() {
        let copper = function(&["Copper", "L1", "Top"]);
        assert_eq!(display_name(0, "b-F_Cu.gbr", Some(&copper), false), "1 b-F_Cu.gbr (Copper, L1)");
        let drill = function(&["Plated", "1", "2", "PTH", "Drill"]);
        assert_eq!(display_name(2, "b-PTH.gbr", Some(&drill), false), "3 b-PTH.gbr (Plated,1,2,PTH,Drill)");
        assert_eq!(display_name(4, "b.drl", None, false), "5 b.drl");
        assert_eq!(display_name(4, "pic_programmer-User_Comments.gbr", None, true), "pi...grammer-User_Comments.gbr");
    }
}
