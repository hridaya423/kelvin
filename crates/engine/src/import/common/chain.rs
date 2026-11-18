use crate::geom::shape_line_chain::ShapeLineChain;
use crate::pcb::polyline::{LineChain, ShapeArc};

/// A kimath chain as the board model holds it, with its arcs.
pub fn line_chain(chain: &ShapeLineChain) -> LineChain {
    LineChain {
        points: chain.cpoints().to_vec(),
        shapes: chain.cshapes().to_vec(),
        arcs: chain.carcs().iter().map(|arc| ShapeArc::new(arc.p0(), arc.arc_mid(), arc.p1())).collect(),
        closed: chain.is_closed(),
    }
}
