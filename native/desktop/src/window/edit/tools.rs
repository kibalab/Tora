use super::*;
use egui::text::{CCursor, CCursorRange};

fn cursor(ctx: &egui::Context, id: Id) -> CCursorRange {
    TextEdit::load_state(ctx, id)
        .and_then(|s| s.cursor.char_range())
        .unwrap_or_else(|| CCursorRange::one(CCursor::new(0)))
}
fn span(text: &str, range: CCursorRange) -> std::ops::Range<usize> {
    let chars = range.as_sorted_char_range();
    let byte = |i| text.char_indices().nth(i).map_or(text.len(), |(n, _)| n);
    byte(chars.start)..byte(chars.end)
}
impl Editor {
    pub(super) fn insert(&mut self, ctx: &egui::Context, value: &str, offset: usize, count: usize) {
        let id = self.source_id();
        let mut state = TextEdit::load_state(ctx, id).unwrap_or_default();
        let old = cursor(ctx, id);
        let begin = old.as_sorted_char_range().start + offset;
        let mut undo = state.undoer();
        undo.add_undo(&(old, self.source.clone()));
        self.source.replace_range(span(&self.source, old), value);
        let after = CCursorRange::two(CCursor::new(begin), CCursor::new(begin + count));
        state.cursor.set_char_range(Some(after));
        undo.add_undo(&(after, self.source.clone()));
        state.set_undoer(undo);
        state.store(ctx, id);
        ctx.memory_mut(|m| m.request_focus(id));
        self.changed(false);
        ctx.request_repaint();
    }
    pub(super) fn tool(&mut self, ctx: &egui::Context, name: &str) {
        let range = span(&self.source, cursor(ctx, self.source_id()));
        let selected = &self.source[range.clone()];
        let (prefix, hint, suffix) = match name {
            "heading" => ("## ", "소제목", ""),
            "bold" => ("**", "강조", "**"),
            "italic" => ("*", "기울임", "*"),
            "list" => ("- ", "항목", ""),
            "link" => {
                self.form = dialogs::Form {
                    link: true,
                    title: selected.to_owned(),
                    focus: true,
                    ..Default::default()
                };
                return;
            }
            _ => {
                let text = match name {
                    "code" => format!(
                        "```text\n{}\n```",
                        if selected.is_empty() {
                            "예제"
                        } else {
                            selected
                        }
                    ),
                    "diagram" => "```mermaid\nflowchart LR\n  A[시작] --> B[완료]\n```".into(),
                    "table" => "| 이름 | 설명 |\n| --- | --- |\n| 항목 | 내용 |".into(),
                    _ => return,
                };
                let before = &self.source[..range.start];
                let sep = if before.is_empty() || before.ends_with("\n\n") {
                    ""
                } else if before.ends_with('\n') {
                    "\n"
                } else {
                    "\n\n"
                };
                let value = format!("{sep}{text}\n\n");
                self.insert(ctx, &value, value.chars().count(), 0);
                return;
            }
        };
        let body = if selected.is_empty() { hint } else { selected };
        self.insert(
            ctx,
            &format!("{prefix}{body}{suffix}"),
            prefix.chars().count(),
            body.chars().count(),
        );
    }
    pub(super) fn toolbar(&mut self, ui: &mut Ui, bounds: Rect) {
        let c = colors(ui);
        widgets::line(ui, bounds);
        let mut inner = widgets::child(ui, bounds.shrink2(vec2(0., 6.)), "format");
        egui::ScrollArea::horizontal()
            .auto_shrink([false, true])
            .show(&mut inner, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.;
                    ui.add_space(12.);
                    for (name, tip) in [
                        ("heading", "소제목"),
                        ("bold", shortcut!("굵게 (", "B)")),
                        ("italic", shortcut!("기울임 (", "I)")),
                        ("link", shortcut!("링크 삽입 (", "K)")),
                        ("list", "목록"),
                        ("table", "표"),
                        ("code", "코드 블록"),
                        ("diagram", "Mermaid 흐름도"),
                    ] {
                        if matches!(name, "link" | "code") {
                            let (rect, _) = ui.allocate_exact_size(vec2(10., 15.), Sense::hover());
                            ui.painter().vline(
                                rect.center().x,
                                rect.y_range(),
                                Stroke::new(1.0_f32, c.line),
                            );
                        }
                        if icon_button(ui, name, tip, false).clicked() {
                            self.tool(ui.ctx(), name);
                        }
                    }
                    ui.add_space(12.);
                });
            });
    }
}
