// Port of KiCad 10.0.8 libs/kimath/include/geometry/shape.h, geometry/approximation.h and include/core/mirror.h.

pub const MIN_PRECISION_IU: i32 = 4;
pub const ARC_HIGH_DEF: i32 = 5000;
pub const ARC_LOW_DEF: i32 = 20000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorLoc {
    Outside,
    Inside,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlipDirection {
    LeftRight,
    TopBottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeType {
    Rect,
    Segment,
    LineChain,
    Circle,
    Simple,
    PolySet,
    Compound,
    Arc,
    Null,
    PolySetTriangle,
}

impl ShapeType {
    pub fn as_str(self) -> &'static str {
        match self {
            ShapeType::Rect => "SH_RECT",
            ShapeType::Segment => "SH_SEGMENT",
            ShapeType::LineChain => "SH_LINE_CHAIN",
            ShapeType::Circle => "SH_CIRCLE",
            ShapeType::Simple => "SH_SIMPLE",
            ShapeType::PolySet => "SH_POLY_SET",
            ShapeType::Compound => "SH_COMPOUND",
            ShapeType::Arc => "SH_ARC",
            ShapeType::Null => "SH_NULL",
            ShapeType::PolySetTriangle => "SH_POLY_SET_TRIANGLE",
        }
    }
}
