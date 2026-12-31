use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;

use flate2::Compression;
use flate2::write::ZlibEncoder;

use super::face::Face;
use super::layout::{Goal, HEIGHT, Op, Page, Shade, WIDTH, Which};
use crate::plot::plotter::PlotImage;

pub(super) struct Mark {
    pub title: String,
    pub depth: usize,
    pub place: (usize, f32),
}

#[derive(Default)]
struct File {
    objects: Vec<Vec<u8>>,
}

impl File {
    fn reserve(&mut self) -> usize {
        self.objects.push(Vec::new());
        self.objects.len()
    }

    fn set(&mut self, id: usize, body: String) {
        self.objects[id - 1] = body.into_bytes();
    }

    fn add(&mut self, body: String) -> usize {
        self.objects.push(body.into_bytes());
        self.objects.len()
    }

    fn stream(&mut self, more: &str, data: &[u8]) -> usize {
        let mut packed = ZlibEncoder::new(Vec::new(), Compression::default());
        let packed = packed.write_all(data).and_then(|()| packed.finish()).unwrap_or_default();
        let mut body = format!("<< /Filter /FlateDecode /Length {} {more} >>\nstream\n", packed.len()).into_bytes();
        body.extend(packed);
        body.extend(b"\nendstream");
        self.objects.push(body);
        self.objects.len()
    }

    fn finish(self, root: usize, info: usize) -> Vec<u8> {
        let mut out = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec();
        let mut places = Vec::new();
        for (at, body) in self.objects.iter().enumerate() {
            places.push(out.len());
            out.extend(format!("{} 0 obj\n", at + 1).bytes());
            out.extend(body);
            out.extend(b"\nendobj\n");
        }
        let table = out.len();
        let mut end = format!("xref\n0 {}\n0000000000 65535 f \n", places.len() + 1);
        for place in &places {
            let _ = write!(end, "{place:010} 00000 n \n");
        }
        let _ = write!(end, "trailer\n<< /Size {} /Root {root} 0 R /Info {info} 0 R >>\nstartxref\n{table}\n%%EOF\n", places.len() + 1);
        out.extend(end.bytes());
        out
    }
}

fn words(text: &str) -> String {
    text.encode_utf16().fold("<FEFF".to_owned(), |mut made, unit| {
        let _ = write!(made, "{unit:04X}");
        made
    }) + ">"
}

fn paint(Shade(r, g, b): Shade, stroke: bool) -> String {
    let part = |value: u8| f32::from(value) / 255.0;
    format!("{:.3} {:.3} {:.3} {}\n", part(r), part(g), part(b), if stroke { "RG" } else { "rg" })
}

type Used = BTreeMap<Which, BTreeMap<u16, (f32, String)>>;

fn draw(op: &Op, faces: &BTreeMap<Which, Face>, used: &mut Used, out: &mut String) {
    match op {
        Op::Text { x, y, size, face, shade, lean, text } => {
            let Some(held) = faces.get(face) else { return };
            let glyphs = held.shape(text);
            let _ = write!(out, "{}BT /{face:?} {size:.2} Tf 1 0 {} 1 {x:.2} {:.2} Tm [", paint(*shade, false), if *lean { "0.2" } else { "0" }, HEIGHT - y);
            let known = used.entry(*face).or_default();
            for (at, glyph) in glyphs.iter().enumerate() {
                let end = glyphs.get(at + 1).map_or(text.len(), |next| next.start);
                known.entry(glyph.id).or_insert_with(|| (glyph.nominal, text.get(glyph.start..end).unwrap_or_default().to_owned()));
                let _ = write!(out, "<{:04X}>", glyph.id);
                let tighter = glyph.nominal - glyph.advance;
                if tighter.abs() > 0.5 {
                    let _ = write!(out, "{tighter:.0}");
                }
            }
            out.push_str("] TJ ET\n");
        }
        Op::Fill { x, y, w, h, shade } => {
            let _ = write!(out, "{}{x:.2} {:.2} {w:.2} {h:.2} re f\n", paint(*shade, false), HEIGHT - y - h);
        }
        Op::Pen { points, width, shade } => {
            let _ = write!(out, "{}{width:.2} w 1 J 1 j ", paint(*shade, true));
            for (at, (x, y)) in points.iter().enumerate() {
                let _ = write!(out, "{x:.2} {:.2} {} ", HEIGHT - y, if at == 0 { "m" } else { "l" });
            }
            out.push_str("S\n");
        }
        Op::Image { image, x, y, w, h } => {
            let _ = write!(out, "q {w:.2} 0 0 {h:.2} {x:.2} {:.2} cm /I{image} Do Q\n", HEIGHT - y - h);
        }
    }
}

fn add_image(file: &mut File, image: &PlotImage) -> usize {
    let mut colours = Vec::with_capacity(image.rgba.len() / 4 * 3);
    for pixel in image.rgba.chunks_exact(4) {
        let over_white = |value: u8| ((u32::from(value) * u32::from(pixel[3]) + 255 * (255 - u32::from(pixel[3]))) / 255) as u8;
        colours.extend([over_white(pixel[0]), over_white(pixel[1]), over_white(pixel[2])]);
    }
    file.stream(&format!("/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8", image.width, image.height), &colours)
}

fn add_face(file: &mut File, name: &str, face: &Face, used: &BTreeMap<u16, (f32, String)>) -> usize {
    let program = face.subset(used).unwrap_or_default();
    let data = file.stream(&format!("/Length1 {}", program.len()), &program);
    let [left, low, right, high, ascent, descent, capital] = face.metrics();
    let about = file.add(format!("<< /Type /FontDescriptor /FontName /{name} /Flags 32 /FontBBox [{left:.0} {low:.0} {right:.0} {high:.0}] /ItalicAngle 0 /Ascent {ascent:.0} /Descent {descent:.0} /CapHeight {capital:.0} /StemV 80 /FontFile2 {data} 0 R >>"));
    let widths: String = used.iter().map(|(id, (width, _))| format!("{id} [{width:.1}] ")).collect();
    let glyphs = file.add(format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {about} 0 R /CIDToGIDMap /Identity /W [{widths}] >>"));
    let mut map = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /Adobe-Identity-UCS def /CMapType 2 def\n1 begincodespacerange <0000> <FFFF> endcodespacerange\n".to_owned();
    let named: Vec<_> = used.iter().filter(|(_, (_, text))| !text.is_empty()).collect();
    for some in named.chunks(100) {
        let _ = write!(map, "{} beginbfchar\n", some.len());
        for (id, (_, text)) in some {
            let _ = write!(map, "<{id:04X}> <{}>\n", text.encode_utf16().map(|unit| format!("{unit:04X}")).collect::<String>());
        }
        map.push_str("endbfchar\n");
    }
    map.push_str("endcmap end end\n");
    let map = file.stream("", map.as_bytes());
    file.add(format!("<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [{glyphs} 0 R] /ToUnicode {map} 0 R >>"))
}

fn add_marks(file: &mut File, marks: &[Mark], pages: &[usize]) -> Option<usize> {
    let root = file.reserve();
    let ids: Vec<usize> = marks.iter().map(|_| file.reserve()).collect();
    let above = |at: usize| (0..at).rev().find(|before| marks[*before].depth < marks[at].depth);
    let under = |parent: Option<usize>| (0..marks.len()).filter(|at| above(*at) == parent).collect::<Vec<_>>();
    let ends = |held: &[usize]| held.first().zip(held.last()).map_or_else(String::new, |(first, last)| format!("/First {} 0 R /Last {} 0 R /Count {}", ids[*first], ids[*last], held.len()));
    for (at, mark) in marks.iter().enumerate() {
        let beside = under(above(at));
        let place = beside.iter().position(|other| *other == at)?;
        let near = |name: &str, other: Option<&usize>| other.map_or_else(String::new, |other| format!("/{name} {} 0 R", ids[*other]));
        let body = format!("<< /Title {} /Parent {} 0 R /Dest [{} 0 R /XYZ 0 {:.0} 0] {} {} {} >>", words(&mark.title), above(at).map_or(root, |parent| ids[parent]), pages[mark.place.0], HEIGHT - mark.place.1 + 12.0, near("Prev", place.checked_sub(1).and_then(|before| beside.get(before))), near("Next", beside.get(place + 1)), ends(&under(Some(at))));
        file.set(ids[at], body);
    }
    file.set(root, format!("<< /Type /Outlines {} >>", ends(&under(None))));
    Some(root)
}

pub(super) fn written(title: &str, pages: &[Page], images: &[PlotImage], faces: &BTreeMap<Which, Face>, marks: &[Mark], places: &BTreeMap<String, (usize, f32)>) -> Vec<u8> {
    let mut file = File::default();
    let (root, tree, resources) = (file.reserve(), file.reserve(), file.reserve());
    let ids: Vec<usize> = pages.iter().map(|_| file.reserve()).collect();
    let mut used = Used::new();
    for (page, id) in pages.iter().zip(&ids) {
        let mut content = String::new();
        page.under.iter().chain(&page.over).for_each(|op| draw(op, faces, &mut used, &mut content));
        let content = file.stream("", content.as_bytes());
        let mut links = String::new();
        for link in &page.links {
            let to = match &link.goal {
                Goal::Web(url) => format!("/A << /S /URI /URI ({}) >>", url.replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)")),
                Goal::Place(place) => match places.get(place).or_else(|| places.get(place.split('#').next().unwrap_or_default())) {
                    Some((page, y)) => format!("/Dest [{} 0 R /XYZ 0 {:.0} 0]", ids[*page], HEIGHT - y + 12.0),
                    None => continue,
                },
            };
            let _ = write!(links, "<< /Type /Annot /Subtype /Link /Border [0 0 0] /Rect [{:.2} {:.2} {:.2} {:.2}] {to} >> ", link.x, HEIGHT - link.y - link.h, link.x + link.w, HEIGHT - link.y);
        }
        file.set(*id, format!("<< /Type /Page /Parent {tree} 0 R /MediaBox [0 0 {WIDTH} {HEIGHT}] /Resources {resources} 0 R /Contents {content} 0 R /Annots [{links}] >>"));
    }
    let fonts: String = used.iter().filter_map(|(which, used)| Some(format!("/{which:?} {} 0 R ", add_face(&mut file, &format!("KELVIN+{which:?}"), faces.get(which)?, used)))).collect();
    let pictures: String = images.iter().enumerate().map(|(at, image)| format!("/I{at} {} 0 R ", add_image(&mut file, image))).collect();
    file.set(resources, format!("<< /Font << {fonts}>> /XObject << {pictures}>> >>"));
    file.set(tree, format!("<< /Type /Pages /Count {} /Kids [{}] >>", ids.len(), ids.iter().map(|id| format!("{id} 0 R ")).collect::<String>()));
    let outline = if marks.is_empty() { None } else { add_marks(&mut file, marks, &ids) };
    let outline = outline.map_or_else(String::new, |outline| format!("/Outlines {outline} 0 R /PageMode /UseOutlines"));
    file.set(root, format!("<< /Type /Catalog /Pages {tree} 0 R {outline} /ViewerPreferences << /DisplayDocTitle true >> >>"));
    let info = file.add(format!("<< /Title {} /Creator (Kelvin) >>", words(title)));
    file.finish(root, info)
}
