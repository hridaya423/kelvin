// Port of KiCad 10.0.8 common/advanced_config.cpp (ADVANCED_CFG::loadSettings: the entries of the file `kicad_advanced`, each with its default and range) and common/config_params.cpp (PARAM_CFG_BOOL, PARAM_CFG_INT and PARAM_CFG_DOUBLE ReadParam and SaveParam, wxConfigSaveSetups).

use std::path::Path;

use super::user_settings_dir;

pub const FILE_NAME: &str = "kicad_advanced";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Bool(bool),
    Int { default: i64, min: i64, max: i64 },
    Double { default: f64, min: f64, max: f64 },
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entry {
    pub key: &'static str,
    pub kind: Kind,
    pub group: Option<&'static str>,
}

pub static ENTRIES: [Entry; 89] = [
    Entry { key: "ExtraFillMargin", kind: Kind::Double { default: 0.0005, min: 0.0, max: 1.0 }, group: None },
    Entry { key: "EnableCreepageSlot", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "DRCEpsilon", kind: Kind::Double { default: 0.0005, min: 0.0, max: 1.0 }, group: None },
    Entry { key: "DRCSliverWidthTolerance", kind: Kind::Double { default: 0.08, min: 0.01, max: 0.25 }, group: None },
    Entry { key: "DRCSliverMinimumLength", kind: Kind::Double { default: 0.0008, min: 1e-09, max: 10.0 }, group: None },
    Entry { key: "DRCSliverAngleTolerance", kind: Kind::Double { default: 20.0, min: 1.0, max: 90.0 }, group: None },
    Entry { key: "HoleWallPlatingThickness", kind: Kind::Double { default: 0.02, min: 0.0, max: 1.0 }, group: None },
    Entry { key: "CoroutineStackSize", kind: Kind::Int { default: 1048576, min: 131072, max: 16777216 }, group: None },
    Entry { key: "UpdateUIEventInterval", kind: Kind::Int { default: 50, min: -1, max: 100000 }, group: None },
    Entry { key: "ShowRouterDebugGraphics", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "EnableRouterDump", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "HyperZoom", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "CompactSave", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "DrawArcAccuracy", kind: Kind::Double { default: 10.0, min: 0.0, max: 100000.0 }, group: None },
    Entry { key: "DrawArcCenterStartEndMaxAngle", kind: Kind::Double { default: 50.0, min: 0.0, max: 100000.0 }, group: None },
    Entry { key: "MaxTangentTrackAngleDeviation", kind: Kind::Double { default: 1.0, min: 0.0, max: 90.0 }, group: None },
    Entry { key: "MaxTrackLengthToKeep", kind: Kind::Double { default: 0.0005, min: 0.0, max: 1.0 }, group: None },
    Entry { key: "ExtraZoneDisplayModes", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "StrokeTriangulation", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "MinPlotPenWidth", kind: Kind::Double { default: 0.0212, min: 0.0, max: 1.0 }, group: None },
    Entry { key: "DebugZoneFiller", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "DebugPDFWriter", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "PDFStrokeFontWidthFactor", kind: Kind::Double { default: 0.12, min: 0.0, max: 10000.0 }, group: None },
    Entry { key: "PDFStrokeFontXOffset", kind: Kind::Double { default: 0.1, min: 0.0, max: 10000.0 }, group: None },
    Entry { key: "PDFStrokeFontYOffset", kind: Kind::Double { default: 0.35, min: 0.0, max: 10000.0 }, group: None },
    Entry { key: "PDFStrokeFontBoldMultiplier", kind: Kind::Double { default: 1.8, min: 0.0, max: 10000.0 }, group: None },
    Entry { key: "PDFStrokeFontKerningFactor", kind: Kind::Double { default: 1.0, min: 0.0, max: 10000.0 }, group: None },
    Entry { key: "UsePdfPrint", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "SmallDrillMarkSize", kind: Kind::Double { default: 0.35, min: 0.0, max: 3.0 }, group: None },
    Entry { key: "HotkeysDumper", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "DrawBoundingBoxes", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "GLSwapCopy", kind: Kind::Bool(1 != 0), group: None },
    Entry { key: "ShowPcbnewExportNetlist", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "Skip3DModelFileCache", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "Skip3DModelMemoryCache", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "HideVersionFromTitle", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "ShowEventCounters", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "AllowManualCanvasScale", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "V3DRT_BevelHeight_um", kind: Kind::Int { default: 30, min: 0, max: 2147483647 }, group: Some("G_3DV_RayTracing") },
    Entry { key: "V3DRT_BevelExtentFactor", kind: Kind::Double { default: 0.0625, min: 0.0, max: 100.0 }, group: Some("G_3DV_RayTracing") },
    Entry { key: "3DConnexionDriver", kind: Kind::Bool(1 != 0), group: None },
    Entry { key: "IncrementalConnectivity", kind: Kind::Bool(1 != 0), group: None },
    Entry { key: "DisambiguationTime", kind: Kind::Int { default: 500, min: 50, max: 10000 }, group: None },
    Entry { key: "EnablePcbDesignBlocks", kind: Kind::Bool(1 != 0), group: None },
    Entry { key: "EnableGenerators", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "EnableAPILogging", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "EnableLibWithText", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "EnableLibDir", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "PcbSelectionVisibilityRatio", kind: Kind::Double { default: 1.0, min: 0.0, max: 1.0 }, group: None },
    Entry { key: "FontErrorSize", kind: Kind::Double { default: 2.0, min: 0.01, max: 100.0 }, group: None },
    Entry { key: "OcePluginLinearDeflection", kind: Kind::Double { default: 0.14, min: 0.01, max: 1.0 }, group: None },
    Entry { key: "OcePluginAngularDeflection", kind: Kind::Double { default: 30.0, min: 0.01, max: 360.0 }, group: None },
    Entry { key: "TriangulateSimplificationLevel", kind: Kind::Int { default: 50, min: 5, max: 1000 }, group: None },
    Entry { key: "TriangulateMinimumArea", kind: Kind::Int { default: 1000, min: 25, max: 100000 }, group: None },
    Entry { key: "EnableCacheFriendlyFracture", kind: Kind::Bool(1 != 0), group: None },
    Entry { key: "MaxFileSystemWatchers", kind: Kind::Int { default: 16384, min: 0, max: 2147483647 }, group: None },
    Entry { key: "MinorSchematicGraphSize", kind: Kind::Int { default: 10000, min: 0, max: 2147483647 }, group: None },
    Entry { key: "ResolveTextRecursionDepth", kind: Kind::Int { default: 6, min: 0, max: 10 }, group: None },
    Entry { key: "EnableExtensionSnaps", kind: Kind::Bool(1 != 0), group: None },
    Entry { key: "ExtensionSnapTimeoutMs", kind: Kind::Int { default: 500, min: 0, max: 2147483647 }, group: None },
    Entry { key: "ExtensionSnapActivateOnHover", kind: Kind::Bool(1 != 0), group: None },
    Entry { key: "EnableSnapAnchorsDebug", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "SnapHysteresis", kind: Kind::Int { default: 5, min: 0, max: 100 }, group: None },
    Entry { key: "SnapToAnchorMargin", kind: Kind::Double { default: 1.1, min: 1.0, max: 2.0 }, group: None },
    Entry { key: "MinParallelAngle", kind: Kind::Double { default: 0.001, min: 0.0, max: 45.0 }, group: None },
    Entry { key: "HoleWallPaintingMultiplier", kind: Kind::Double { default: 1.5, min: 0.1, max: 100.0 }, group: None },
    Entry { key: "MsgPanelShowUuids", kind: Kind::Int { default: 0, min: -2147483648, max: 2147483647 }, group: None },
    Entry { key: "MaximumThreads", kind: Kind::Int { default: 0, min: 0, max: 500 }, group: None },
    Entry { key: "NetInspectorBulkUpdateOptimisationThreshold", kind: Kind::Int { default: 100, min: 0, max: 1000 }, group: None },
    Entry { key: "ExcludeFromSimulationLineWidth", kind: Kind::Int { default: 25, min: 1, max: 100 }, group: None },
    Entry { key: "SimulatorMultiRunCombinationLimit", kind: Kind::Int { default: 12, min: 1, max: 100 }, group: None },
    Entry { key: "GitIconRefreshInterval", kind: Kind::Int { default: 10000, min: 0, max: 100000 }, group: None },
    Entry { key: "MaxPastedTextLength", kind: Kind::Int { default: 100, min: 0, max: 100000 }, group: None },
    Entry { key: "PNSProcessClusterTimeout", kind: Kind::Int { default: 100, min: 10, max: 10000 }, group: None },
    Entry { key: "FollowBranchTimeoutMs", kind: Kind::Int { default: 500, min: 50, max: 5000 }, group: None },
    Entry { key: "ImportSkipComponentBodies", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "ImportSkipLayerMapping", kind: Kind::Bool(0 != 0), group: None },
    Entry { key: "ScreenDPI", kind: Kind::Int { default: 91, min: 50, max: 500 }, group: None },
    Entry { key: "EnableUseAuiPerspective", kind: Kind::Bool(1 != 0), group: None },
    Entry { key: "HistoryLockStaleTimeout", kind: Kind::Int { default: 300, min: 10, max: 86400 }, group: None },
    Entry { key: "ZoneFillIterativeRefill", kind: Kind::Bool(1 != 0), group: None },
    Entry { key: "PadsPcbTextHeightScale", kind: Kind::Double { default: 0.69, min: 0.1, max: 1.0 }, group: None },
    Entry { key: "PadsPcbTextWidthScale", kind: Kind::Double { default: 0.64, min: 0.1, max: 1.0 }, group: None },
    Entry { key: "PadsSchTextHeightScale", kind: Kind::Double { default: 0.5, min: 0.1, max: 1.0 }, group: None },
    Entry { key: "PadsSchTextWidthScale", kind: Kind::Double { default: 0.46, min: 0.1, max: 1.0 }, group: None },
    Entry { key: "PadsTextAnchorOffsetNm", kind: Kind::Int { default: 350000, min: 0, max: 1000000 }, group: None },
    Entry { key: "PcbImportMinObjectSizeNm", kind: Kind::Int { default: 1000, min: 100, max: 1000000 }, group: None },
    Entry { key: "EagleImportFieldsCanAutoplace", kind: Kind::Bool(1 != 0), group: None },
    Entry { key: "TraceMasks", kind: Kind::Text, group: None },
];

fn double_text(value: f64) -> String {
    format!("{value}")
}

fn bool_text(on: bool) -> String {
    if on { "true" } else { "false" }.to_owned()
}

impl Entry {
    pub fn default_text(&self) -> String {
        match self.kind {
            Kind::Bool(default) => bool_text(default),
            Kind::Int { default, .. } => default.to_string(),
            Kind::Double { default, .. } => double_text(default),
            Kind::Text => String::new(),
        }
    }

    pub fn value_in(&self, text: &str) -> String {
        let read = file_value(text, self.key);
        match self.kind {
            Kind::Bool(default) => bool_text(read.and_then(|value| value.parse::<i64>().ok()).map_or(default, |value| value != 0)),
            Kind::Int { default, min, max } => {
                let value = read.and_then(|value| value.parse::<i64>().ok()).map_or(default, |value| i64::from(value as i32));
                if value < min || value > max { default } else { value }.to_string()
            }
            Kind::Double { default, min, max } => {
                let value = read.and_then(|value| value.parse::<f64>().ok()).unwrap_or(default);
                double_text(if value < min || value > max { default } else { value })
            }
            Kind::Text => read.unwrap_or_default().to_owned(),
        }
    }

    pub fn written(&self, value: &str) -> String {
        match self.kind {
            Kind::Bool(_) => {
                let lower = value.to_lowercase();
                if matches!(lower.as_str(), "true" | "yes" | "1") { "1" } else { "0" }.to_owned()
            }
            Kind::Int { .. } => atoi(value).to_string(),
            Kind::Double { .. } => format_g16(value.trim().parse::<f64>().unwrap_or(0.0)),
            Kind::Text => value.to_owned(),
        }
    }
}

fn atoi(value: &str) -> i32 {
    let trimmed = value.trim_start();
    let end = trimmed.char_indices().take_while(|(at, c)| c.is_ascii_digit() || (*at == 0 && matches!(c, '-' | '+'))).last().map_or(0, |(at, c)| at + c.len_utf8());
    trimmed[..end].parse::<i64>().unwrap_or(0).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

fn format_g16(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    let exponent = value.abs().log10().floor() as i32;
    if !(-5..16).contains(&exponent) {
        let text = format!("{value:.15e}");
        let (mantissa, power) = text.split_once('e').unwrap_or((&text, "0"));
        let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
        let power: i32 = power.parse().unwrap_or(0);
        return format!("{mantissa}e{}{:02}", if power < 0 { '-' } else { '+' }, power.abs());
    }
    let decimals = (15 - exponent).max(0) as usize;
    let text = format!("{value:.decimals$}");
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_owned() } else { text }
}

fn is_entry_line(line: &str) -> bool {
    let line = line.trim();
    !line.is_empty() && !line.starts_with('#') && !line.starts_with(';') && line.contains('=')
}

fn file_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .map(str::trim)
        .take_while(|line| !line.starts_with('['))
        .filter(|line| is_entry_line(line))
        .filter_map(|line| line.split_once('='))
        .filter(|(name, _)| name.trim() == key)
        .map(|(_, value)| value.trim().trim_matches('"'))
        .last()
}

pub fn value_texts(file: &str) -> Vec<String> {
    ENTRIES.iter().map(|entry| entry.value_in(file)).collect()
}

pub fn saved_text(file: &str, values: &[String]) -> String {
    let mut lines: Vec<String> = file.lines().map(str::to_owned).collect();
    for (entry, value) in ENTRIES.iter().zip(values) {
        let line = format!("{}={}", entry.key, entry.written(value));
        let root_end = lines.iter().position(|line| line.trim().starts_with('[')).unwrap_or(lines.len());
        let found = lines[..root_end].iter().rposition(|existing| is_entry_line(existing) && existing.split_once('=').is_some_and(|(name, _)| name.trim() == entry.key));
        match found {
            Some(at) => lines[at] = line,
            None => {
                let last_entry = lines[..root_end].iter().rposition(|existing| is_entry_line(existing));
                lines.insert(last_entry.map_or(0, |at| at + 1), line);
            }
        }
    }
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

pub fn read_file(dir: Option<&Path>) -> String {
    dir.and_then(|dir| std::fs::read_to_string(dir.join(FILE_NAME)).ok()).unwrap_or_default()
}

pub fn user_file() -> String {
    read_file(user_settings_dir().as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(key: &str) -> usize {
        ENTRIES.iter().position(|entry| entry.key == key).unwrap()
    }

    #[test]
    fn the_table_has_the_89_entries_of_kicad_and_every_key_once() {
        let mut keys: Vec<&str> = ENTRIES.iter().map(|entry| entry.key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), 89);
    }

    #[test]
    fn the_values_of_a_missing_file_are_the_defaults_and_a_value_out_of_range_gives_the_default() {
        let defaults: Vec<String> = ENTRIES.iter().map(Entry::default_text).collect();
        assert_eq!(value_texts(""), defaults);
        let values = value_texts("DRCEpsilon=2\nHyperZoom=1\nScreenDPI=120\nExtraFillMargin=0.001\n");
        assert_eq!(values[at("DRCEpsilon")], "0.0005");
        assert_eq!(values[at("HyperZoom")], "true");
        assert_eq!(values[at("ScreenDPI")], "120");
        assert_eq!(values[at("ExtraFillMargin")], "0.001");
    }

    #[test]
    fn a_double_is_written_with_sixteen_digits_like_kicad() {
        assert_eq!(format_g16(0.0005), "0.0005");
        assert_eq!(format_g16(1.0), "1");
        assert_eq!(format_g16(0.0625), "0.0625");
        assert_eq!(format_g16(91.5), "91.5");
        assert_eq!(format_g16(0.1), "0.1");
        assert_eq!(format_g16(1e-9), "1e-09");
        assert_eq!(atoi("12abc"), 12);
        assert_eq!(atoi("x"), 0);
        assert_eq!(atoi("-7"), -7);
    }

    #[test]
    fn saving_updates_a_key_in_place_keeps_other_lines_and_adds_the_rest_at_the_end_of_the_root() {
        let values: Vec<String> = ENTRIES.iter().map(|entry| if entry.key == "HyperZoom" { "true".to_owned() } else { entry.default_text() }).collect();
        let file = "# my notes\nHyperZoom = 0\nUnknownKey=5\n[Other]\nHyperZoom=0\n";
        let text = saved_text(file, &values);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "# my notes");
        assert_eq!(lines[1], "HyperZoom=1");
        assert_eq!(lines[2], "UnknownKey=5");
        assert!(lines.contains(&"DRCEpsilon=0.0005"));
        assert!(lines.contains(&"[Other]"));
        assert_eq!(lines.last(), Some(&"HyperZoom=0"), "a key inside a group is not a key of the root");
        assert_eq!(value_texts(&text), values);
    }
}
