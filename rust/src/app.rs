//! État de l'application et zone de discussion.

use crate::draw::{self, Icon, click};
use crate::settings::{Dialog, Outcome};
use crate::sidebar::{Action, Sidebar};
use crate::theme::{self, Theme, alpha};
use crate::{markdown, platform};
use allium_core::api;
use allium_core::db::{Chat, Db, Message, NEW_CHAT};
use allium_core::net::Cancel;
use allium_core::store::{self, Settings};
use allium_core::updater::{self, Update};
use chrono::{Local, TimeZone};
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Align2, CentralPanel, Color32, CornerRadius, Event, Frame, Key, KeyboardShortcut, Label, Layout, Modifiers, Panel,
    Rect, RichText, ScrollArea, Stroke, TextEdit, Ui, UiBuilder, pos2, vec2,
};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

const COLUMN: f32 = 820.0;
const GAP: f32 = 20.0;
const SUGGESTIONS: [&str; 3] =
    ["Explique-moi ce que fait ce projet.", "Écris une fonction de tri en Rust.", "Résume l'historique de notre discussion."];

/// Messages des threads réseau vers la fenêtre.
enum Net {
    Models(Vec<String>),
    /// Morceau de réponse ; le numéro écarte les restes d'une génération supprimée.
    Piece(u64, String),
    Finished(u64, Result<String, String>),
    Checked(Result<Update, String>),
    Downloaded(Result<PathBuf, String>),
    Quit,
}

/// Lance un travail dans un thread court et réveille la fenêtre à chaque résultat.
#[derive(Clone)]
pub struct Notify {
    sender: Sender<Net>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Notify {
    fn send(&self, message: Net) {
        if self.sender.send(message).is_ok() {
            (self.wake)();
        }
    }

    fn spawn(&self, work: impl FnOnce(&Notify) + Send + 'static) {
        let notify = self.clone();
        // Petite pile : ces threads ne font que lire un flux.
        let _ = std::thread::Builder::new().stack_size(512 * 1024).spawn(move || work(&notify));
    }

    fn list_models(&self, settings: Settings) {
        self.spawn(move |notify| notify.send(Net::Models(api::models(&settings).unwrap_or_default())));
    }

    pub fn check_update(&self) {
        self.spawn(|notify| notify.send(Net::Checked(updater::check())));
    }

    pub fn download_update(&self, url: String) {
        self.spawn(move |notify| {
            let result = updater::download(&url);
            let ready = result.is_ok();
            notify.send(Net::Downloaded(result));
            if ready {
                // Laisse l'installateur démarrer, puis libère les fichiers.
                std::thread::sleep(Duration::from_millis(1200));
                notify.send(Net::Quit);
            }
        });
    }
}

/// Réponse en cours de génération.
struct Job {
    number: u64,
    chat: i64,
    question: i64,
    model: String,
    text: String,
    cancel: Cancel,
}

/// Message affiché, avec sa hauteur : on ne met en page que ce qui est visible.
struct Row {
    message: Message,
    height: f32,
    measured: bool,
}

impl From<Message> for Row {
    fn from(message: Message) -> Self {
        let lines: usize = message.content.lines().map(|line| 1 + line.chars().count() / 105).sum();
        Self { height: 40.0 + 23.0 * lines as f32, message, measured: false }
    }
}

pub struct App {
    db: Db,
    pub settings: Settings,
    models: Vec<String>,
    pub online: bool,
    pub chats: Vec<Chat>,
    pub active: Option<i64>,
    rows: Vec<Row>,
    job: Option<Job>,
    jobs: u64,
    draft: String,
    title: String,
    error: Option<String>,
    sidebar: Sidebar,
    dialog: Option<Dialog>,
    /// Thème actuellement appliqué au style d'egui.
    styled: &'static str,
    /// Images pendant lesquelles on reste calé en bas de la discussion.
    to_bottom: u8,
    /// Défilement corrigé à appliquer à la prochaine image.
    scroll_to: Option<f32>,
    copied: Option<(i64, f64)>,
    notify: Notify,
    inbox: Receiver<Net>,
    pub quit: bool,
}

impl App {
    pub fn new(db: Db, ctx: &egui::Context, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        let settings = store::load();
        let (sender, inbox) = channel();
        let notify = Notify { sender, wake };
        notify.list_models(settings.clone());
        let theme = theme::find(&settings.theme);
        theme::apply(ctx, theme);
        let mut app = Self {
            db,
            models: vec![settings.model.clone()],
            settings,
            online: false,
            chats: Vec::new(),
            active: None,
            rows: Vec::new(),
            job: None,
            jobs: 0,
            draft: String::new(),
            title: String::new(),
            error: None,
            sidebar: Sidebar::default(),
            dialog: None,
            styled: theme.id,
            to_bottom: 0,
            scroll_to: None,
            copied: None,
            notify,
            inbox,
            quit: false,
        };
        app.reload();
        match app.chats.first().map(|chat| chat.id) {
            Some(chat) => app.open(chat),
            None => app.new_chat(app.settings.model.clone()),
        }
        app
    }

    pub fn theme(&self) -> &'static Theme {
        theme::find(self.dialog.as_ref().map_or(&self.settings.theme, |dialog| &dialog.form.theme))
    }

    pub fn busy_chat(&self) -> Option<i64> {
        self.job.as_ref().map(|job| job.chat)
    }

    fn chat(&self) -> Option<&Chat> {
        self.chats.iter().find(|chat| Some(chat.id) == self.active)
    }

    fn model(&self) -> String {
        self.chat().map(|chat| &chat.model).filter(|model| !model.is_empty()).unwrap_or(&self.settings.model).clone()
    }

    /// Affiche une erreur de la base au lieu de l'ignorer.
    fn check<T>(&mut self, result: rusqlite::Result<T>) -> Option<T> {
        result.map_err(|err| self.error = Some(format!("Historique : {err}"))).ok()
    }

    fn reload(&mut self) {
        let chats = self.db.list_chats();
        if let Some(chats) = self.check(chats) {
            self.chats = chats;
        }
        if let Some(title) = self.chat().map(|chat| chat.title.clone()) {
            self.title = title;
        }
    }

    fn open(&mut self, chat: i64) {
        self.commit_title();
        let messages = self.db.messages(chat);
        let Some(messages) = self.check(messages) else { return };
        self.error = None;
        self.active = Some(chat);
        self.rows = messages.into_iter().map(Row::from).collect();
        self.title = self.chat().map(|chat| chat.title.clone()).unwrap_or_default();
        self.to_bottom = 4;
        self.scroll_to = None;
    }

    fn new_chat(&mut self, model: String) {
        self.commit_title();
        let created = self.db.create_chat(&model);
        if let Some(chat) = self.check(created) {
            self.reload();
            self.open(chat);
        }
    }

    fn delete(&mut self, chat: i64) {
        if self.busy_chat() == Some(chat)
            && let Some(job) = self.job.take()
        {
            job.cancel.cancel();
        }
        let deleted = self.db.delete_chat(chat);
        if self.check(deleted).is_none() {
            return;
        }
        let was_active = self.active == Some(chat);
        if was_active {
            self.active = None;
        }
        self.reload();
        if was_active {
            match self.chats.first().map(|chat| chat.id) {
                Some(next) => self.open(next),
                None => self.new_chat(self.settings.model.clone()),
            }
        }
    }

    fn commit_title(&mut self) {
        let Some(chat) = self.chat() else { return };
        let (id, old) = (chat.id, chat.title.clone());
        let clean = match self.title.trim() {
            "" => NEW_CHAT,
            title => title,
        }
        .to_owned();
        if clean != old {
            let renamed = self.db.rename_chat(id, &clean);
            if self.check(renamed).is_some()
                && let Some(chat) = self.chats.iter_mut().find(|chat| chat.id == id)
            {
                chat.title.clone_from(&clean);
            }
        }
        self.title = clean;
    }

    fn set_model(&mut self, model: String) {
        let Some(id) = self.active else { return };
        let saved = self.db.set_chat_model(id, &model);
        if self.check(saved).is_some()
            && let Some(chat) = self.chats.iter_mut().find(|chat| chat.id == id)
        {
            chat.model = model;
        }
    }

    fn send(&mut self, text: String) {
        let text = text.trim().to_owned();
        let Some(chat) = self.active else { return };
        if text.is_empty() || self.job.is_some() {
            return;
        }
        let model = self.model();
        self.commit_title();
        let saved = (|| {
            let question = self.db.insert_message(chat, true, text, None)?;
            self.db.touch_chat(chat, &model, &question.content)?;
            Ok((question, self.db.history_json(chat)?))
        })();
        let Some((question, history)) = self.check(saved) else { return };
        self.error = None;
        self.jobs += 1;
        let (number, cancel) = (self.jobs, Cancel::default());
        self.job = Some(Job {
            number,
            chat,
            question: question.id,
            model: model.clone(),
            text: String::new(),
            cancel: cancel.clone(),
        });
        self.rows.push(question.into());
        self.reload();
        self.to_bottom = 4;

        let settings = self.settings.clone();
        self.notify.spawn(move |notify| {
            let result = api::chat(&settings, &model, &history, &cancel, |piece| notify.send(Net::Piece(number, piece)));
            notify.send(Net::Finished(number, result));
        });
    }

    fn finish(&mut self, result: Result<String, String>) {
        let Some(job) = self.job.take() else { return };
        let active = self.active == Some(job.chat);
        match result {
            Ok(model) => {
                let saved = self.db.insert_message(job.chat, false, job.text, Some(model));
                if let Some(answer) = self.check(saved)
                    && active
                {
                    self.rows.push(answer.into());
                }
            }
            Err(err) => {
                // La question sans réponse sort de l'historique et revient dans la zone de saisie.
                let deleted = self.db.delete_message(job.question);
                self.check(deleted);
                if active && let Some(index) = self.rows.iter().position(|row| row.message.id == job.question) {
                    let question = self.rows.remove(index).message.content;
                    self.draft = if self.draft.trim().is_empty() { question } else { format!("{question}\n{}", self.draft) };
                }
                self.error = Some(err);
            }
        }
        self.reload();
    }

    /// Traite ce que les threads ont envoyé, même fenêtre réduite.
    pub fn pump(&mut self) {
        while let Ok(message) = self.inbox.try_recv() {
            match message {
                Net::Models(models) => {
                    self.online = !models.is_empty();
                    self.models = if self.online { models } else { vec![self.settings.model.clone()] };
                }
                Net::Piece(number, piece) => {
                    if let Some(job) = self.job.as_mut().filter(|job| job.number == number) {
                        job.text.push_str(&piece);
                    }
                }
                Net::Finished(number, result) => {
                    if self.job.as_ref().is_some_and(|job| job.number == number) {
                        self.finish(result);
                    }
                }
                Net::Checked(result) => {
                    if let Some(dialog) = &mut self.dialog {
                        dialog.checked(result);
                    }
                }
                Net::Downloaded(result) => {
                    let result = result.and_then(|path| {
                        platform::open(path.as_os_str()).then_some(()).ok_or_else(|| "l'installateur n'a pas pu démarrer".into())
                    });
                    match &mut self.dialog {
                        Some(dialog) => dialog.downloaded(result),
                        None => self.error = result.err(),
                    }
                }
                Net::Quit => self.quit = true,
            }
        }
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        self.pump();
        let theme = self.theme();
        if theme.id != self.styled {
            self.styled = theme.id;
            theme::apply(ui.ctx(), theme);
        }

        let width = if self.settings.sidebar_collapsed { 64.0 } else { 274.0 };
        let mut sidebar = std::mem::take(&mut self.sidebar);
        let action = Panel::left("sidebar")
            .exact_size(width)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(theme::SIDEBAR))
            .show(ui, |ui| sidebar.show(ui, self))
            .inner;
        self.sidebar = sidebar;

        draw::glow(&ui.painter().with_clip_rect(ui.available_rect_before_wrap()), ui.available_rect_before_wrap(), theme);
        Panel::top("top").exact_size(66.0).show_separator_line(false).frame(Frame::NONE).show(ui, |ui| self.topbar(ui, theme));
        Panel::bottom("composer")
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE)
            .show(ui, |ui| self.composer(ui, theme));
        CentralPanel::no_frame().show(ui, |ui| self.messages(ui, theme));

        match action {
            Some(Action::New) => self.new_chat(self.model()),
            Some(Action::Open(chat)) => {
                if self.active != Some(chat) {
                    self.open(chat);
                }
            }
            Some(Action::Delete(chat)) => self.delete(chat),
            Some(Action::Settings) => self.dialog = Some(Dialog::new(&self.settings)),
            Some(Action::Toggle) => {
                self.settings.sidebar_collapsed = !self.settings.sidebar_collapsed;
                self.save_settings();
            }
            None => {}
        }

        if let Some(mut dialog) = self.dialog.take() {
            match dialog.show(ui.ctx(), &self.models, &self.notify) {
                None => self.dialog = Some(dialog),
                Some(Outcome::Close) => ui.ctx().request_repaint(),
                Some(Outcome::Save(form)) => {
                    self.settings = form;
                    self.save_settings();
                    self.notify.list_models(self.settings.clone());
                    ui.ctx().request_repaint();
                }
            }
        }
        if self.job.is_some() {
            // Animations (points, curseur, pastille).
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
    }

    fn save_settings(&mut self) {
        if let Err(err) = store::save(&self.settings) {
            self.error = Some(format!("Réglages non enregistrés : {err}"));
        }
    }

    fn topbar(&mut self, ui: &mut Ui, theme: &'static Theme) {
        let area = ui.max_rect();
        let painter = ui.painter().clone();
        painter.hline(area.x_range(), area.bottom() - 0.5, Stroke::new(1.0, theme::LINE));

        // Modèle du chat
        let current = self.model();
        let label = if current.is_empty() { "Modèle" } else { &current };
        let galley = draw::elided(ui, label, theme::font(12.5), theme::SOFT, 200.0);
        let chip = Align2::RIGHT_CENTER.anchor_size(area.right_center() - vec2(22.0, 0.0), vec2(galley.size().x + 57.0, 34.0));
        let response = click(ui, chip, "model");
        let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
        let lit = open || response.hovered();
        draw::boxed(&painter, chip, 9, theme::white(if lit { 14 } else { 9 }), if lit { alpha(theme.accent, 0.35) } else { theme::LINE_STRONG });
        draw::dot(&painter, chip.left_center() + vec2(15.0, 0.0), theme, self.online);
        painter.galley(pos2(chip.left() + 27.0, chip.center().y - galley.size().y / 2.0), galley, Color32::WHITE);
        draw::icon(&painter, chip.right_center() - vec2(17.0, 0.0), 12.0, Icon::Down, theme::MUTED);
        let mut chosen = None;
        let frame = Frame::NONE.fill(theme::MENU).stroke(Stroke::new(1.0, theme::LINE_STRONG)).corner_radius(12).inner_margin(6);
        egui::Popup::menu(&response).align(egui::RectAlign::BOTTOM_END).gap(8.0).frame(frame).show(|ui| {
            ui.set_width(250.0);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new("MODÈLE DU CHAT").size(10.5).color(theme::DIM));
            });
            ui.add_space(6.0);
            for model in &self.models {
                let (rect, response) = ui.allocate_exact_size(vec2(250.0, 34.0), egui::Sense::click());
                let active = *model == current;
                if response.hovered() {
                    ui.painter().rect_filled(rect, 8, theme::white(13));
                }
                let color = if active { theme.accent } else { theme::SOFT };
                let galley = draw::elided(ui, model, theme::font(13.0), color, 205.0);
                ui.painter().galley(pos2(rect.left() + 10.0, rect.center().y - galley.size().y / 2.0), galley, color);
                if active {
                    draw::icon(ui.painter(), rect.right_center() - vec2(17.0, 0.0), 14.0, Icon::Check, color);
                }
                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    chosen = Some(model.clone());
                }
            }
        });
        if let Some(model) = chosen.filter(|model| *model != current) {
            self.set_model(model);
        }

        // Titre modifiable
        let field = Rect::from_min_max(area.min + vec2(16.0, 10.0), pos2(chip.left() - 16.0, area.top() + 38.0));
        let id = ui.scope_id().with("title");
        let focused = ui.memory(|memory| memory.has_focus(id));
        if focused || ui.rect_contains_pointer(field) {
            painter.rect_filled(field, 7, theme::white(if focused { 15 } else { 10 }));
        }
        let response = ui.put(
            field.shrink2(vec2(6.0, 3.0)),
            TextEdit::singleline(&mut self.title)
                .id(id)
                .frame(Frame::NONE)
                .margin(0)
                .font(theme::bold(16.0))
                .text_color(theme::TEXT)
                .desired_width(field.width() - 12.0)
                .hint_text(RichText::new(NEW_CHAT).color(theme::DIM)),
        );
        if response.lost_focus() {
            if ui.input(|input| input.key_pressed(Key::Escape))
                && let Some(title) = self.chat().map(|chat| chat.title.clone())
            {
                self.title = title;
            }
            self.commit_title();
        }
        let count = self.rows.len();
        let subtitle = format!("{count} message{}", if count > 1 { "s" } else { "" });
        draw::text(&painter, pos2(area.left() + 22.0, area.top() + 47.0), Align2::LEFT_CENTER, subtitle, theme::font(11.5), theme::DIM);
    }

    fn composer(&mut self, ui: &mut Ui, theme: &'static Theme) {
        let area = ui.available_rect_before_wrap();
        let width = (area.width() - 44.0).min(COLUMN);
        let left = area.center().x - width / 2.0;
        let mut top = area.top() + 6.0;
        let painter = ui.painter().clone();

        if let Some(error) = self.error.clone() {
            let color = Color32::from_rgb(0xff, 0xc2, 0xc2);
            let galley = ui.fonts_mut(|fonts| fonts.layout(error, theme::font(12.5), color, width - 100.0));
            let rect = Rect::from_min_size(pos2(left, top), vec2(width, galley.size().y + 20.0));
            draw::boxed(&painter, rect, 10, alpha(theme::DANGER, 0.08), alpha(theme::DANGER, 0.25));
            painter.galley(rect.min + vec2(14.0, 10.0), galley, color);
            if draw::ghost(ui, rect.right_center() - vec2(10.0, 0.0), "dismiss", "Fermer", color).clicked() {
                self.error = None;
            }
            top = rect.bottom() + 8.0;
        }

        let font = theme::font(14.0);
        let inner = width - 14.0 - 8.0 - 34.0 - 10.0;
        let text = if self.draft.is_empty() { " ".to_owned() } else { self.draft.clone() };
        let height = ui.fonts_mut(|fonts| fonts.layout(text, font.clone(), theme::TEXT, inner)).size().y;
        let shown = height.clamp(18.0, 204.0);
        let frame = Rect::from_min_size(pos2(left, top), vec2(width, (shown + 32.0).max(50.0)));
        let id = egui::Id::unique("draft");
        let focused = ui.memory(|memory| memory.has_focus(id));
        if focused {
            painter.rect_filled(frame.expand(3.0), 18, alpha(theme.accent, 0.07));
        }
        draw::boxed(&painter, frame, 15, theme::COMPOSER, if focused { alpha(theme.accent, 0.4) } else { theme::LINE_STRONG });

        let busy = self.busy_chat().is_some() && self.busy_chat() == self.active;
        let field = Rect::from_min_size(pos2(left + 14.0, frame.center().y - shown / 2.0), vec2(inner, shown));
        let mut child = ui.new_child(UiBuilder::new().id_salt("draft").max_rect(field));
        let response = ScrollArea::vertical()
            .max_height(shown)
            .auto_shrink(false)
            .show(&mut child, |ui| {
                ui.add(
                    TextEdit::multiline(&mut self.draft)
                        .id(id)
                        .frame(Frame::NONE)
                        .margin(0)
                        .font(font)
                        .text_color(theme::TEXT)
                        .desired_width(inner)
                        .desired_rows(1)
                        .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
                        .hint_text(RichText::new("Écris ton message…").color(theme::DIM)),
                )
            })
            .inner;
        // Cliquer n'importe où dans le cadre donne la main au texte.
        if ui.interact(Rect::from_min_max(frame.min, pos2(field.right(), frame.max.y)), ui.scope_id().with("frame"), egui::Sense::hover()).hovered()
            && ui.input(|input| input.pointer.primary_pressed())
        {
            response.request_focus();
        }
        let enter = response.has_focus() && ui.input(|input| input.key_pressed(Key::Enter) && !input.modifiers.shift);

        let round = Rect::from_min_size(frame.right_bottom() - vec2(42.0, 42.0), vec2(34.0, 34.0));
        if busy {
            draw::boxed(&painter, round, 10, alpha(theme::DANGER, 0.15), alpha(theme::DANGER, 0.3));
            painter.rect_filled(Rect::from_center_size(round.center(), vec2(9.0, 9.0)), 2, theme::DANGER_SOFT);
            if click(ui, round, "stop").on_hover_text("Arrêter la génération").clicked()
                && let Some(job) = &self.job
            {
                job.cancel.cancel();
            }
        } else {
            let ready = self.active.is_some() && self.job.is_none() && !self.draft.trim().is_empty();
            let response = draw::primary(ui, round, "send", theme, ready).on_hover_text("Envoyer (Entrée)");
            draw::icon(&painter, round.center(), 17.0, Icon::Up, if ready { theme.ink } else { theme::DIM });
            if ready && (response.clicked() || enter) {
                let draft = std::mem::take(&mut self.draft);
                self.send(draft);
            }
        }

        // Raccourci « / » : aller à la zone de saisie.
        let slash = ui.input(|input| input.events.iter().any(|event| matches!(event, Event::Text(text) if text == "/")));
        if slash && self.dialog.is_none() && ui.memory(|memory| memory.focused().is_none()) {
            response.request_focus();
        }

        let foot = frame.bottom() + 16.0;
        let status = match (busy, self.online) {
            (true, _) => "Génération en cours…",
            (false, true) => "Serveur prêt",
            (false, false) => "Serveur hors ligne",
        };
        draw::text(&painter, pos2(left + 6.0, foot), Align2::LEFT_CENTER, status, theme::font(11.0), theme::DIM);
        draw::text(
            &painter,
            pos2(left + width - 6.0, foot),
            Align2::RIGHT_CENTER,
            "Entrée envoyer  ·  Maj+Entrée nouvelle ligne",
            theme::font(11.0),
            theme::DIM,
        );
        ui.allocate_rect(Rect::from_min_max(area.min, pos2(area.right(), foot + 14.0)), egui::Sense::hover());
    }

    fn messages(&mut self, ui: &mut Ui, theme: &'static Theme) {
        let area = ui.max_rect();
        let busy = self.busy_chat().is_some() && self.busy_chat() == self.active;
        if self.rows.is_empty() && !busy {
            self.welcome(ui, theme);
            return;
        }
        let width = (area.width() - 44.0).min(COLUMN);
        let left = area.center().x - width / 2.0;
        let now = ui.input(|input| input.time);
        let mut rows = std::mem::take(&mut self.rows);
        // Une hauteur estimée trop courte ou trop longue au-dessus de l'écran décalerait
        // la lecture : l'écart est rattrapé sur le défilement.
        let mut shift = 0.0;

        let mut scroll = ScrollArea::vertical().id_salt(self.active).auto_shrink(false).stick_to_bottom(true);
        if let Some(offset) = self.scroll_to.take() {
            scroll = scroll.vertical_scroll_offset(offset);
        }
        let output = scroll.show_viewport(ui, |ui, viewport| {
            let origin = ui.max_rect().top();
            let place = |ui: &mut Ui, y: f32, salt: i64, add: &mut dyn FnMut(&mut Ui)| {
                let rect = Rect::from_min_size(pos2(left, origin + y), vec2(width, 0.0));
                let mut child = ui.new_child(UiBuilder::new().id_salt(("message", salt)).max_rect(rect).layout(Layout::top_down(Align::Min)));
                add(&mut child);
                child.min_rect().height().ceil()
            };
            let mut y = 24.0;
            for row in &mut rows {
                let seen = y + row.height > viewport.top() - 60.0 && y < viewport.bottom() + 60.0;
                if seen {
                    let message = &row.message;
                    let height = place(ui, y, message.id, &mut |ui| {
                        if message.user {
                            question(ui, message, theme);
                        } else {
                            let copied = self.copied.is_some_and(|(id, until)| id == message.id && now < until);
                            if answer(ui, &message.content, message.model.as_deref(), Some((message.id, copied)), theme) {
                                self.copied = Some((message.id, now + 1.4));
                                ui.ctx().request_repaint_after(Duration::from_millis(1450));
                            }
                        }
                    });
                    if (height - row.height).abs() > 0.5 && y < viewport.top() {
                        shift += height - row.height;
                    }
                    if !row.measured || height != row.height {
                        ui.ctx().request_repaint();
                    }
                    (row.height, row.measured) = (height, true);
                }
                y += row.height + GAP;
            }
            if busy && let Some(job) = &self.job {
                y += GAP + place(ui, y, -1, &mut |ui| {
                    if job.text.is_empty() {
                        thinking(ui, theme, now);
                    } else {
                        answer(ui, &job.text, Some(&job.model), None, theme);
                        let end = ui.min_rect().left_bottom() + vec2(39.0, 6.0);
                        if now.fract() < 0.5 {
                            ui.painter().rect_filled(Rect::from_min_size(end, vec2(16.0, 3.0)), 1, theme.accent);
                        }
                        ui.add_space(10.0);
                    }
                });
            }
            let (_, all) = ui.allocate_space(vec2(area.width(), y));
            if self.to_bottom > 0 {
                ui.scroll_to_rect(Rect::from_min_max(pos2(all.left(), all.bottom() - 1.0), all.max), Some(Align::BOTTOM));
            }
        });
        self.rows = rows;
        if self.to_bottom > 0 {
            self.to_bottom -= 1;
            ui.ctx().request_repaint();
        } else if shift != 0.0 {
            self.scroll_to = Some((output.state.unclamped_offset().y + shift).max(0.0));
            ui.ctx().request_repaint();
        }
    }

    fn welcome(&mut self, ui: &mut Ui, theme: &'static Theme) {
        let area = ui.max_rect();
        let painter = ui.painter().clone();
        let x = area.center().x;
        let top = area.top() + (area.height() * 0.14).clamp(20.0, 90.0);
        draw::mark(&painter, Rect::from_center_size(pos2(x, top + 27.0), vec2(54.0, 54.0)), theme);
        let title = if self.title == NEW_CHAT { "Comment je peux aider ?" } else { &self.title };
        let galley = draw::elided(ui, title, theme::bold(21.0), theme::TEXT, area.width() - 80.0);
        painter.galley(pos2(x - galley.size().x / 2.0, top + 72.0), galley, theme::TEXT);
        draw::text(&painter, pos2(x, top + 118.0), Align2::CENTER_CENTER, "Pose ta question, le modèle local y répond.", theme::font(13.5), theme::MUTED);

        let mut chosen = None;
        let sizes = SUGGESTIONS.map(|text| ui.fonts_mut(|fonts| fonts.layout_no_wrap(text.into(), theme::font(12.5), theme::SOFT)));
        let mut y = top + 146.0;
        for line in [0..2, 2..3] {
            let total: f32 = sizes[line.clone()].iter().map(|galley| galley.size().x + 26.0).sum::<f32>() + 8.0 * (line.len() - 1) as f32;
            let mut left = x - total / 2.0;
            for index in line {
                let galley = sizes[index].clone();
                let rect = Rect::from_min_size(pos2(left, y), vec2(galley.size().x + 26.0, 36.0));
                left = rect.right() + 8.0;
                let response = click(ui, rect, ("suggestion", index));
                let (fill, stroke) = if response.hovered() {
                    (alpha(theme.accent, 0.07), alpha(theme.accent, 0.3))
                } else {
                    (theme::white(8), theme::LINE)
                };
                draw::boxed(&painter, rect, 10, fill, stroke);
                painter.galley(rect.center() - galley.size() / 2.0, galley, theme::SOFT);
                if response.clicked() {
                    chosen = Some(SUGGESTIONS[index].to_owned());
                }
            }
            y += 44.0;
        }
        if let Some(text) = chosen {
            self.send(text);
        }
    }
}

fn question(ui: &mut Ui, message: &Message, theme: &'static Theme) {
    let area = ui.max_rect();
    let mut job = LayoutJob::default();
    let format = TextFormat {
        font_id: theme::font(14.5),
        line_height: Some(23.0),
        color: Color32::from_rgb(0xf1, 0xfb, 0xf5),
        ..Default::default()
    };
    job.append(&message.content, 0.0, format);
    job.wrap.max_width = area.width() * 0.78 - 30.0;
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let size = galley.size().ceil();
    let bubble = vec2(size.x.max(40.0) + 30.0, size.y + 36.0);
    let rect = Rect::from_min_size(pos2(area.right() - bubble.x, area.top()), bubble);
    let radius = CornerRadius { nw: 16, ne: 16, se: 5, sw: 16 };
    draw::boxed(ui.painter(), rect, radius, alpha(theme.accent, 0.12), alpha(theme.accent, 0.22));
    ui.put(Rect::from_min_size(rect.min + vec2(15.0, 10.0), size), Label::new(galley).selectable(true));
    if let Some(date) = message.created.and_then(|at| Local.timestamp_opt(at, 0).single()) {
        let time = date.format("%H:%M");
        draw::text(ui.painter(), rect.right_bottom() - vec2(15.0, 13.0), Align2::RIGHT_CENTER, time, theme::font(10.5), alpha(theme.accent, 0.6));
    }
    ui.expand_to_include_rect(rect);
}

/// Réponse du modèle. Rend `true` si « Copier » vient d'être cliqué.
fn answer(ui: &mut Ui, text: &str, model: Option<&str>, copy: Option<(i64, bool)>, theme: &'static Theme) -> bool {
    let area = ui.max_rect();
    draw::mark(ui.painter(), Rect::from_min_size(area.min + vec2(0.0, 2.0), vec2(27.0, 27.0)), theme);
    let left = area.left() + 39.0;
    let middle = area.top() + 10.0;
    let name = draw::text(ui.painter(), pos2(left, middle), Align2::LEFT_CENTER, "Allium", theme::bold(12.5), theme::TEXT);
    if let Some(model) = model.filter(|model| !model.is_empty()) {
        let galley = draw::elided(ui, model, theme::font(10.5), theme::DIM, 300.0);
        let pill = Align2::LEFT_CENTER.anchor_size(pos2(name.right() + 9.0, middle), galley.size() + vec2(14.0, 4.0));
        draw::boxed(ui.painter(), pill, 9, theme::white(6), theme::LINE);
        ui.painter().galley(pill.min + vec2(7.0, 2.0), galley, theme::DIM);
    }
    let body = Rect::from_min_max(pos2(left, area.top() + 24.0), pos2(area.right(), area.top() + 24.0));
    let used = ui.scope_builder(UiBuilder::new().max_rect(body), |ui| markdown::show(ui, text, theme)).response.rect;
    let whole = Rect::from_min_max(area.min, pos2(area.right(), used.bottom().max(area.top() + 30.0)));
    ui.expand_to_include_rect(whole);

    let Some((id, copied)) = copy else { return false };
    if !copied && !ui.rect_contains_pointer(whole) {
        return false;
    }
    let label = if copied { "Copié" } else { "Copier" };
    let clicked = draw::ghost(ui, pos2(area.right(), middle), ("copy", id), label, theme::SOFT).on_hover_text("Copier le message").clicked();
    if clicked {
        ui.ctx().copy_text(text.to_owned());
    }
    clicked
}

fn thinking(ui: &mut Ui, theme: &'static Theme, now: f64) {
    let area = ui.max_rect();
    draw::mark(ui.painter(), Rect::from_min_size(area.min + vec2(0.0, 2.0), vec2(27.0, 27.0)), theme);
    for index in 0..3 {
        let phase = ((now - 0.15 * f64::from(index)) * std::f64::consts::TAU / 1.1).sin().max(0.0) as f32;
        let center = pos2(area.left() + 44.0 + 11.0 * index as f32, area.top() + 17.0 - 4.0 * phase);
        ui.painter().circle_filled(center, 3.0, alpha(theme.accent2, 0.4 + 0.6 * phase));
    }
    ui.expand_to_include_rect(Rect::from_min_size(area.min, vec2(area.width(), 32.0)));
}
