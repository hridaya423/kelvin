use crate::jobs::other::{ExportSchPlot, SchPlotFormat};

use super::job::{PdfPageOrder, open_session, screen_page};
use super::plot_screen_bitmaps;

const SCHEMATIC: &str = r#"(kicad_sch
	(version 20250114)
	(generator "eeschema")
	(uuid "11111111-1111-4111-8111-111111111111")
	(paper "A4")
	(lib_symbols)
	(image
		(at 50.8 50.8)
		(uuid "22222222-2222-4222-8222-222222222222")
		(data "bm90IGFuIGltYWdl")
	)
	(text "after the picture"
		(at 76.2 76.2 0)
		(uuid "33333333-3333-4333-8333-333333333333")
	)
	(sheet_instances
		(path "/"
			(page "1")
		)
	)
)
"#;

fn without_date(pdf: Vec<u8>) -> Vec<u8> {
    let mut pdf = pdf;
    if let Some(at) = pdf.windows(2).position(|pair| pair == b"D:") {
        pdf[at..at + 21].fill(b'0');
    }
    pdf
}

#[test]
fn a_page_refused_at_its_bitmaps_is_plotted_again_with_the_bytes_of_the_serial_path() {
    let directory = std::env::temp_dir().join(format!("kelvin-pdf-redo-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let file = directory.join("redo.kicad_sch");
    std::fs::write(&file, SCHEMATIC).unwrap();
    let mut job = ExportSchPlot::new(SchPlotFormat::Pdf);
    job.plot.filename = file.to_string_lossy().into_owned();
    job.plot.min_pen_width = 20_000;
    let session = open_session(&job).unwrap_or_else(|error| panic!("{error:?}"));
    let sheet = session.plot_sheets()[0];
    let ctx = session.context(sheet);
    let order: PdfPageOrder = session.pdf_page_order(sheet);
    assert_eq!(order.1.bitmaps.len(), 1);

    let page = session.detached_pdf_page(sheet, &order).expect("the page needs nothing of the document");
    let mut plotter = session.new_pdf_page_plotter();
    session.setup_plot_page_pdf(&mut plotter, &screen_page(ctx.screen()));
    plotter.start_plot_named("1", "");
    assert!(!plotter.place_detached_page(page, |plotter| plot_screen_bitmaps(plotter, &ctx, &order.1)));

    let output = directory.join("redo.pdf");
    assert!(without_date(session.plot_pdf_pages(&output, true)) == without_date(session.plot_pdf_pages(&output, false)));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_jpeg_picture_is_an_image_of_the_pdf() {
    let directory = std::env::temp_dir().join(format!("kelvin-pdf-jpeg-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let file = directory.join("jpeg.kicad_sch");
    let jpeg = crate::sch::items::base64_encode(include_bytes!("../../../tests/data/wximage/j420.jpg"));
    std::fs::write(&file, SCHEMATIC.replace("bm90IGFuIGltYWdl", &jpeg)).unwrap();
    let mut job = ExportSchPlot::new(SchPlotFormat::Pdf);
    job.plot.filename = file.to_string_lossy().into_owned();
    let session = open_session(&job).unwrap_or_else(|error| panic!("{error:?}"));
    let pdf = session.plot_pdf(&directory.join("jpeg.pdf"));
    assert!(pdf.windows(15).any(|window| window == b"/Subtype /Image"));
    let _ = std::fs::remove_dir_all(&directory);
}
