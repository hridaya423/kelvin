use rune::{Anim, Curve, Easing, LoopSpec, Spring, SpringPair, Transition};

pub const AT_ONCE: Spring = Spring::NONE;
pub const FAST: Spring = Spring::new(0.08, 0.0);
pub const MODERATE: Spring = Spring::new(0.16, 0.0);
pub const SLOW: Spring = Spring::new(0.17, 0.0);

pub const BUSY_AFTER: f64 = 0.1;
pub const PRESS_SCALE: f32 = 0.97;
pub const CARD_PRESS_SCALE: f32 = 0.985;
pub const TIP_ENTER: f64 = 0.08;
pub const TIP_SCALE: f32 = 0.97;
const BREATH: f64 = 1.6;
pub const DISABLED_OPACITY: f32 = 0.4;
pub const FAST_EXIT: f32 = 0.06;
pub const MODERATE_EXIT: f32 = 0.12;
pub const HAND_OVER: f32 = 0.32;

pub fn breathe(rest: f32, dim: f32) -> LoopSpec {
    LoopSpec::opacity(BREATH, 0.0, rest, dim)
}

pub fn exit_tween(duration: f32) -> Curve {
    Curve::tween(duration, Easing::EASE_IN)
}

pub fn flip(shown: bool) -> Anim {
    if shown { FAST.into() } else { exit_tween(FAST_EXIT).into() }
}

fn pair(enter: Spring, exit: f32) -> SpringPair {
    SpringPair::new(enter, Spring::new(exit, 0.0))
}

pub fn at_once() -> Transition {
    Transition::none()
}

pub fn hand_over() -> Transition {
    Transition::opacity().springs(SpringPair::new(Spring::NONE, Spring::new(HAND_OVER, 0.0)))
}

pub fn fade(enter: Spring, exit: f32) -> Transition {
    Transition::opacity().springs(pair(enter, exit))
}

pub fn enter_only(enter: Spring) -> Transition {
    Transition::opacity().springs(SpringPair::new(enter, Spring::NONE))
}

pub fn rise(enter: Spring, exit: f32, dy: f32) -> Transition {
    Transition::offset(0.0, dy).combined(Transition::opacity()).springs(pair(enter, exit))
}
