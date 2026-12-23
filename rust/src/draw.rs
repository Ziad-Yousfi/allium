//! Petites briques graphiques partagées.

use crate::theme::{self, Theme, alpha};
use egui::epaint::{PathShape, RectShape};
use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Galley, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui,
    Vec2, pos2, vec2,
};
use std::hash::Hash;
use std::sync::Arc;

/// Zone cliquable placée à la main.
pub fn click(ui: &Ui, rect: Rect, id: impl Hash + std::fmt::Debug) -> Response {
    ui.interact(rect, ui.scope_id().with(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand)
}

/// Texte sur une ligne, coupé par « … » s'il dépasse.
pub fn elided(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = TextWrapping::truncate_at_width(width.max(1.0));
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

pub fn text(painter: &Painter, pos: Pos2, align: Align2, text: impl ToString, font: FontId, color: Color32) -> Rect {
    painter.text(pos, align, text, font, color)
}

pub fn boxed(painter: &Painter, rect: Rect, radius: impl Into<CornerRadius>, fill: Color32, line: Color32) {
    painter.add(RectShape::new(rect, radius, fill, Stroke::new(1.0, line), StrokeKind::Inside));
}

/// Bouton plein aux couleurs du thème.
pub fn primary(ui: &Ui, rect: Rect, id: impl Hash + std::fmt::Debug, theme: &Theme, enabled: bool) -> Response {
    let response = click(ui, rect, id);
    let fill = match (enabled, response.hovered()) {
        (false, _) => theme::white(15),
        (true, true) => theme.light,
        (true, false) => theme.accent.lerp_to_gamma(theme.light, 0.35),
    };
    ui.painter().rect_filled(rect, 10, fill);
    response
}

/// Bouton discret : un texte, un fond au survol.
pub fn ghost(ui: &Ui, right_center: Pos2, id: impl Hash + std::fmt::Debug, label: &str, color: Color32) -> Response {
    let galley = ui.fonts_mut(|fonts| fonts.layout_no_wrap(label.to_owned(), theme::font(11.5), color));
    let rect = Align2::RIGHT_CENTER.anchor_size(right_center, galley.size() + vec2(14.0, 6.0));
    let response = click(ui, rect, id);
    if response.hovered() {
        ui.painter().rect_filled(rect, 7, theme::white(15));
    }
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    response
}

pub enum Icon {
    Plus,
    Search,
    Left,
    Right,
    Down,
    Up,
    Trash,
    Sliders,
    Check,
    Cross,
}

/// Icônes au trait, dans une grille de 24 × 24 comme les SVG d'origine.
pub fn icon(painter: &Painter, center: Pos2, size: f32, icon: Icon, color: Color32) {
    let scale = size / 24.0;
    let at = |x: f32, y: f32| center + vec2(x - 12.0, y - 12.0) * scale;
    let stroke = Stroke::new((2.2 * scale).max(1.2), color);
    let line = |points: &[(f32, f32)]| {
        painter.add(PathShape::line(points.iter().map(|&(x, y)| at(x, y)).collect(), stroke));
    };
    match icon {
        Icon::Plus => {
            line(&[(12.0, 5.0), (12.0, 19.0)]);
            line(&[(5.0, 12.0), (19.0, 12.0)]);
        }
        Icon::Search => {
            painter.circle_stroke(at(11.0, 11.0), 7.0 * scale, stroke);
            line(&[(20.0, 20.0), (16.5, 16.5)]);
        }
        Icon::Left => line(&[(15.0, 6.0), (9.0, 12.0), (15.0, 18.0)]),
        Icon::Right => line(&[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)]),
        Icon::Down => line(&[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)]),
        Icon::Up => {
            line(&[(12.0, 19.0), (12.0, 5.0)]);
            line(&[(5.0, 12.0), (12.0, 5.0), (19.0, 12.0)]);
        }
        Icon::Trash => {
            line(&[(4.0, 7.0), (20.0, 7.0)]);
            line(&[(9.0, 7.0), (9.0, 5.0), (15.0, 5.0), (15.0, 7.0)]);
            line(&[(6.0, 7.0), (7.0, 20.0), (17.0, 20.0), (18.0, 7.0)]);
        }
        Icon::Sliders => {
            for (y, x) in [(6.0, 15.0), (12.0, 8.0), (18.0, 13.0)] {
                line(&[(3.0, y), (21.0, y)]);
                painter.circle_filled(at(x, y), 3.2 * scale, color);
            }
        }
        Icon::Check => line(&[(20.0, 6.0), (9.0, 17.0), (4.0, 12.0)]),
        Icon::Cross => {
            line(&[(7.0, 7.0), (17.0, 17.0)]);
            line(&[(17.0, 7.0), (7.0, 17.0)]);
        }
    }
}

/// Feuille du logo : un carré aux coins opposés très arrondis, tourné.
fn leaf(painter: &Painter, center: Pos2, size: f32, degrees: f32, color: Color32) {
    let half = size / 2.0;
    let turn = egui::emath::Rot2::from_angle(degrees.to_radians());
    let mut points = Vec::with_capacity(28);
    // (coin, rayon, angle de départ) dans le sens des aiguilles d'une montre.
    for (x, y, radius, from) in
        [(-1.0, -1.0, 0.7, 180.0_f32), (1.0, -1.0, 0.1, 270.0), (1.0, 1.0, 0.7, 0.0), (-1.0, 1.0, 0.1, 90.0)]
    {
        let radius = radius * size;
        let corner = vec2(x * (half - radius), y * (half - radius));
        for step in 0..=6 {
            let angle = (from + 15.0 * step as f32).to_radians();
            points.push(center + turn * (corner + Vec2::angled(angle) * radius));
        }
    }
    painter.add(PathShape::convex_polygon(points, color, Stroke::NONE));
}

/// Logo Allium dans sa case arrondie.
pub fn mark(painter: &Painter, rect: Rect, theme: &Theme) {
    let size = rect.width();
    boxed(painter, rect, (size * 0.3) as u8, alpha(theme.accent, 0.12), alpha(theme.accent, 0.22));
    let unit = if size > 40.0 { 22.0 } else { size * 0.56 };
    let color = theme.accent.lerp_to_gamma(theme.accent2, 0.5);
    leaf(painter, rect.center() + vec2(-0.16, -0.17) * unit, unit * 0.66, -18.0, color);
    leaf(painter, rect.center() + vec2(0.18, 0.2) * unit, unit * 0.6, 162.0, alpha(color, 0.75));
}

/// Pastille d'état avec son halo.
pub fn dot(painter: &Painter, center: Pos2, theme: &Theme, online: bool) {
    if online {
        painter.circle_filled(center, 6.5, alpha(theme.accent, 0.12));
    }
    painter.circle_filled(center, 3.5, if online { theme.accent } else { theme::DIM });
}

/// Lueur douce en haut de la zone de discussion.
pub fn glow(painter: &Painter, rect: Rect, theme: &Theme) {
    let center = pos2(rect.left() + rect.width() * 0.72, rect.top() - 90.0);
    let radius = vec2(620.0, 360.0);
    let mut mesh = egui::Mesh::default();
    let rings = [(0.0, 0.075), (0.35, 0.05), (0.7, 0.016), (1.0, 0.0)];
    const STEPS: u32 = 32;
    for (ring, (distance, opacity)) in rings.into_iter().enumerate() {
        for step in 0..STEPS {
            let angle = step as f32 / STEPS as f32 * std::f32::consts::TAU;
            mesh.colored_vertex(center + Vec2::angled(angle) * radius * distance, alpha(theme.accent2, opacity));
            if ring > 0 {
                let (outer, inner) = (ring as u32 * STEPS, (ring as u32 - 1) * STEPS);
                let next = (step + 1) % STEPS;
                mesh.add_triangle(inner + step, outer + step, outer + next);
                mesh.add_triangle(inner + step, outer + next, inner + next);
            }
        }
    }
    painter.add(mesh);
}
