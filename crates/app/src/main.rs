mod shell;
mod theme;

use rune::AppSpec;

fn main() {
    rune::run(AppSpec {
        min_size: Some((960.0, 640.0)),
        scenes: shell::SCENES,
        fonts: theme::text::FONTS,
        families: theme::text::FAMILIES,
        poll: Some(shell::poll),
        on_key: Some(shell::on_key),
        ..AppSpec::new("Kelvin", (1440.0, 900.0), shell::init, shell::view)
    });
}
