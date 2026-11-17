use rune::{Anim, Curve, Easing, Spring, SpringPair, Transition};

pub const FAST: Spring = Spring::new(0.08, 0.0);
pub const MODERATE: Spring = Spring::new(0.16, 0.0);
pub const SLOW: Spring = Spring::new(0.24, 0.12);

pub const FAST_EXIT: f32 = 0.06;
pub const MODERATE_EXIT: f32 = 0.12;
pub const SLOW_EXIT: f32 = 0.16;

pub fn exit_tween(duration: f32) -> Curve {
    Curve::tween(duration, Easing::EASE_IN)
}

pub fn flip(shown: bool) -> Anim {
    if shown { FAST.into() } else { exit_tween(FAST_EXIT).into() }
}

fn pair(enter: Spring, exit: f32) -> SpringPair {
    SpringPair::new(enter, Spring::new(exit, 0.0))
}

pub fn fade(enter: Spring, exit: f32) -> Transition {
    Transition::opacity().springs(pair(enter, exit))
}

pub fn rise(enter: Spring, exit: f32, dy: f32) -> Transition {
    Transition::offset(0.0, dy).combined(Transition::opacity()).springs(pair(enter, exit))
}

pub fn grow(enter: Spring, exit: f32, scale: f32) -> Transition {
    Transition::scale(scale).springs(pair(enter, exit))
}
