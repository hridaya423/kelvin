// Port of KiCad 10.0.8 `GetDefaultDescription` of the classes in common/jobs/job_*.cpp.

use super::{Job, RenderFormat, SchNetlistFormat, SchPlotFormat};

impl Job {
    /// What a jobset shows for a job that has no description of its own.
    pub fn default_description(&self) -> String {
        match self {
            Job::PcbDrc(_) => "Perform DRC".to_string(),
            Job::SchErc(_) => "Perform ERC".to_string(),
            Job::PcbImport(_) => "Import PCB".to_string(),
            Job::PcbRender(job) => format!("Render {}", if job.format == RenderFormat::Jpeg { "JPEG" } else { "PNG" }),
            Job::ExportPcb3d(_) => "3D model export".to_string(),
            Job::ExportPcbGerbers(_) => "Export Gerbers".to_string(),
            Job::ExportPcbDrill(_) => "Export drill data".to_string(),
            Job::ExportPcbDxf(_) => "Export DXF".to_string(),
            Job::ExportPcbPdf(_) => "Export PDF".to_string(),
            Job::ExportPcbPs(_) => "Export Postscript".to_string(),
            Job::ExportPcbSvg(_) => "Export SVG".to_string(),
            Job::ExportPcbHpgl(_) => "Export HPGL".to_string(),
            Job::ExportPcbGencad(_) => "Export GenCAD File".to_string(),
            Job::ExportPcbIpc2581(_) => "Export IPC-2581".to_string(),
            Job::ExportPcbIpcd356(_) => "Export IPC-D-356".to_string(),
            Job::ExportPcbOdb(_) => "Export ODB++".to_string(),
            Job::ExportPcbPos(_) => "Export position data".to_string(),
            Job::ExportPcbStats(_) => "Export board statistics".to_string(),
            Job::ExportSchPlot(job) => match job.plot.plot_format {
                SchPlotFormat::Pdf => "Export PDF",
                SchPlotFormat::Dxf => "Export DXF",
                SchPlotFormat::Svg => "Export SVG",
                SchPlotFormat::Post => "Export Postscript",
                SchPlotFormat::Hpgl => "Export HPGL",
            }
            .to_string(),
            Job::ExportSchBom(_) => "Generate bill of materials".to_string(),
            Job::ExportSchNetlist(job) => format!(
                "Export {} netlist",
                match job.format {
                    SchNetlistFormat::KicadSexpr => "KiCad",
                    SchNetlistFormat::KicadXml => "XML",
                    SchNetlistFormat::OrcadPcb2 => "OrcadPCB2",
                    SchNetlistFormat::Allegro => "Allegro",
                    SchNetlistFormat::Pads => "PADS",
                    SchNetlistFormat::Cadstar => "CadStar",
                    SchNetlistFormat::Spice => "SPICE",
                    SchNetlistFormat::SpiceModel => "SPICE Model",
                }
            ),
            Job::ExportSchPythonBom(_) => "Schematic PythonBOM export".to_string(),
            Job::SpecialCopyFiles(_) => "Copy files".to_string(),
            Job::SpecialExecute(_) => "Execute command".to_string(),
            Job::Unknown(job) => format!("Unsupported job type '{}'", job.job_type),
            _ => String::new(),
        }
    }
}
