use std::path::Path;

use crate::pcb::board::Board;
use crate::pcb::board_outline::board_polygon_outlines;

use super::super::canvas::{Canvas, Rgb};
use super::super::{FabError, assembly::Part, assembly::parts};
use super::{geometry, groups};

const WIDTH: u32 = 1600;
const MARGIN: i64 = 32;
const VIEW: i64 = 620;
const HEAD: i64 = 84;
const ROW: i64 = 24;
const ROWS: usize = 14;

const PAPER: Rgb = [244, 242, 238];
const CARD: Rgb = [255, 255, 255];
const INK: Rgb = [30, 30, 32];
const MUTED: Rgb = [112, 110, 104];
const RULE: Rgb = [226, 223, 216];
const EDGE: Rgb = [60, 62, 66];
const BODY: Rgb = [186, 182, 172];
const COPPER: Rgb = [150, 146, 136];
const PIN_ONE: Rgb = [214, 82, 44];

struct View {
    origin: [f64; 2],
    scale: f64,
    corner: [f64; 2],
    mirrored: bool,
    width: f64,
}

impl View {
    fn at(&self, x: f64, y: f64) -> (f64, f64) {
        let across = (x - self.origin[0]) * self.scale;
        let across = if self.mirrored { self.width - across } else { across };
        (self.corner[0] + across, self.corner[1] + (y - self.origin[1]) * self.scale)
    }
}

fn pad_points(geometry: &serde_json::Value) -> Option<Vec<Vec<(f64, f64)>>> {
    let figure = |at: usize| geometry.get(at).and_then(serde_json::Value::as_f64);
    match geometry.get(0)?.as_u64()? {
        0 => {
            let (x, y, radius) = (figure(1)?, figure(2)?, figure(3)?);
            Some(vec![(0..20).map(|step| (f64::from(step) / 20.0 * std::f64::consts::TAU).sin_cos()).map(|(sin, cos)| (x + radius * cos, y + radius * sin)).collect()])
        }
        1 => {
            let (x, y, w, h, angle) = (figure(1)?, figure(2)?, figure(3)?, figure(4)?, figure(5)?);
            let (sin, cos) = angle.to_radians().sin_cos();
            let corner = |dx: f64, dy: f64| (x + dx * cos + dy * sin, y - dx * sin + dy * cos);
            Some(vec![vec![corner(-w / 2.0, -h / 2.0), corner(w / 2.0, -h / 2.0), corner(w / 2.0, h / 2.0), corner(-w / 2.0, h / 2.0)]])
        }
        _ => Some(
            geometry
                .get(1)?
                .as_array()?
                .iter()
                .filter_map(|ring| Some(ring.as_array()?.chunks_exact(2).filter_map(|pair| Some((pair[0].as_f64()?, pair[1].as_f64()?))).collect()))
                .collect(),
        ),
    }
}

fn side(canvas: &mut Canvas, board: &Board, listed: &[&Part], back: bool, left: i64, width: i64) {
    let (_, outline) = board_polygon_outlines(board, false);
    let rings: Vec<Vec<(f64, f64)>> = outline
        .cpolygons()
        .iter()
        .flat_map(|polygon| polygon.iter())
        .map(|chain| chain.cpoints().iter().map(|point| (f64::from(point.x) / 1000.0, f64::from(point.y) / 1000.0)).collect())
        .collect();
    let boxes = listed.iter().filter(|part| part.has_pads).flat_map(|part| {
        let corners = geometry::outline_box(board, &board.footprints[part.index]);
        corners.chunks_exact(2).map(|pair| (pair[0] as f64, pair[1] as f64)).collect::<Vec<_>>()
    });
    let bounds = rings
        .iter()
        .flatten()
        .copied()
        .chain(boxes)
        .fold(None, |bounds: Option<[f64; 4]>, (x, y)| {
            let [a, b, c, d] = bounds.unwrap_or([x, y, x, y]);
            Some([a.min(x), b.min(y), c.max(x), d.max(y)])
        })
        .unwrap_or_else(|| geometry::footprint_bounds(board).map(|value| value as f64));
    let (w, h) = ((bounds[2] - bounds[0]).max(1.0), (bounds[3] - bounds[1]).max(1.0));
    let scale = ((width - 24) as f64 / w).min((VIEW - 48) as f64 / h);
    let view = View {
        origin: [bounds[0], bounds[1]],
        scale,
        corner: [left as f64 + (width as f64 - w * scale) / 2.0, (HEAD + 36) as f64 + ((VIEW - 48) as f64 - h * scale) / 2.0],
        mirrored: back,
        width: w * scale,
    };
    canvas.fill(left, HEAD, width, VIEW, CARD);
    let here: Vec<&&Part> = listed.iter().filter(|part| part.bottom == back && part.has_pads).collect();
    canvas.text((left + 16) as f64, (HEAD + 20) as f64, 16.0, INK, if back { "Back, seen from below" } else { "Front" });
    let count = format!("{} parts", here.len());
    canvas.text((left + width - 16) as f64 - canvas.text_width(&count, 14.0), (HEAD + 20) as f64, 14.0, MUTED, &count);
    for ring in &rings {
        for index in 0..ring.len() {
            let (a, b) = (ring[index], ring[(index + 1) % ring.len()]);
            canvas.line(view.at(a.0, a.1), view.at(b.0, b.1), 1.4, EDGE);
        }
    }
    for part in &here {
        let footprint = &board.footprints[part.index];
        let corners = geometry::outline_box(board, footprint);
        let quad: Vec<(f64, f64)> = corners.chunks_exact(2).map(|pair| view.at(pair[0] as f64, pair[1] as f64)).collect();
        canvas.polygon(&quad, BODY, if part.dnp { 0.12 } else { 0.34 });
        let layer = if back { 2 } else { 1 };
        for pad in geometry::pads(board, footprint) {
            if pad["s"].as_u64().unwrap_or(0) & layer == 0 {
                continue;
            }
            let one = pad["one"].as_bool().unwrap_or(false);
            for ring in pad_points(&pad["g"]).into_iter().flatten() {
                let ring: Vec<(f64, f64)> = ring.into_iter().map(|(x, y)| view.at(x, y)).collect();
                canvas.polygon(&ring, if one { PIN_ONE } else { COPPER }, 1.0);
                if one {
                    let n = ring.len() as f64;
                    let (x, y) = ring.iter().fold((0.0, 0.0), |sum, point| (sum.0 + point.0 / n, sum.1 + point.1 / n));
                    canvas.line((x, y), (x, y), 5.0, PIN_ONE);
                }
            }
        }
    }
    for part in &here {
        let corners = geometry::outline_box(board, &board.footprints[part.index]);
        let quad: Vec<(f64, f64)> = corners.chunks_exact(2).map(|pair| view.at(pair[0] as f64, pair[1] as f64)).collect();
        let (x0, x1) = quad.iter().fold((f64::MAX, f64::MIN), |range, p| (range.0.min(p.0), range.1.max(p.0)));
        let (y0, y1) = quad.iter().fold((f64::MAX, f64::MIN), |range, p| (range.0.min(p.1), range.1.max(p.1)));
        let size = ((y1 - y0) * 0.55).clamp(0.0, 13.0);
        let wide = canvas.text_width(&part.reference, size.max(1.0));
        if size >= 7.0 && wide + 4.0 <= x1 - x0 {
            canvas.text((x0 + x1 - wide) / 2.0, (y0 + y1) / 2.0, size, INK, &part.reference);
        }
    }
}

pub fn sheet(board: &Board, path: &Path) -> Result<Vec<u8>, FabError> {
    let all = parts(board, path);
    let listed: Vec<&Part> = all.iter().filter(|part| part.has_pads || !part.excluded_from_bom).collect();
    let (lines, _) = groups(&listed);
    let fitted = listed.iter().filter(|part| !part.excluded_from_bom && !part.dnp).count();
    let shown = lines.len().min(ROWS);
    let table_top = HEAD + VIEW + 20;
    let height = table_top + 40 + ROW * shown as i64 + if lines.len() > shown { ROW } else { 0 } + MARGIN;
    let mut canvas = Canvas::new(WIDTH, height as u32, PAPER);
    let stem = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    canvas.text(MARGIN as f64, 34.0, 26.0, INK, &format!("{stem}: assembly"));
    canvas.text(MARGIN as f64, 64.0, 14.0, MUTED, &format!("{} BOM lines, {fitted} parts to fit. Pin 1 and cathodes in orange.", lines.len()));
    let half = (i64::from(WIDTH) - 2 * MARGIN - 16) / 2;
    side(&mut canvas, board, &listed, false, MARGIN, half);
    side(&mut canvas, board, &listed, true, MARGIN + half + 16, half);
    canvas.fill(MARGIN, table_top, i64::from(WIDTH) - 2 * MARGIN, height - table_top - MARGIN / 2, CARD);
    let columns = [(MARGIN + 16, 60, "Qty"), (MARGIN + 80, 260, "Value"), (MARGIN + 356, 420, "Footprint"), (MARGIN + 792, i64::from(WIDTH) - 2 * MARGIN - 808, "References")];
    for (x, width, title) in columns {
        canvas.fitted_text(x as f64, (table_top + 22) as f64, 13.0, width as f64, MUTED, title);
    }
    for (row, line) in lines.iter().take(shown).enumerate() {
        let y = table_top + 40 + ROW * row as i64;
        canvas.fill(MARGIN + 16, y, i64::from(WIDTH) - 2 * MARGIN - 32, 1, RULE);
        let refs: Vec<&str> = line["refs"].as_array().into_iter().flatten().filter_map(|at| at.as_u64()).map(|at| listed[at as usize].reference.as_str()).collect();
        let quantity = refs.len().to_string();
        let footprint = line["footprint"].as_str().unwrap_or_default();
        let cells = [quantity.as_str(), line["value"].as_str().unwrap_or_default(), footprint, &refs.join(", ")];
        for ((x, width, _), cell) in columns.into_iter().zip(cells) {
            canvas.fitted_text(x as f64, (y + ROW / 2 + 1) as f64, 13.0, width as f64, INK, cell);
        }
    }
    if lines.len() > shown {
        let y = table_top + 40 + ROW * shown as i64 + ROW / 2;
        canvas.text((MARGIN + 16) as f64, y as f64, 13.0, MUTED, &format!("and {} more lines in the HTML file", lines.len() - shown));
    }
    canvas.png().map_err(FabError::Export)
}
