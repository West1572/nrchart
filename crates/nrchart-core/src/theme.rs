pub(crate) struct Theme {
    pub(crate) aspect_hard: &'static str,
    pub(crate) aspect_soft: &'static str,
    pub(crate) aspect_stroke_width: f64,
    pub(crate) band: &'static str,
    pub(crate) sign_glyph: &'static str,
    pub(crate) divider: &'static str,
    pub(crate) disc: &'static str,
    pub(crate) scale: &'static str,
    pub(crate) planet_glyph: &'static str,
    pub(crate) label: &'static str,
    pub(crate) pointer: &'static str,
}

pub(crate) const NEOREGUL: Theme = Theme {
    aspect_hard: "#D62828",
    aspect_soft: "#2E9E44",
    aspect_stroke_width: 0.8,
    band: "#3B1F6B",
    sign_glyph: "#F0B429",
    divider: "#D4870A",
    disc: "#FFF8E1",
    scale: "#2C2C2C",
    planet_glyph: "#3B1F6B",
    label: "#2C2C2C",
    pointer: "#D4870A",
};
