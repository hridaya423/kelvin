// Port of KiCad 10.0.8 libs/kimath/include/geometry/shape_file_io.h and src/geometry/shape_file_io.cpp.

use std::fs::{File, OpenOptions};
use std::io::Write;

use super::shape::ShapeRef;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IoMode {
    Read,
    Append,
    Write,
}

enum Sink {
    Stdout,
    File(File),
    Closed,
}

pub struct ShapeFileIo {
    sink: Sink,
    group_active: bool,
    mode: IoMode,
}

impl ShapeFileIo {
    pub fn to_stdout() -> ShapeFileIo {
        ShapeFileIo { sink: Sink::Stdout, group_active: false, mode: IoMode::Write }
    }

    pub fn open(filename: &str, mode: IoMode) -> ShapeFileIo {
        let sink = if filename.is_empty() {
            Sink::Closed
        } else {
            let opened = match mode {
                IoMode::Read => File::open(filename),
                IoMode::Write => File::create(filename),
                IoMode::Append => OpenOptions::new().append(true).create(true).open(filename),
            };
            opened.map_or(Sink::Closed, Sink::File)
        };
        ShapeFileIo { sink, group_active: false, mode }
    }

    pub fn begin_group(&mut self, name: &str) {
        assert!(self.mode != IoMode::Read, "a reader cannot write");
        if matches!(self.sink, Sink::Closed) {
            return;
        }
        self.print(&format!("group {name}\n"));
        self.group_active = true;
    }

    pub fn end_group(&mut self) {
        assert!(self.mode != IoMode::Read, "a reader cannot write");
        if matches!(self.sink, Sink::Closed) || !self.group_active {
            return;
        }
        self.print("endgroup\n");
        self.group_active = false;
    }

    pub fn write(&mut self, shape: ShapeRef<'_>, name: &str) {
        assert!(self.mode != IoMode::Read, "a reader cannot write");
        if matches!(self.sink, Sink::Closed) {
            return;
        }
        if !self.group_active {
            self.print("group default\n");
        }
        let formatted = shape.format(true);
        self.print(&format!("shape {} {} {}\n", shape.shape_type() as i32, name, formatted));
        self.flush();
    }

    fn print(&mut self, text: &str) {
        let _ = match &mut self.sink {
            Sink::Stdout => std::io::stdout().write_all(text.as_bytes()),
            Sink::File(file) => file.write_all(text.as_bytes()),
            Sink::Closed => Ok(()),
        };
    }

    fn flush(&mut self) {
        let _ = match &mut self.sink {
            Sink::Stdout => std::io::stdout().flush(),
            Sink::File(file) => file.flush(),
            Sink::Closed => Ok(()),
        };
    }
}

impl Drop for ShapeFileIo {
    fn drop(&mut self) {
        if matches!(self.sink, Sink::Closed) {
            return;
        }
        if self.group_active && self.mode != IoMode::Read {
            self.print("endgroup\n");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::shape_rect::ShapeRect;
    use crate::geom::shape_segment::ShapeSegment;
    use crate::geom::V2;

    fn scratch(name: &str) -> String {
        let dir = std::env::temp_dir().join(format!("kelvin-shape-io-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("shapes.txt").to_string_lossy().into_owned()
    }

    #[test]
    fn each_shape_without_a_group_writes_the_default_group_line_and_an_append_adds_to_the_file() {
        let file = scratch("write");
        let rect = ShapeRect::new(1, 2, 30, 40);
        let segment = ShapeSegment::new(V2::new(0, 0), V2::new(5, 6), 7);
        {
            let mut io = ShapeFileIo::open(&file, IoMode::Write);
            io.write(ShapeRef::Rect(&rect), "pad");
            io.write(ShapeRef::Segment(&segment), "track");
        }
        let text = std::fs::read_to_string(&file).unwrap();
        let expected = format!(
            "group default\nshape 0 pad {}\ngroup default\nshape 1 track {}\n",
            ShapeRef::Rect(&rect).format(true),
            ShapeRef::Segment(&segment).format(true)
        );
        assert_eq!(text, expected);
        assert!(text.contains("SHAPE_RECT( 1, 2, 30, 40, 0);"));
        {
            let mut io = ShapeFileIo::open(&file, IoMode::Append);
            io.begin_group("second");
            io.write(ShapeRef::Rect(&rect), "again");
            io.end_group();
            io.end_group();
        }
        let appended = std::fs::read_to_string(&file).unwrap();
        assert_eq!(appended, format!("{expected}group second\nshape 0 again {}\nendgroup\n", ShapeRef::Rect(&rect).format(true)));
        let none = ShapeFileIo::open("", IoMode::Write);
        assert!(matches!(none.sink, Sink::Closed));
        let _ = std::fs::remove_dir_all(std::path::Path::new(&file).parent().unwrap());
    }
}
