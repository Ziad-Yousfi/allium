//! Affichage du Markdown. Le texte est lu et posé à la volée : aucun arbre n'est conservé.

use crate::theme::{self, Theme, alpha};
use egui::text::{LayoutJob, TextFormat};
use egui::text_selection::LabelSelectionState;
use egui::{Color32, CornerRadius, CursorIcon, FontId, Galley, Label, Margin, Rect, ScrollArea, Sense, Stroke, Ui, UiBuilder, pos2, vec2};
use pulldown_cmark::{Alignment, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use std::iter::Peekable;
use std::ops::Range;
use std::sync::Arc;

const SIZE: f32 = 14.5;
const LINE_HEIGHT: f32 = 23.0;

pub fn show(ui: &mut Ui, text: &str, theme: &'static Theme) {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut reader = Reader { events: Parser::new_ext(text, options).peekable(), theme, code: 0 };
    reader.blocks(ui, theme::SOFT);
}

type Links = Vec<(Range<usize>, String)>;

/// Texte mis en forme et position (en caractères) de ses liens.
#[derive(Default)]
struct Inline {
    job: LayoutJob,
    chars: usize,
    links: Links,
}

struct Reader<'a> {
    events: Peekable<Parser<'a>>,
    theme: &'static Theme,
    /// Numéro du bloc de code, pour que chacun garde son défilement.
    code: usize,
}

fn is_inline(event: &Event) -> bool {
    match event {
        Event::Start(tag) => matches!(
            tag,
            Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. } | Tag::Image { .. } | Tag::Superscript | Tag::Subscript
        ),
        Event::End(tag) => matches!(
            tag,
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link | TagEnd::Image | TagEnd::Superscript | TagEnd::Subscript
        ),
        Event::Rule => false,
        _ => true,
    }
}

impl Reader<'_> {
    /// Pose les blocs jusqu'à la fin du bloc parent.
    fn blocks(&mut self, ui: &mut Ui, color: Color32) {
        let (mut first, mut tight) = (true, false);
        while let Some(event) = self.events.peek() {
            if matches!(event, Event::End(_)) && !is_inline(event) {
                self.events.next();
                return;
            }
            let gap = match event {
                _ if first => 0.0,
                Event::Start(Tag::Heading { .. }) => 16.0,
                Event::Rule => 14.0,
                // Sous-liste dans une liste serrée.
                Event::Start(Tag::List(_)) if tight => 2.0,
                _ => 10.0,
            };
            ui.add_space(gap);
            first = false;
            tight = is_inline(event);

            if tight {
                let inline = self.inline(theme::font(SIZE), LINE_HEIGHT, color);
                self.label(ui, inline);
                continue;
            }
            match self.events.next() {
                Some(Event::Rule) => {
                    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
                    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, theme::LINE_STRONG));
                }
                Some(Event::Start(tag)) => self.block(ui, tag, color),
                _ => {}
            }
        }
    }

    fn block(&mut self, ui: &mut Ui, tag: Tag, color: Color32) {
        match tag {
            Tag::Paragraph => {
                let inline = self.inline(theme::font(SIZE), LINE_HEIGHT, color);
                self.label(ui, inline);
                self.events.next(); // fin du paragraphe
            }
            Tag::Heading { level, .. } => {
                let size = match level {
                    HeadingLevel::H1 => 19.0,
                    HeadingLevel::H2 => 17.0,
                    HeadingLevel::H3 => 15.0,
                    _ => SIZE,
                };
                let inline = self.inline(theme::bold(size), (size * 1.35).round(), theme::TEXT);
                self.label(ui, inline);
                self.events.next();
            }
            Tag::CodeBlock(_) => {
                let mut code = String::new();
                for event in self.events.by_ref() {
                    match event {
                        Event::Text(text) => code.push_str(&text),
                        Event::End(TagEnd::CodeBlock) => break,
                        _ => {}
                    }
                }
                self.code_block(ui, code);
            }
            Tag::BlockQuote(_) => {
                let rect = self.indented(ui, 16.0, |reader, ui| reader.blocks(ui, theme::MUTED));
                let bar = Rect::from_min_max(rect.left_top(), pos2(rect.left() + 2.0, rect.bottom()));
                ui.painter().rect_filled(bar, 1, alpha(self.theme.accent, 0.4));
            }
            Tag::List(start) => {
                let mut number = start;
                while let Some(event) = self.events.next() {
                    match event {
                        Event::Start(Tag::Item) => self.item(ui, &mut number, color),
                        Event::End(TagEnd::List(_)) => break,
                        _ => {}
                    }
                }
            }
            Tag::Table(alignments) => self.table(ui, &alignments),
            Tag::HtmlBlock => {
                let mut html = String::new();
                for event in self.events.by_ref() {
                    match event {
                        Event::Html(text) | Event::Text(text) => html.push_str(&text),
                        Event::End(TagEnd::HtmlBlock) => break,
                        _ => {}
                    }
                }
                let mut inline = Inline::default();
                inline.push(html.trim_end(), format(theme::font(SIZE), LINE_HEIGHT, theme::MUTED), None);
                self.label(ui, inline);
            }
            _ => self.blocks(ui, color),
        }
    }

    /// Contenu décalé vers la droite ; rend le rectangle complet, marge comprise.
    fn indented(&mut self, ui: &mut Ui, by: f32, add: impl FnOnce(&mut Self, &mut Ui)) -> Rect {
        let area = ui.available_rect_before_wrap();
        let inner = Rect::from_min_max(area.min + vec2(by, 0.0), area.max);
        let used = ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| add(self, ui)).response.rect;
        Rect::from_min_max(area.min, used.max)
    }

    fn item(&mut self, ui: &mut Ui, number: &mut Option<u64>, color: Color32) {
        ui.add_space(1.5);
        let task = match self.events.peek() {
            Some(Event::TaskListMarker(done)) => Some(*done),
            _ => None,
        };
        if task.is_some() {
            self.events.next();
        }
        let rect = self.indented(ui, 22.0, |reader, ui| reader.blocks(ui, color));
        let middle = rect.top() + LINE_HEIGHT / 2.0;
        let accent = self.theme.accent2;
        if let Some(done) = task {
            let tick = Rect::from_center_size(pos2(rect.left() + 9.0, middle), vec2(12.0, 12.0));
            crate::draw::boxed(ui.painter(), tick, 3, Color32::TRANSPARENT, alpha(accent, 0.7));
            if done {
                crate::draw::icon(ui.painter(), tick.center(), 10.0, crate::draw::Icon::Check, accent);
            }
        } else if let Some(number) = number {
            let label = format!("{number}.");
            ui.painter().text(pos2(rect.left() + 18.0, middle), egui::Align2::RIGHT_CENTER, label, theme::font(SIZE), accent);
            *number += 1;
        } else {
            ui.painter().circle_filled(pos2(rect.left() + 10.0, middle + 1.0), 2.4, accent);
        }
        ui.add_space(1.5);
    }

    fn code_block(&mut self, ui: &mut Ui, code: String) {
        self.code += 1;
        egui::Frame::NONE
            .fill(theme::CODE_BG)
            .stroke(Stroke::new(1.0, theme::LINE))
            .corner_radius(11)
            .inner_margin(Margin::symmetric(15, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ScrollArea::horizontal().id_salt(("code", self.code)).auto_shrink([false, true]).show(ui, |ui| {
                    let mut job = LayoutJob::default();
                    let color = Color32::from_rgb(0xd5, 0xe9, 0xdd);
                    job.append(code.trim_end_matches('\n'), 0.0, format(theme::mono(12.5), 20.0, color));
                    ui.add(Label::new(job).selectable(true).extend());
                });
            });
    }

    fn table(&mut self, ui: &mut Ui, alignments: &[Alignment]) {
        self.code += 1;
        let mut rows: Vec<Vec<Inline>> = Vec::new();
        while let Some(event) = self.events.next() {
            match event {
                Event::Start(Tag::TableHead | Tag::TableRow) => rows.push(Vec::new()),
                Event::Start(Tag::TableCell) => {
                    let (font, color) =
                        if rows.len() <= 1 { (theme::bold(13.0), theme::TEXT) } else { (theme::font(13.0), theme::SOFT) };
                    let cell = self.inline(font, 20.0, color);
                    if let Some(row) = rows.last_mut() {
                        row.push(cell);
                    }
                }
                Event::End(TagEnd::Table) => break,
                _ => {}
            }
        }
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        let mut widths = vec![0.0_f32; columns];
        let cells: Vec<Vec<(Arc<Galley>, Links)>> = rows
            .into_iter()
            .map(|row| {
                row.into_iter()
                    .enumerate()
                    .map(|(column, mut cell)| {
                        cell.job.wrap.max_width = 340.0;
                        let galley = ui.fonts_mut(|fonts| fonts.layout_job(cell.job));
                        widths[column] = widths[column].max(galley.size().x + 22.0);
                        (galley, cell.links)
                    })
                    .collect()
            })
            .collect();

        ScrollArea::horizontal().id_salt(("table", self.code)).auto_shrink([false, true]).show(ui, |ui| {
            let total: f32 = widths.iter().sum();
            for (index, row) in cells.into_iter().enumerate() {
                let height = row.iter().map(|(galley, _)| galley.size().y).fold(20.0, f32::max) + 12.0;
                let (rect, _) = ui.allocate_exact_size(vec2(total, height), Sense::hover());
                let mut row = row.into_iter();
                let mut left = rect.left();
                for (column, width) in widths.iter().enumerate() {
                    let cell = Rect::from_min_size(pos2(left, rect.top()), vec2(*width, height));
                    left += width;
                    let fill = if index == 0 { theme::white(10) } else { Color32::TRANSPARENT };
                    // Un pixel de recouvrement : les bordures voisines se confondent.
                    crate::draw::boxed(ui.painter(), cell.expand2(vec2(0.5, 0.5)), 0, fill, theme::LINE);
                    let Some((galley, links)) = row.next() else { continue };
                    let free = width - 22.0 - galley.size().x;
                    let shift = match alignments.get(column) {
                        Some(Alignment::Center) => free / 2.0,
                        Some(Alignment::Right) => free,
                        _ => 0.0,
                    };
                    let pos = cell.min + vec2(11.0 + shift, 6.0);
                    let id = ui.scope_id().with((self.code, index, column));
                    let response = ui.interact(Rect::from_min_size(pos, galley.size()), id, Sense::click_and_drag());
                    self.place(ui, response, pos, galley, &links);
                }
            }
        });
    }

    fn label(&self, ui: &mut Ui, inline: Inline) {
        if inline.job.is_empty() {
            return;
        }
        let label = Label::new(inline.job).selectable(true).wrap();
        let label = if inline.links.is_empty() { label } else { label.sense(Sense::click()) };
        let (pos, galley, response) = label.layout_in_ui(ui);
        self.place(ui, response, pos, galley, &inline.links);
    }

    /// Dessine un texte sélectionnable et gère ses liens.
    fn place(&self, ui: &Ui, response: egui::Response, pos: egui::Pos2, galley: Arc<Galley>, links: &[(Range<usize>, String)]) {
        if !ui.is_rect_visible(response.rect) {
            return;
        }
        let link = response.hover_pos().filter(|_| !links.is_empty()).and_then(|pointer| {
            let index = usize::from(galley.cursor_from_pos(pointer - pos).index);
            links.iter().find(|(range, _)| range.contains(&index)).map(|(_, url)| url)
        });
        LabelSelectionState::label_text_selection(ui, &response, pos, galley, theme::SOFT, Stroke::NONE);
        if let Some(url) = link {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            if response.clicked() {
                crate::platform::open_link(url);
            }
            response.on_hover_text(url);
        }
    }

    /// Assemble le texte courant jusqu'au prochain bloc, sans consommer celui-ci.
    fn inline(&mut self, font: FontId, height: f32, color: Color32) -> Inline {
        let mut out = Inline::default();
        let base = format(font, height, color);
        let (mut strong, mut italic, mut strike) = (0, 0, 0);
        let mut link: Option<String> = None;
        while let Some(event) = self.events.next_if(is_inline) {
            let mut style = base.clone();
            if strong > 0 {
                style.font_id = theme::bold(style.font_id.size);
                style.color = theme::TEXT;
            }
            style.italics = italic > 0;
            if strike > 0 {
                style.strikethrough = Stroke::new(1.0, style.color);
            }
            if link.is_some() {
                self.link_style(&mut style);
            }
            match event {
                Event::Start(Tag::Strong) => strong += 1,
                Event::End(TagEnd::Strong) => strong -= 1,
                Event::Start(Tag::Emphasis) => italic += 1,
                Event::End(TagEnd::Emphasis) => italic -= 1,
                Event::Start(Tag::Strikethrough) => strike += 1,
                Event::End(TagEnd::Strikethrough) => strike -= 1,
                Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) => link = Some(dest_url.into_string()),
                Event::End(TagEnd::Link | TagEnd::Image) => link = None,
                Event::Text(text) if link.is_none() => self.with_bare_links(&mut out, &text, &style),
                Event::Text(text) => out.push(&text, style, link.as_deref()),
                Event::InlineHtml(text) | Event::Html(text) => {
                    let text = if text.starts_with("<br") { "\n" } else { &*text };
                    out.push(text, style, link.as_deref());
                }
                Event::Code(code) => {
                    style.font_id = theme::mono(base.font_id.size * 0.87);
                    if link.is_none() {
                        style.color = Color32::from_rgb(0xd7, 0xf5, 0xe4);
                    }
                    style.background = theme::white(18);
                    style.background_margin = Margin::symmetric(4, 1);
                    style.background_corner_radius = CornerRadius::same(5);
                    out.push(&code, style, link.as_deref());
                }
                Event::SoftBreak => out.push(" ", style, link.as_deref()),
                Event::HardBreak => out.push("\n", style, link.as_deref()),
                Event::TaskListMarker(done) => out.push(if done { "[x] " } else { "[ ] " }, style, None),
                _ => {}
            }
        }
        out
    }

    fn link_style(&self, style: &mut TextFormat) {
        style.color = self.theme.accent;
        style.underline = Stroke::new(1.0, alpha(self.theme.accent, 0.35));
    }

    /// Rend cliquables les adresses écrites telles quelles.
    fn with_bare_links(&self, out: &mut Inline, mut text: &str, style: &TextFormat) {
        while let Some(start) = ["https://", "http://"].iter().filter_map(|scheme| text.find(scheme)).min() {
            let rest = &text[start..];
            let end = rest.find(|c: char| c.is_whitespace() || "<>\"«»".contains(c)).unwrap_or(rest.len());
            let mut url = rest[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '*', '_']);
            if url.ends_with(')') && !url.contains('(') {
                url = url.trim_end_matches(')');
            }
            out.push(&text[..start], style.clone(), None);
            let mut linked = style.clone();
            self.link_style(&mut linked);
            out.push(url, linked, Some(url));
            text = &rest[url.len()..];
        }
        out.push(text, style.clone(), None);
    }
}

fn format(font: FontId, height: f32, color: Color32) -> TextFormat {
    TextFormat { font_id: font, line_height: Some(height), color, valign: egui::Align::Center, ..Default::default() }
}

impl Inline {
    fn push(&mut self, text: &str, format: TextFormat, link: Option<&str>) {
        if text.is_empty() {
            return;
        }
        let start = self.chars;
        self.chars += text.chars().count();
        if let Some(url) = link {
            self.links.push((start..self.chars, url.to_owned()));
        }
        self.job.append(text, 0.0, format);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le Markdown vient d'un modèle, coupé n'importe où pendant la diffusion :
    /// aucun préfixe ne doit bloquer ni faire planter l'affichage.
    #[test]
    fn every_prefix_renders() {
        let text = "# Titre\n\nUn **gras *mêlé* `code`** ~~non~~ <br> [lien](https://a.b \"t\") https://x.y/z).\n\
            1. un\n   - sous\n     > cité\n\n   ```rust\n   fn main() {}\n   ```\n2. deux\n\n- [x] fait\n- [ ] à faire\n\n\
            | a | b |\n|:-:|--:|\n| **1** | `2` |\n| seul |\n\n---\n<div>html</div>\n\n![img](http://i.j/k.png)\n\n```\nsans fin 🌱";
        let ctx = egui::Context::default();
        if !crate::theme::install(&ctx) {
            return; // machine sans police
        }
        let mut heights = Vec::new();
        for end in (0..=text.len()).filter(|&end| text.is_char_boundary(end)) {
            let mut output = ctx.run_ui(Default::default(), |ui| {
                ui.set_width(600.0);
                show(ui, &text[..end], crate::theme::find("ocean"));
                heights.push(ui.min_rect().height());
            });
            output.textures_delta.clear();
        }
        assert!(heights.last().unwrap() > &300.0);
    }
}
