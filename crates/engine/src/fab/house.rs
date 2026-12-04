use std::path::Path;

use crate::jobs::{DrillFormat, DrillOrigin, DrillUnits, ExportPcbDrill, ExportPcbGerbers, ZerosFormat};
use crate::pcb::layer::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum House {
    Jlcpcb,
    Pcbway,
    Oshpark,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ring {
    pub least: i32,
    pub advised: i32,
}

const fn ring(least: i32, advised: i32) -> Ring {
    Ring { least, advised }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    pub track: i32,
    pub space: i32,
    pub drill: i32,
    pub via_diameter: Option<i32>,
    pub via_ring: Ring,
    pub pad_ring: Ring,
    pub npth: i32,
    pub min_board: (i32, i32),
    pub max_board: (i32, i32),
}

const fn um(value: i32) -> i32 {
    value * 1000
}

impl House {
    pub const ALL: [House; 3] = [House::Jlcpcb, House::Pcbway, House::Oshpark];

    pub fn from_id(id: &str) -> Option<House> {
        House::ALL.into_iter().find(|house| house.id() == id)
    }

    pub fn id(self) -> &'static str {
        match self {
            House::Jlcpcb => "jlcpcb",
            House::Pcbway => "pcbway",
            House::Oshpark => "oshpark",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            House::Jlcpcb => "JLCPCB",
            House::Pcbway => "PCBWay",
            House::Oshpark => "OSH Park",
        }
    }

    pub fn sources(self) -> &'static [&'static str] {
        match self {
            House::Jlcpcb => &[
                "https://jlcpcb.com/help/article/how-to-generate-gerber-and-drill-files-in-kicad-9",
                "https://jlcpcb.com/help/article/bill-of-materials-for-pcb-assembly",
                "https://jlcpcb.com/help/article/pick-place-file-for-pcb-assembly",
                "https://jlcpcb.com/capabilities/pcb-capabilities",
                "https://github.com/bennymeg/Fabrication-Toolkit/blob/master/plugins/transformations.csv",
            ],
            House::Pcbway => &[
                "https://www.pcbway.com/helpcenter/generate_gerber/How_to_Export_Gerber__BOM__and_Pick_and_Place_Files_in_KiCad_9_0.html",
                "https://www.pcbway.com/assembly-file-requirements.html",
                "https://www.pcbway.com/capabilities.html",
            ],
            House::Oshpark => &[
                "https://docs.oshpark.com/design-tools/kicad/generating-kicad-gerbers/",
                "http://docs.oshpark.com/troubleshooting/naming-pattern/",
                "https://docs.oshpark.com/services/two-layer/",
                "https://docs.oshpark.com/services/four-layer/",
            ],
        }
    }

    pub fn assembles(self) -> bool {
        self != House::Oshpark
    }

    pub fn layer_counts(self) -> &'static [i32] {
        match self {
            House::Jlcpcb => &[1, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32],
            House::Pcbway => &[1, 2, 4, 6, 8, 10, 12, 14],
            House::Oshpark => &[2, 4, 6],
        }
    }

    pub fn thicknesses_mm(self) -> &'static [f64] {
        match self {
            House::Jlcpcb => &[0.4, 0.6, 0.8, 1.0, 1.2, 1.6, 2.0],
            House::Pcbway => &[0.2, 0.4, 0.6, 0.8, 1.0, 1.2, 1.6, 2.0, 2.4, 2.6, 2.8, 3.0, 3.2],
            House::Oshpark => &[1.6],
        }
    }

    pub fn limits(self, copper_layers: i32) -> Limits {
        let multi = copper_layers > 2;
        let mm = |w: i32, h: i32| (um(w), um(h));
        match self {
            House::Jlcpcb => Limits {
                track: if multi { um(90) } else { um(100) },
                space: if multi { um(90) } else { um(100) },
                drill: um(150),
                via_diameter: Some(um(250)),
                via_ring: ring(um(50), um(75)),
                pad_ring: if multi { ring(um(150), um(200)) } else { ring(um(180), um(250)) },
                npth: um(500),
                min_board: mm(3000, 3000),
                max_board: match copper_layers {
                    0..=2 => mm(670_000, 600_000),
                    4 => mm(663_000, 593_000),
                    _ => mm(656_000, 586_000),
                },
            },
            House::Pcbway => Limits {
                track: um(100),
                space: um(100),
                drill: um(150),
                via_diameter: None,
                via_ring: ring(76_200, um(150)),
                pad_ring: ring(um(150), um(150)),
                npth: um(150),
                min_board: mm(3000, 3000),
                max_board: if multi { mm(560_000, 1_150_000) } else { mm(600_000, 1_200_000) },
            },
            House::Oshpark => Limits {
                track: if multi { um(127) } else { 152_400 },
                space: if multi { um(127) } else { 152_400 },
                drill: um(254),
                via_diameter: None,
                via_ring: if multi { ring(101_600, 101_600) } else { ring(um(127), um(127)) },
                pad_ring: if multi { ring(101_600, 101_600) } else { ring(um(127), um(127)) },
                npth: um(254),
                min_board: mm(6350, 6350),
                max_board: mm(406_400, 558_800),
            },
        }
    }

    pub fn layers(self, enabled: Lset) -> Vec<PcbLayerId> {
        let mut layers: Vec<PcbLayerId> = enabled.cu_stack();
        for layer in [F_PASTE, B_PASTE, F_SILKS, B_SILKS, F_MASK, B_MASK, EDGE_CUTS] {
            if enabled.contains(layer) {
                layers.push(layer);
            }
        }
        layers
    }

    fn x2(self) -> bool {
        self != House::Pcbway
    }

    fn protel_names(self) -> bool {
        self != House::Pcbway
    }

    fn combined_drill(self) -> bool {
        self != House::Jlcpcb
    }

    fn routed_slots(self) -> bool {
        self == House::Pcbway
    }

    pub fn gerber_job(self, board: &Path, layers: &[PcbLayerId], output: &Path, check_zones: bool) -> ExportPcbGerbers {
        let mut job = ExportPcbGerbers::default();
        job.plot.filename = board.to_string_lossy().into_owned();
        job.base.set_configured_output_path(&directory(output));
        job.plot.arg_layers = Some(layer_list(layers));
        job.plot.arg_common_layers = Some(String::new());
        job.plot.plot_footprint_values = true;
        job.plot.plot_ref_des = true;
        job.plot.plot_drawing_sheet = false;
        job.plot.sketch_pads_on_fab_layers = false;
        job.plot.hide_dnp_fps_on_fab_layers = false;
        job.plot.sketch_dnp_fps_on_fab_layers = false;
        job.plot.crossout_dnp_fps_on_fab_layers = false;
        job.plot.subtract_solder_mask_from_silk = false;
        job.plot.use_drill_origin = false;
        job.plot.check_zones_before_plot = check_zones;
        job.gerber.disable_aperture_macros = false;
        job.gerber.include_netlist_attributes = true;
        job.gerber.use_x2_format = self.x2();
        job.gerber.use_protel_file_extension = self.protel_names();
        job.gerber.precision = 6;
        job
    }

    pub fn drill_job(self, board: &Path, output: &Path) -> ExportPcbDrill {
        let mut job = ExportPcbDrill::default();
        job.filename = board.to_string_lossy().into_owned();
        job.base.set_configured_output_path(&directory(output));
        job.format = DrillFormat::Excellon;
        job.drill_units = DrillUnits::Mm;
        job.zero_format = ZerosFormat::Decimal;
        job.drill_origin = DrillOrigin::Abs;
        job.excellon_oval_drill_route = self.routed_slots();
        job.excellon_mirror_y = false;
        job.excellon_minimal_header = false;
        job.excellon_combine_pth_npth = self.combined_drill();
        job.generate_map = false;
        job.generate_report = false;
        job.generate_tenting = false;
        job.gerber_precision = 6;
        job
    }

    pub fn gerber_cli_args(self, board: &Path, layers: &[PcbLayerId], output: &Path, check_zones: bool) -> Vec<String> {
        let mut args: Vec<String> = ["pcb", "export", "gerbers", "--layers"].map(String::from).to_vec();
        args.push(layer_list(layers));
        args.extend(["--precision".into(), "6".into()]);
        if check_zones {
            args.push("--check-zones".into());
        }
        if !self.x2() {
            args.push("--no-x2".into());
        }
        if !self.protel_names() {
            args.push("--no-protel-ext".into());
        }
        args.extend(["--output".into(), directory(output), board.to_string_lossy().into_owned()]);
        args
    }

    pub fn drill_cli_args(self, board: &Path, output: &Path) -> Vec<String> {
        let mut args: Vec<String> = ["pcb", "export", "drill", "--format", "excellon", "--excellon-units", "mm", "--excellon-zeros-format", "decimal", "--drill-origin", "absolute", "--excellon-oval-format"]
            .map(String::from)
            .to_vec();
        args.push(if self.routed_slots() { "route" } else { "alternate" }.into());
        if !self.combined_drill() {
            args.push("--excellon-separate-th".into());
        }
        args.extend(["--output".into(), directory(output), board.to_string_lossy().into_owned()]);
        args
    }

    pub fn upload_name(self, stem: &str, file_name: &str) -> String {
        let safe = safe_name(stem);
        let renamed = match file_name.strip_prefix(stem) {
            Some(rest) => format!("{safe}{rest}"),
            None => file_name.to_string(),
        };
        if self != House::Oshpark {
            return renamed;
        }
        let Some((_, extension)) = renamed.rsplit_once('.') else { return renamed };
        let suffix = match extension {
            "gtl" => "GTL".to_string(),
            "gbl" => "GBL".to_string(),
            "gto" => "GTO".to_string(),
            "gbo" => "GBO".to_string(),
            "gts" => "GTS".to_string(),
            "gbs" => "GBS".to_string(),
            "gtp" => "GTP".to_string(),
            "gbp" => "GBP".to_string(),
            "gm1" => "GKO".to_string(),
            "drl" => "XLN".to_string(),
            other => match other.strip_prefix('g').and_then(|ordinal| ordinal.parse::<u32>().ok()) {
                Some(ordinal) => format!("G{}L", ordinal + 1),
                None => return renamed,
            },
        };
        format!("{safe}.{suffix}")
    }
}

pub fn safe_name(stem: &str) -> String {
    stem.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '_' }).collect()
}

pub fn layer_list(layers: &[PcbLayerId]) -> String {
    layers.iter().map(|layer| layer.name()).collect::<Vec<_>>().join(",")
}

fn directory(output: &Path) -> String {
    let mut text = output.to_string_lossy().into_owned();
    if !text.ends_with('/') && !text.ends_with('\\') {
        text.push('/');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oshpark_names_follow_its_pattern() {
        let house = House::Oshpark;
        for (from, to) in [("my board-F_Cu.gtl", "my_board.GTL"), ("my board-In1_Cu.g1", "my_board.G2L"), ("my board-Edge_Cuts.gm1", "my_board.GKO"), ("my board.drl", "my_board.XLN")] {
            assert_eq!(house.upload_name("my board", from), to);
        }
        assert_eq!(House::Jlcpcb.upload_name("über", "über-F_Cu.gtl"), "_ber-F_Cu.gtl");
    }
}
