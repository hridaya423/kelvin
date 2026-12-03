use std::path::Path;

use super::list::{self, Order};
use super::load::Loaded;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    TopPaste,
    TopSilkscreen,
    TopMask,
    TopCopper,
    InnerCopper,
    BottomCopper,
    BottomMask,
    BottomSilkscreen,
    BottomPaste,
    Outline,
    Drill,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    All,
    Top,
    Bottom,
}

impl Side {
    pub const ALL: [Side; 3] = [Side::All, Side::Top, Side::Bottom];

    pub fn name(self) -> &'static str {
        match self {
            Side::All => "All",
            Side::Top => "Top",
            Side::Bottom => "Bottom",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Side::All => "Show every file",
            Side::Top => "Show the top side: silkscreen, solder mask and copper, with the outline and the drills",
            Side::Bottom => "Show the bottom side: copper, solder mask and silkscreen, with the outline and the drills",
        }
    }

    pub fn shows(self, place: Place) -> bool {
        match self {
            Side::All => true,
            Side::Top => matches!(place, Place::TopSilkscreen | Place::TopMask | Place::TopCopper | Place::Outline | Place::Drill),
            Side::Bottom => matches!(place, Place::BottomCopper | Place::BottomMask | Place::BottomSilkscreen | Place::Outline | Place::Drill),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Role {
    pub place: Place,
    pub layer: i32,
    pub name: String,
    pub extension: String,
}

fn base_name(name: &str) -> String {
    Path::new(name).file_name().map_or_else(|| name.to_owned(), |base| base.to_string_lossy().into_owned())
}

fn is_separator(c: char) -> bool {
    matches!(c, '-' | '_' | '.' | ' ')
}

fn shared_prefix(names: &[String]) -> usize {
    let [first, rest @ ..] = names else { return 0 };
    if rest.is_empty() {
        return 0;
    }
    let first: Vec<char> = first.chars().collect();
    let mut shared = first.len();
    for name in rest {
        shared = first.iter().zip(name.chars()).take(shared).take_while(|(a, b)| **a == *b).count();
    }
    let ends_a_word = names.iter().all(|name| name.chars().nth(shared).is_none_or(is_separator));
    if !ends_a_word {
        let within = &first[..shared];
        let cut = within.iter().rposition(|c| is_separator(*c) && *c != '_').or_else(|| within.iter().rposition(|c| *c == '_'));
        shared = cut.map_or(0, |at| at + 1);
    }
    shared
}

pub fn stems(names: &[String]) -> Vec<(String, String)> {
    let names: Vec<String> = names.iter().map(|name| base_name(name)).collect();
    let shared = shared_prefix(&names);
    names
        .iter()
        .map(|name| {
            let (whole, extension) = match name.rfind('.') {
                Some(dot) if dot > 0 => (&name[..dot], name[dot + 1..].to_owned()),
                _ => (name.as_str(), String::new()),
            };
            let stem: String = whole.chars().skip(shared).collect();
            let stem = stem.trim_start_matches(is_separator);
            (if stem.is_empty() { whole.to_owned() } else { stem.to_owned() }, extension)
        })
        .collect()
}

fn layer_number(id: &str) -> i32 {
    id.get(1..).and_then(|number| number.parse().ok()).unwrap_or(0)
}

fn side_name(bottom: bool, what: &str) -> String {
    format!("{} {what}", if bottom { "Bottom" } else { "Top" })
}

fn from_extension(name: &str) -> Place {
    let (order, extension) = list::layer_from_filename(name);
    match order {
        Order::BoardOutline if extension != ".GBR" && extension != ".FAB" => Place::Outline,
        Order::Drill => Place::Drill,
        Order::TopPaste => Place::TopPaste,
        Order::TopSilkScreen => Place::TopSilkscreen,
        Order::TopSolderMask => Place::TopMask,
        Order::TopCopper => Place::TopCopper,
        Order::Inner => Place::InnerCopper,
        Order::BottomCopper => Place::BottomCopper,
        Order::BottomSolderMask => Place::BottomMask,
        Order::BottomSilkScreen => Place::BottomSilkscreen,
        Order::BottomPaste => Place::BottomPaste,
        _ => Place::Other,
    }
}

fn place_name(place: Place) -> Option<&'static str> {
    Some(match place {
        Place::TopPaste => "Top paste",
        Place::TopSilkscreen => "Top silkscreen",
        Place::TopMask => "Top solder mask",
        Place::TopCopper => "Top copper",
        Place::InnerCopper => "Inner copper",
        Place::BottomCopper => "Bottom copper",
        Place::BottomMask => "Bottom solder mask",
        Place::BottomSilkscreen => "Bottom silkscreen",
        Place::BottomPaste => "Bottom paste",
        Place::Outline => "Board outline",
        Place::Drill => "Drill",
        Place::Other => return None,
    })
}

pub fn role(file: &Loaded, stem: &str, extension: &str) -> Role {
    let role = |place: Place, layer: i32, name: String| Role { place, layer, name, extension: extension.to_ascii_lowercase() };
    let Some(function) = file.image.file_function.as_ref() else {
        let place = if file.excellon { Place::Drill } else { from_extension(&file.name) };
        return role(place, 0, place_name(place).map_or_else(|| stem.replace('_', " "), str::to_owned));
    };
    let bottom = function.brd_layer_side().eq_ignore_ascii_case("Bot");
    let sided = |top: Place, bottom_place: Place| if bottom { bottom_place } else { top };
    match function.file_type().to_ascii_lowercase().as_str() {
        "copper" if function.brd_layer_side().eq_ignore_ascii_case("Inr") => role(Place::InnerCopper, layer_number(function.layer_id()), format!("Inner copper {}", function.layer_id())),
        "copper" => {
            let place = sided(Place::TopCopper, Place::BottomCopper);
            role(place, 0, place_name(place).unwrap_or_default().to_owned())
        }
        "soldermask" => role(sided(Place::TopMask, Place::BottomMask), 0, side_name(bottom, "solder mask")),
        "legend" => role(sided(Place::TopSilkscreen, Place::BottomSilkscreen), 0, side_name(bottom, "silkscreen")),
        "paste" => role(sided(Place::TopPaste, Place::BottomPaste), 0, side_name(bottom, "paste")),
        "profile" => role(Place::Outline, 0, "Board outline".to_owned()),
        "plated" | "nonplated" | "mixedplating" => {
            let name = match function.lp_type().to_ascii_lowercase().as_str() {
                "pth" => "Drill, plated",
                "npth" => "Drill, non-plated",
                "blind" => "Drill, blind",
                "buried" => "Drill, buried",
                _ if function.file_type().eq_ignore_ascii_case("nonplated") => "Drill, non-plated",
                _ => "Drill",
            };
            role(Place::Drill, 0, name.to_owned())
        }
        "glue" => role(Place::Other, 0, side_name(bottom, "adhesive")),
        "assemblydrawing" => role(Place::Other, 0, side_name(bottom, "assembly")),
        _ if file.excellon => role(Place::Drill, 0, "Drill".to_owned()),
        _ => role(Place::Other, 0, stem.replace('_', " ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn the_prefix_that_every_file_shares_leaves_the_name() {
        let stems = stems(&names(&["/out/pic_programmer-B_Courtyard.gbr", "/out/pic_programmer-top_layer.gtl", "/out/pic_programmer.drl"]));
        assert_eq!(stems, [("B_Courtyard".to_owned(), "gbr".to_owned()), ("top_layer".to_owned(), "gtl".to_owned()), ("pic_programmer".to_owned(), "drl".to_owned())]);
    }

    #[test]
    fn a_prefix_that_ends_inside_a_word_is_cut_back_to_the_word() {
        let stems = stems(&names(&["board-F_Cu.gbr", "board-F_Mask.gbr"]));
        assert_eq!(stems, [("F_Cu".to_owned(), "gbr".to_owned()), ("F_Mask".to_owned(), "gbr".to_owned())]);
    }

    #[test]
    fn an_underscore_ends_the_prefix_when_no_stronger_mark_does() {
        let stems = stems(&names(&["board_top.gbr", "board_bottom.gbr"]));
        assert_eq!(stems, [("top".to_owned(), "gbr".to_owned()), ("bottom".to_owned(), "gbr".to_owned())]);
    }

    #[test]
    fn one_file_keeps_its_whole_name() {
        assert_eq!(stems(&names(&["only.gtl"])), [("only".to_owned(), "gtl".to_owned())]);
    }

    #[test]
    fn each_side_shows_its_own_layers_with_the_outline_and_the_drills() {
        assert!(Side::Top.shows(Place::TopCopper) && Side::Top.shows(Place::Outline) && Side::Top.shows(Place::Drill));
        assert!(!Side::Top.shows(Place::BottomCopper) && !Side::Top.shows(Place::Other) && !Side::Top.shows(Place::TopPaste));
        assert!(Side::Bottom.shows(Place::BottomSilkscreen) && !Side::Bottom.shows(Place::TopMask));
        assert!(Side::All.shows(Place::Other));
    }
}
