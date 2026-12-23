//! Barre latérale : recherche et conversations groupées par date.

use crate::app::App;
use crate::draw::{self, Icon, click};
use crate::theme::{self, alpha};
use allium_core::db::NEW_CHAT;
use chrono::{Datelike, Local, TimeZone};
use egui::{Align2, Color32, Rect, ScrollArea, Sense, TextEdit, Ui, pos2, vec2};

const ROW: f32 = 50.0;
const LABEL: f32 = 28.0;

pub enum Action {
    New,
    Toggle,
    Settings,
    Open(i64),
    Delete(i64),
}

#[derive(Default)]
pub struct Sidebar {
    query: String,
    confirm: Option<i64>,
}

/// Une ligne de la liste : titre de groupe ou conversation (indice).
enum Line {
    Group(&'static str),
    Chat(usize),
}

pub fn time_ago(seconds: Option<i64>, now: i64) -> String {
    let Some(at) = seconds else { return String::new() };
    let minutes = (now - at + 30).div_euclid(60);
    let hours = (minutes + 30) / 60;
    let days = (hours + 12) / 24;
    if minutes < 1 {
        "à l'instant".into()
    } else if minutes < 60 {
        format!("il y a {minutes} min")
    } else if hours < 24 {
        format!("il y a {hours} h")
    } else if days <= 1 {
        "hier".into()
    } else if days < 7 {
        format!("il y a {days} j")
    } else {
        const MONTHS: [&str; 12] =
            ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
        Local.timestamp_opt(at, 0).single().map_or(String::new(), |date| format!("{:02} {}", date.day(), MONTHS[date.month0() as usize]))
    }
}

fn start_of_today() -> i64 {
    let midnight = Local::now().date_naive().and_time(chrono::NaiveTime::MIN);
    Local.from_local_datetime(&midnight).earliest().map_or(0, |date| date.timestamp())
}

impl Sidebar {
    pub fn show(&mut self, ui: &mut Ui, app: &App) -> Option<Action> {
        let mut action = None;
        let theme = app.theme();
        let area = ui.max_rect();
        let painter = ui.painter().clone();
        painter.vline(area.right() - 0.5, area.y_range(), egui::Stroke::new(1.0, theme::LINE));
        if app.settings.sidebar_collapsed {
            return self.rail(ui, app);
        }

        // Marque
        let mark = Rect::from_min_size(area.min + vec2(18.0, 18.0), vec2(32.0, 32.0));
        draw::mark(&painter, mark, theme);
        draw::text(&painter, pos2(mark.right() + 10.0, mark.top() + 10.0), Align2::LEFT_CENTER, "Allium", theme::bold(15.0), theme::TEXT);
        draw::text(&painter, pos2(mark.right() + 10.0, mark.top() + 26.0), Align2::LEFT_CENTER, "CHAT LOCAL", theme::font(10.5), theme::DIM);
        let toggle = Rect::from_center_size(pos2(area.right() - 30.0, mark.center().y), vec2(24.0, 24.0));
        let status = Rect::from_center_size(pos2(toggle.left() - 14.0, mark.center().y), vec2(16.0, 16.0));
        draw::dot(&painter, status.center(), theme, app.online);
        ui.interact(status, ui.scope_id().with("status"), Sense::hover())
            .on_hover_text(if app.online { "Serveur joignable" } else { "Serveur hors ligne" });
        if collapse(ui, toggle, Icon::Left).on_hover_text("Réduire l'historique").clicked() {
            action = Some(Action::Toggle);
        }

        // Nouveau chat
        let left = area.left() + 12.0;
        let width = area.width() - 25.0;
        let new = Rect::from_min_size(pos2(left, area.top() + 68.0), vec2(width, 40.0));
        if draw::primary(ui, new, "new", theme, true).clicked() {
            action = Some(Action::New);
        }
        let label = ui.fonts_mut(|fonts| fonts.layout_no_wrap(NEW_CHAT.into(), theme::bold(13.5), theme.ink));
        let start = new.center().x - (label.size().x + 23.0) / 2.0;
        draw::icon(&painter, pos2(start + 7.5, new.center().y), 15.0, Icon::Plus, theme.ink);
        painter.galley(pos2(start + 23.0, new.center().y - label.size().y / 2.0), label, theme.ink);

        // Recherche
        let search = Rect::from_min_size(pos2(left, new.bottom() + 12.0), vec2(width, 34.0));
        let id = ui.scope_id().with("search");
        let focused = ui.memory(|memory| memory.has_focus(id));
        draw::boxed(&painter, search, 10, theme::white(9), if focused { alpha(theme.accent, 0.35) } else { theme::LINE });
        draw::icon(&painter, pos2(search.left() + 17.0, search.center().y), 14.0, Icon::Search, theme::DIM);
        let field = Rect::from_min_max(search.min + vec2(31.0, 7.0), search.max - vec2(28.0, 7.0));
        ui.put(
            field,
            TextEdit::singleline(&mut self.query)
                .id(id)
                .frame(egui::Frame::NONE)
                .margin(0)
                .align(Align2::LEFT_CENTER)
                .min_size(field.size())
                .font(theme::font(13.0))
                .text_color(theme::TEXT)
                .desired_width(field.width())
                .hint_text(egui::RichText::new("Rechercher…").color(theme::DIM)),
        );
        if !self.query.is_empty() {
            let clear = Rect::from_center_size(pos2(search.right() - 15.0, search.center().y), vec2(20.0, 20.0));
            if click(ui, clear, "clear").on_hover_text("Effacer").clicked() {
                self.query.clear();
            }
            draw::icon(&painter, clear.center(), 14.0, Icon::Cross, theme::MUTED);
        }

        // Pied
        let foot = Rect::from_min_max(pos2(area.left(), area.bottom() - 44.0), pos2(area.right() - 1.0, area.bottom()));
        let response = click(ui, foot, "settings");
        if response.hovered() {
            painter.rect_filled(foot, 0, theme::white(8));
        }
        painter.hline(foot.x_range(), foot.top(), egui::Stroke::new(1.0, theme::LINE));
        let color = if response.hovered() { theme::TEXT } else { theme::MUTED };
        draw::icon(&painter, pos2(foot.left() + 29.0, foot.center().y), 16.0, Icon::Sliders, color);
        draw::text(&painter, pos2(foot.left() + 45.0, foot.center().y), Align2::LEFT_CENTER, "Paramètres", theme::font(13.0), color);
        if response.clicked() {
            action = Some(Action::Settings);
        }

        let list = Rect::from_min_max(pos2(left - 4.0, search.bottom() + 6.0), pos2(area.right() - 9.0, foot.top()));
        self.list(ui, list, app).or(action)
    }

    /// Barre réduite : seulement des icônes.
    fn rail(&mut self, ui: &mut Ui, app: &App) -> Option<Action> {
        let theme = app.theme();
        let area = ui.max_rect();
        let x = area.center().x;
        let painter = ui.painter().clone();
        draw::mark(&painter, Rect::from_center_size(pos2(x, area.top() + 32.0), vec2(32.0, 32.0)), theme);
        let mut action = None;
        let toggle = Rect::from_center_size(pos2(x, area.top() + 68.0), vec2(24.0, 24.0));
        if collapse(ui, toggle, Icon::Right).on_hover_text("Afficher l'historique").clicked() {
            action = Some(Action::Toggle);
        }
        let new = Rect::from_center_size(pos2(x, area.top() + 114.0), vec2(40.0, 40.0));
        if draw::primary(ui, new, "new", theme, true).on_hover_text(NEW_CHAT).clicked() {
            action = Some(Action::New);
        }
        draw::icon(&painter, new.center(), 16.0, Icon::Plus, theme.ink);
        let foot = Rect::from_min_max(pos2(area.left(), area.bottom() - 44.0), pos2(area.right() - 1.0, area.bottom()));
        painter.hline(foot.x_range(), foot.top(), egui::Stroke::new(1.0, theme::LINE));
        let response = click(ui, foot, "settings").on_hover_text("Paramètres");
        draw::icon(&painter, foot.center(), 16.0, Icon::Sliders, if response.hovered() { theme::TEXT } else { theme::MUTED });
        if response.clicked() {
            action = Some(Action::Settings);
        }
        action
    }

    fn lines(&self, app: &App) -> Vec<Line> {
        let term = self.query.trim().to_lowercase();
        let today = start_of_today();
        let group = |updated: Option<i64>| match updated {
            Some(at) if at < today - 6 * 86400 => 2,
            Some(at) if at < today => 1,
            _ => 0,
        };
        let found: Vec<(usize, usize)> = app
            .chats
            .iter()
            .enumerate()
            .filter(|(_, chat)| term.is_empty() || chat.title.to_lowercase().contains(&term))
            .map(|(index, chat)| (group(chat.updated), index))
            .collect();
        let mut lines = Vec::with_capacity(found.len() + 3);
        for (wanted, label) in ["AUJOURD'HUI", "7 DERNIERS JOURS", "PLUS ANCIEN"].into_iter().enumerate() {
            let mut items = found.iter().filter(|(group, _)| *group == wanted).peekable();
            if items.peek().is_some() {
                lines.push(Line::Group(label));
                lines.extend(items.map(|(_, index)| Line::Chat(*index)));
            }
        }
        lines
    }

    fn list(&mut self, ui: &mut Ui, rect: Rect, app: &App) -> Option<Action> {
        let lines = self.lines(app);
        if lines.is_empty() {
            let text = if self.query.is_empty() { "Aucune conversation" } else { "Aucun résultat" };
            draw::text(ui.painter(), rect.center_top() + vec2(0.0, 34.0), Align2::CENTER_CENTER, text, theme::font(13.0), theme::DIM);
            return None;
        }
        let mut action = None;
        let now = chrono::Utc::now().timestamp();
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ScrollArea::vertical().id_salt("chats").auto_shrink(false).show_viewport(ui, |ui, viewport| {
                let origin = ui.max_rect().min;
                let width = rect.width();
                let mut y = 0.0;
                for line in lines {
                    let height = if matches!(line, Line::Group(_)) { LABEL } else { ROW };
                    // Seules les lignes visibles sont mises en page.
                    if y + height >= viewport.top() && y <= viewport.bottom() {
                        let row = Rect::from_min_size(origin + vec2(0.0, y), vec2(width, height));
                        match line {
                            Line::Group(label) => {
                                draw::text(ui.painter(), row.left_center() + vec2(12.0, 2.0), Align2::LEFT_CENTER, label, theme::font(10.5), theme::DIM);
                            }
                            Line::Chat(index) => action = self.row(ui, row.shrink2(vec2(4.0, 1.0)), app, index, now).or(action.take()),
                        }
                    }
                    y += height;
                }
                ui.allocate_space(vec2(width, y + 8.0));
            });
        });
        action
    }

    fn row(&mut self, ui: &Ui, rect: Rect, app: &App, index: usize, now: i64) -> Option<Action> {
        let chat = &app.chats[index];
        let theme = app.theme();
        let painter = ui.painter();
        let active = app.active == Some(chat.id);
        let response = click(ui, rect, ("chat", chat.id));
        // Le survol reste vrai quand la souris passe sur le bouton de la ligne.
        let hovered = ui.rect_contains_pointer(rect);
        if active {
            draw::boxed(painter, rect, 10, alpha(theme.accent, 0.08), alpha(theme.accent, 0.22));
            let bar = Rect::from_min_max(rect.min + vec2(0.0, 11.0), pos2(rect.left() + 2.0, rect.bottom() - 11.0));
            painter.rect_filled(bar, 1, theme.accent);
        } else if hovered {
            painter.rect_filled(rect, 10, theme::white(10));
        }

        let mut action = response.clicked().then_some(Action::Open(chat.id));
        let mut right = rect.right() - 9.0;
        if self.confirm == Some(chat.id) {
            for (label, fill, color, yes) in
                [("Non", theme::white(18), theme::SOFT, false), ("Supprimer", alpha(theme::DANGER, 0.16), theme::DANGER_SOFT, true)]
            {
                let galley = ui.fonts_mut(|fonts| fonts.layout_no_wrap(label.into(), theme::font(11.0), color));
                let button = Align2::RIGHT_CENTER.anchor_size(pos2(right, rect.center().y), galley.size() + vec2(14.0, 8.0));
                right = button.left() - 4.0;
                painter.rect_filled(button, 7, fill);
                painter.galley(button.center() - galley.size() / 2.0, galley, color);
                if click(ui, button, (label, chat.id)).clicked() {
                    self.confirm = None;
                    action = yes.then_some(Action::Delete(chat.id));
                }
            }
        } else if hovered {
            let button = Align2::RIGHT_CENTER.anchor_size(pos2(right + 2.0, rect.center().y), vec2(24.0, 24.0));
            right = button.left() - 4.0;
            let delete = click(ui, button, ("delete", chat.id)).on_hover_text("Supprimer la conversation");
            if delete.hovered() {
                painter.rect_filled(button, 7, alpha(theme::DANGER, 0.1));
            }
            draw::icon(painter, button.center(), 14.0, Icon::Trash, if delete.hovered() { theme::DANGER } else { theme::MUTED });
            if delete.clicked() {
                self.confirm = Some(chat.id);
                action = None;
            }
        }
        if app.busy_chat() == Some(chat.id) {
            let phase = (ui.input(|input| input.time) * std::f64::consts::TAU / 1.2).sin() as f32;
            painter.circle_filled(pos2(right - 4.0, rect.center().y), 3.5, alpha(theme.accent, 0.68 + 0.32 * phase));
            right -= 14.0;
        }

        let left = rect.left() + 9.0;
        let width = right - left;
        let color = if active { theme::TEXT } else { theme::SOFT };
        let title = if chat.title.is_empty() { NEW_CHAT } else { &chat.title };
        let galley = draw::elided(ui, title, theme::font(13.0), color, width);
        painter.galley(pos2(left, rect.top() + 15.5 - galley.size().y / 2.0), galley, Color32::WHITE);
        let under = format!("{}  ·  {}", chat.model, time_ago(chat.updated, now));
        let galley = draw::elided(ui, &under, theme::font(11.0), theme::DIM, width);
        painter.galley(pos2(left, rect.top() + 33.0 - galley.size().y / 2.0), galley, Color32::WHITE);
        action
    }
}

fn collapse(ui: &Ui, rect: Rect, icon: Icon) -> egui::Response {
    let response = click(ui, rect, "collapse");
    if response.hovered() {
        ui.painter().rect_filled(rect, 7, theme::white(15));
    }
    draw::icon(ui.painter(), rect.center(), 15.0, icon, if response.hovered() { theme::TEXT } else { theme::DIM });
    response
}

#[cfg(test)]
mod tests {
    use super::time_ago;

    #[test]
    fn ages() {
        let ago = |seconds: i64| time_ago(Some(1_000_000_000 - seconds), 1_000_000_000);
        assert_eq!(ago(10), "à l'instant");
        assert_eq!(ago(120), "il y a 2 min");
        assert_eq!(ago(3 * 3600), "il y a 3 h");
        assert_eq!(ago(26 * 3600), "hier");
        assert_eq!(ago(3 * 86400), "il y a 3 j");
        assert!(ago(40 * 86400).contains(' ') && !ago(40 * 86400).contains("il y a"));
        assert_eq!(time_ago(None, 0), "");
    }
}
