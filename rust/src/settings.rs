//! Fenêtre Paramètres.

use crate::app::Notify;
use crate::draw;
use crate::theme::{self, THEMES, alpha};
use allium_core::store::Settings;
use allium_core::updater::{self, Update};
use egui::{Align, Align2, Color32, Frame, Key, Layout, Margin, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, vec2};

pub enum Outcome {
    Close,
    Save(Settings),
}

pub struct Dialog {
    pub form: Settings,
    show_key: bool,
    checking: bool,
    installing: bool,
    update: Option<Update>,
    note: Option<(String, bool)>,
}

impl Dialog {
    pub fn new(settings: &Settings) -> Self {
        Self { form: settings.clone(), show_key: false, checking: false, installing: false, update: None, note: None }
    }

    pub fn checked(&mut self, result: Result<Update, String>) {
        self.checking = false;
        match result {
            Ok(update) if update.available => self.update = Some(update),
            Ok(_) => self.note = Some((format!("Allium est à jour (version {}).", updater::VERSION), true)),
            Err(err) => self.note = Some((err, false)),
        }
    }

    pub fn downloaded(&mut self, result: Result<(), String>) {
        self.installing = false;
        self.note = Some(match result {
            Ok(()) => ("Téléchargement terminé. L'installateur démarre et Allium va se fermer.".into(), true),
            Err(err) => (err, false),
        });
    }

    pub fn show(&mut self, ctx: &egui::Context, models: &[String], notify: &Notify) -> Option<Outcome> {
        let theme = theme::find(&self.form.theme);
        let mut outcome = None;
        let frame = Frame::NONE.fill(theme::DIALOG).stroke(Stroke::new(1.0, theme::LINE_STRONG)).corner_radius(16).inner_margin(20);
        let modal = egui::Modal::new(egui::Id::unique("settings")).frame(frame).backdrop_color(Color32::from_rgba_unmultiplied(4, 6, 8, 158));
        let height = ctx.content_rect().height() - 110.0;
        let response = modal.show(ctx, |ui| {
            ui.set_width(400.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Paramètres").font(theme::bold(16.0)).color(theme::TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, "Fermer", false, true) {
                        outcome = Some(Outcome::Close);
                    }
                });
            });
            ui.add_space(14.0);
            ScrollArea::vertical().max_height(height).min_scrolled_height(height).show(ui, |ui| self.fields(ui, theme, models, notify, &mut outcome));
        });
        if outcome.is_none() && response.should_close() {
            outcome = Some(Outcome::Close);
        }
        outcome
    }

    fn fields(&mut self, ui: &mut Ui, theme: &theme::Theme, models: &[String], notify: &Notify, outcome: &mut Option<Outcome>) {
        caption(ui, "Couleur de l'application");
        let width = (ui.available_width() - 12.0) / 3.0;
        for line in THEMES.chunks(3) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for theme in line {
                    let (rect, response) = ui.allocate_exact_size(vec2(width, 36.0), Sense::click());
                    let active = self.form.theme == theme.id;
                    let (fill, stroke) = match (active, response.hovered()) {
                        (true, _) => (alpha(theme.accent, 0.12), theme.accent),
                        (false, true) => (theme::white(15), theme::LINE_STRONG),
                        (false, false) => (theme::white(8), theme::LINE_STRONG),
                    };
                    draw::boxed(ui.painter(), rect, 9, fill, stroke);
                    ui.painter().circle_filled(rect.left_center() + vec2(16.0, 0.0), 6.0, theme.accent);
                    let color = if active { theme::TEXT } else { theme::SOFT };
                    draw::text(ui.painter(), rect.left_center() + vec2(29.0, 0.0), Align2::LEFT_CENTER, theme.label, theme::font(12.5), color);
                    if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.form.theme = theme.id.into();
                    }
                }
            });
            ui.add_space(6.0);
        }

        ui.add_space(8.0);
        caption(ui, "Adresse du serveur");
        ui.add(field(&mut self.form.base_url, "http://192.168.1.10:8080/v1").desired_width(f32::INFINITY));

        ui.add_space(14.0);
        caption(ui, "Clé API");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let width = ui.available_width() - if self.show_key { 78.0 } else { 53.0 };
            ui.add(field(&mut self.form.api_key, "Colle ta clé ici").password(!self.show_key).desired_width(width));
            if button(ui, if self.show_key { "Masquer" } else { "Voir" }, false, true) {
                self.show_key = !self.show_key;
            }
        });

        ui.add_space(14.0);
        caption(ui, "Modèle par défaut");
        egui::ComboBox::from_id_salt("model").width(ui.available_width()).selected_text(self.form.model.clone()).show_ui(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let current = self.form.model.clone();
            let others = models.iter().filter(|model| **model != current);
            for model in std::iter::once(&current).chain(others).filter(|model| !model.is_empty()) {
                ui.selectable_value(&mut self.form.model, model.clone(), model);
            }
        });

        ui.add_space(14.0);
        caption(ui, "Mise à jour");
        Frame::NONE.fill(theme::white(8)).stroke(Stroke::new(1.0, theme::LINE_STRONG)).corner_radius(9).inner_margin(Margin::symmetric(10, 7)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Version {}", updater::VERSION)).size(12.5));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, if self.checking { "Vérification…" } else { "Vérifier" }, false, !self.checking) {
                        self.checking = true;
                        self.update = None;
                        self.note = None;
                        notify.check_update();
                    }
                });
            });
        });
        if let Some((note, good)) = &self.note {
            ui.add_space(8.0);
            ui.label(RichText::new(note).size(11.5).color(if *good { theme.accent } else { theme::DANGER_SOFT }));
        }
        if let Some(update) = &self.update {
            ui.add_space(8.0);
            let label = if self.installing { "Téléchargement…".into() } else { format!("Mettre à jour vers {}", update.latest) };
            if button(ui, &label, true, !self.installing) {
                self.installing = true;
                self.note = None;
                notify.download_update(update.asset_url.clone());
            }
        }

        ui.add_space(14.0);
        let note = "Le serveur, la clé et l'historique restent sur cet ordinateur. Les réglages sont dans \
                    %APPDATA%\\Allium, hors du dossier du projet.";
        ui.label(RichText::new(note).size(11.5).color(theme::DIM));

        ui.add_space(18.0);
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 32.0), Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if button(ui, "Enregistrer", true, true) || ui.input(|input| input.modifiers.command && input.key_pressed(Key::Enter)) {
                *outcome = Some(Outcome::Save(self.form.clone()));
            }
            if button(ui, "Annuler", false, true) {
                *outcome = Some(Outcome::Close);
            }
        });
    }
}

fn caption(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(12.0).color(theme::MUTED));
    ui.add_space(6.0);
}

fn field<'a>(text: &'a mut String, hint: &str) -> TextEdit<'a> {
    TextEdit::singleline(text)
        .margin(Margin::symmetric(11, 9))
        .font(theme::font(13.0))
        .text_color(theme::TEXT)
        .hint_text(RichText::new(hint).color(theme::DIM))
}

fn button(ui: &mut Ui, label: &str, primary: bool, enabled: bool) -> bool {
    let button = if primary {
        let text = RichText::new(label).font(theme::bold(13.0)).color(Color32::from_rgb(8, 16, 14));
        egui::Button::new(text).fill(ui.visuals().hyperlink_color).stroke(Stroke::NONE)
    } else {
        egui::Button::new(RichText::new(label).size(12.5))
    };
    ui.add_enabled(enabled, button.corner_radius(9)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}
