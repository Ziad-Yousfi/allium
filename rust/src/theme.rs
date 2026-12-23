//! Couleurs, polices du système et style général.

use egui::epaint::text::{FontData, FontDefinitions};
use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, Vec2, vec2};
use std::path::PathBuf;
use std::sync::Arc;

pub const BG: Color32 = Color32::from_rgb(0x08, 0x09, 0x0b);
pub const SIDEBAR: Color32 = Color32::from_rgb(0x0d, 0x10, 0x14);
pub const MENU: Color32 = Color32::from_rgb(0x0e, 0x12, 0x16);
pub const DIALOG: Color32 = Color32::from_rgb(0x0f, 0x13, 0x17);
pub const COMPOSER: Color32 = Color32::from_rgb(0x12, 0x16, 0x1b);
pub const CODE_BG: Color32 = Color32::from_rgb(0x0a, 0x0e, 0x0c);
pub const TEXT: Color32 = Color32::from_rgb(0xe9, 0xed, 0xf3);
pub const SOFT: Color32 = Color32::from_rgb(0xb7, 0xbf, 0xcc);
pub const MUTED: Color32 = Color32::from_rgb(0x79, 0x81, 0x8f);
pub const DIM: Color32 = Color32::from_rgb(0x6a, 0x72, 0x80);
pub const DANGER: Color32 = Color32::from_rgb(0xf8, 0x71, 0x71);
pub const DANGER_SOFT: Color32 = Color32::from_rgb(0xff, 0xb4, 0xb4);

pub const LINE: Color32 = white(18);
pub const LINE_STRONG: Color32 = white(33);

/// Blanc translucide.
pub const fn white(alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha)
}

pub fn alpha(color: Color32, alpha: f32) -> Color32 {
    color.gamma_multiply(alpha)
}

pub struct Theme {
    pub id: &'static str,
    pub label: &'static str,
    pub accent: Color32,
    pub accent2: Color32,
    pub light: Color32,
    /// Texte posé sur la couleur d'accent.
    pub ink: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

const fn theme(id: &'static str, label: &'static str, colors: [u32; 4]) -> Theme {
    let [accent, accent2, light, ink] = colors;
    Theme { id, label, accent: hex(accent), accent2: hex(accent2), light: hex(light), ink: hex(ink) }
}

pub static THEMES: [Theme; 6] = [
    theme("emerald", "Émeraude", [0x6ee7a4, 0x38d996, 0x82eeae, 0x042717]),
    theme("ocean", "Océan", [0x63a4ff, 0x2f7ff0, 0x8bbdff, 0x041830]),
    theme("violet", "Violet", [0xb18cff, 0x8b5cf6, 0xc9b1ff, 0x1a0f2e]),
    theme("amber", "Ambre", [0xf5c264, 0xe8a33d, 0xffd98f, 0x2a1c04]),
    theme("rose", "Rose", [0xff8fa8, 0xf4678a, 0xffb3c4, 0x2b0713]),
    theme("slate", "Ardoise", [0xbec8d6, 0x94a3b8, 0xdbe3ee, 0x11161c]),
];

pub fn find(id: &str) -> &'static Theme {
    THEMES.iter().find(|theme| theme.id == id).unwrap_or(&THEMES[0])
}

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// Polices du système, projetées en mémoire : seules les pages lues occupent de la
/// RAM, et elles sont partagées avec les autres applications.
fn fonts() -> FontDefinitions {
    let folder = std::env::var_os("SystemRoot").or_else(|| std::env::var_os("windir"));
    let folder = folder.map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from).join("Fonts");
    let mut fonts = FontDefinitions::empty();
    let mut load = |name: &str, files: &[&str]| {
        files.iter().any(|file| {
            // `join` garde tel quel un chemin absolu (polices de test sous Linux).
            let Ok(file) = std::fs::File::open(folder.join(file)) else { return false };
            // SAFETY: les polices du système ne sont pas modifiées pendant l'exécution.
            let Ok(map) = (unsafe { memmap2::Mmap::map(&file) }) else { return false };
            fonts.font_data.insert(name.into(), Arc::new(FontData::from_blob(Arc::new(map), 0)));
            true
        })
    };
    const DEJAVU: &str = "/usr/share/fonts/truetype/dejavu/";
    let linux = |file: &str| format!("{DEJAVU}{file}");
    load("text", &["segoeui.ttf", "arial.ttf", "tahoma.ttf", &linux("DejaVuSans.ttf")]);
    load("bold", &["seguisb.ttf", "segoeuib.ttf", "arialbd.ttf", &linux("DejaVuSans-Bold.ttf")]);
    load("mono", &["CascadiaCode.ttf", "consola.ttf", "cour.ttf", &linux("DejaVuSansMono.ttf")]);
    // Repli : symboles, emojis, chinois, japonais, coréen, langues indiennes.
    let mut fallback = Vec::new();
    for file in ["seguisym.ttf", "seguiemj.ttf", "msyh.ttc", "YuGothR.ttc", "malgun.ttf", "Nirmala.ttf", "Nirmala.ttc"] {
        if load(file, &[file]) {
            fallback.push(file.to_owned());
        }
    }
    for (family, names) in [
        (FontFamily::Proportional, ["text", "bold"]),
        (FontFamily::Name("bold".into()), ["bold", "text"]),
        (FontFamily::Monospace, ["mono", "text"]),
    ] {
        let known = names.iter().filter(|name| fonts.font_data.contains_key(**name)).map(|name| (*name).to_owned());
        let list = known.chain(fallback.iter().cloned()).collect();
        fonts.families.insert(family, list);
    }
    fonts
}

/// Rend `false` si aucune police n'est disponible.
pub fn install(ctx: &egui::Context) -> bool {
    let fonts = fonts();
    if fonts.families.values().any(Vec::is_empty) {
        return false;
    }
    ctx.set_fonts(fonts);
    ctx.options_mut(|options| {
        options.theme_preference = egui::ThemePreference::Dark;
        options.zoom_with_keyboard = false;
        options.tessellation_options.prerasterized_discs = false;
    });
    true
}

/// Applique le style et la couleur d'accent.
pub fn apply(ctx: &egui::Context, theme: &Theme) {
    ctx.set_visuals(egui::Visuals::dark());
    ctx.global_style_mut(|style| {
        use egui::TextStyle::{Body, Button, Heading, Monospace, Small};
        style.text_styles =
            [(Small, font(11.0)), (Body, font(14.0)), (Button, font(13.0)), (Heading, bold(16.0)), (Monospace, mono(12.5))].into();
        style.animation_time = 0.0;
        style.scroll_animation = egui::style::ScrollAnimation::none();
        style.spacing.item_spacing = Vec2::ZERO;
        style.spacing.button_padding = vec2(11.0, 6.0);
        style.spacing.scroll = egui::style::ScrollStyle::floating();
        style.interaction.tooltip_delay = 0.5;

        let visuals = &mut style.visuals;
        // Un seul rendu par caractère au lieu de quatre décalages : texte plus net, atlas plus petit.
        visuals.text_options.subpixel_binning = false;
        visuals.panel_fill = BG;
        visuals.window_fill = MENU;
        visuals.window_stroke = Stroke::new(1.0, LINE_STRONG);
        visuals.extreme_bg_color = white(9);
        visuals.selection.bg_fill = alpha(theme.accent, 0.25);
        visuals.selection.stroke = Stroke::new(1.0, theme.accent);
        visuals.hyperlink_color = theme.accent;
        visuals.menu_corner_radius = CornerRadius::same(12);
        let widgets = &mut visuals.widgets;
        for (widget, fill, line, text) in [
            (&mut widgets.noninteractive, Color32::TRANSPARENT, LINE, SOFT),
            (&mut widgets.inactive, white(9), LINE_STRONG, SOFT),
            (&mut widgets.hovered, white(15), LINE_STRONG, TEXT),
            (&mut widgets.active, white(20), alpha(theme.accent, 0.4), TEXT),
            (&mut widgets.open, white(15), alpha(theme.accent, 0.4), TEXT),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::new(1.0, line);
            widget.fg_stroke = Stroke::new(1.0, text);
            widget.corner_radius = CornerRadius::same(9);
            widget.expansion = 0.0;
        }
    });
}
