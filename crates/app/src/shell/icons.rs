use rune::Icon;

macro_rules! glyph {
    ($id:ident, $name:literal, $body:literal) => {
        pub static $id: Icon = Icon {
            name: $name,
            view: 16.0,
            body: concat!(
                r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round">"#,
                $body,
                "</g>"
            ),
        };
    };
}

glyph!(SELECT, "kelvin-select", r#"<path d="M4.5 2.5V12.5L7.1 10.1L8.9 13.7L10.5 12.9L8.8 9.4H12.2Z"/>"#);
glyph!(ROUTE, "kelvin-route", r#"<path d="M2.5 12.5H6.5L11 8V5"/><circle cx="11" cy="3.5" r="1.5"/>"#);
glyph!(PLACE, "kelvin-place", r#"<rect x="4.5" y="4.5" width="7" height="7" rx="1"/><path d="M6.5 2.5V4.5M9.5 2.5V4.5M6.5 11.5V13.5M9.5 11.5V13.5"/>"#);
glyph!(MEASURE, "kelvin-measure", r#"<path d="M2.5 10.5L10.5 2.5L13.5 5.5L5.5 13.5Z"/><path d="M5 8L6.5 9.5M7 6L8 7M9 4L10.5 5.5"/>"#);
glyph!(WIRE, "kelvin-wire", r#"<path d="M2.5 11.5H7V4.5H13.5"/><circle cx="7" cy="11.5" r="1.25" fill="currentColor"/>"#);
glyph!(SYMBOL, "kelvin-symbol", r#"<path d="M1.5 8H3.5L4.75 5L6.75 11L8.75 5L10.75 11L12 8H14.5"/>"#);
glyph!(LABEL, "kelvin-label", r#"<path d="M2.5 5.5H10L13.5 8L10 10.5H2.5Z"/>"#);
glyph!(LAYERS, "kelvin-layers", r#"<path d="M8 2.5L13.5 5.5L8 8.5L2.5 5.5Z"/><path d="M2.5 8.5L8 11.5L13.5 8.5"/><path d="M2.5 11L8 14L13.5 11"/>"#);
glyph!(CHECKS, "kelvin-checks", r#"<circle cx="8" cy="8" r="5.5"/><path d="M5.6 8.2L7.2 9.8L10.4 6.4"/>"#);
glyph!(INSPECT, "kelvin-inspect", r#"<path d="M2.5 5H13.5M2.5 11H13.5"/><circle cx="6" cy="5" r="1.5" fill="currentColor"/><circle cx="10" cy="11" r="1.5" fill="currentColor"/>"#);
glyph!(MARK, "kelvin-mark", r#"<circle cx="8" cy="8" r="5.25" stroke-width="1.5"/><circle cx="8" cy="8" r="1.75" fill="currentColor" stroke="none"/>"#);
glyph!(NET, "kelvin-net", r#"<circle cx="3.5" cy="8" r="1.5"/><circle cx="12.5" cy="4" r="1.5"/><circle cx="12.5" cy="12" r="1.5"/><path d="M5 8H8M8 8L11 4.5M8 8L11 11.5"/>"#);
glyph!(PART, "kelvin-part", r#"<rect x="3.5" y="3.5" width="9" height="9" rx="1.5"/><circle cx="6" cy="6" r="0.75" fill="currentColor" stroke="none"/>"#);
glyph!(COMMAND, "kelvin-command", r#"<path d="M4.5 5.5L7 8L4.5 10.5M8.5 10.5H11.5"/>"#);
glyph!(RUN, "kelvin-run", r#"<path d="M12.5 8A4.5 4.5 0 1 1 11.2 4.8"/><path d="M11.5 2.5V5H9"/>"#);
glyph!(SHEETS, "kelvin-sheets", r#"<rect x="3.5" y="2.5" width="9" height="11" rx="1"/><path d="M5.5 5.5H10.5M5.5 8H10.5M5.5 10.5H8"/>"#);
glyph!(PANEL_HIDE, "kelvin-panel-hide", r#"<path d="M4 8H12"/>"#);
