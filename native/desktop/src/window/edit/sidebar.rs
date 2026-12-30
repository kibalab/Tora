use super::widgets::*;
use super::*;

use super::super::navigation::{branch, Tree};
const ROW: f32 = 36.;
const GROUP: f32 = 32.;

struct Entry {
    index: usize,
    top: f32,
    height: f32,
}

#[derive(Default)]
pub(super) struct FileList {
    rows: Vec<Entry>,
    tree: Tree,
}
impl FileList {
    fn filter(&mut self, query: &str) {
        if !self.tree.filter(query) {
            return;
        }
        self.rows.clear();
        let mut top = 0.;
        for &index in &self.tree.visible {
            let height = if self.tree.nodes[index].page.is_some() {
                ROW
            } else {
                GROUP
            };
            self.rows.push(Entry { index, top, height });
            top += height;
        }
    }
    fn visible(&self, viewport: Rect) -> &[Entry] {
        let first = self
            .rows
            .partition_point(|r| r.top + r.height < viewport.top());
        let last = self.rows.partition_point(|r| r.top <= viewport.bottom());
        &self.rows[first..last]
    }
}

impl Editor {
    pub(super) fn set_files(&mut self, files: Vec<String>) {
        if files != self.files {
            self.files = files;
            self.file_list
                .tree
                .build(self.files.iter().enumerate().map(|(i, file)| {
                    let mut parts: Vec<_> = file.split('/').collect();
                    parts.pop();
                    (i, parts, file.to_owned())
                }));
        }
    }

    pub(in super::super) fn sidebar(
        &mut self,
        ui: &mut Ui,
        s: &Session,
        query: &mut String,
    ) -> Result<()> {
        let c = colors(ui);
        let mut area = ui.available_rect_before_wrap();
        area.max.x -= 1.;
        ui.painter().rect_filled(area, 0, c.paper);
        if std::mem::take(&mut self.clear_filter) {
            query.clear();
        }
        let has_picker = self.items().len() > 1 || self.detached();
        let head = Rect::from_min_size(
            area.min,
            vec2(area.width(), if has_picker { 91. } else { 49. }),
        );
        line(ui, head);
        let manage = Rect::from_min_size(area.min + vec2(12., 9.), vec2(area.width() - 24., 30.));
        let open = ui
            .interact(manage, ui.id().with("manage"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let (hot, press) = feedback(&open);
        if hot > 0. || press > 0. {
            ui.painter().rect_filled(
                manage,
                6,
                c.paper
                    .lerp_to_gamma(c.hover, hot)
                    .lerp_to_gamma(c.tint, press),
            );
        }
        let ink = c.muted.lerp_to_gamma(c.tone, hot.max(press));
        icon(
            ui,
            "projects",
            manage.left_center() + vec2(14.5, 0.),
            17.,
            ink,
        );
        label(
            ui,
            manage.left_center() + vec2(31., 0.),
            Align2::LEFT_CENTER,
            "프로젝트 관리",
            13.,
            true,
            c.ink,
        );
        let arrow = manage.right_center() - vec2(13. - 2. * hot + press, 0.);
        for dy in [-4., 4.] {
            ui.painter().line_segment(
                [arrow + vec2(-2., dy), arrow + vec2(2., 0.)],
                Stroke::new(1.0_f32, ink),
            );
        }
        if open.clicked() {
            self.dialog = Projects::default();
            self.projects_open = true;
        }
        if has_picker {
            let mut chooser = child(
                ui,
                Rect::from_min_size(
                    manage.left_bottom() + vec2(0., 5.),
                    vec2(manage.width(), 34.),
                ),
                "chooser",
            );
            chooser.spacing_mut().button_padding = vec2(8., 5.);
            chooser.spacing_mut().interact_size.y = 33.;
            chooser.style_mut().visuals.widgets.inactive.weak_bg_fill = c.paper;
            chooser.style_mut().visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, c.line);
            let mut next = None;
            let picker = egui::ComboBox::from_id_salt("projects")
                .selected_text(RichText::new(self.project_label()).font(font(13., false)))
                .width(manage.width())
                .truncate()
                .show_ui(&mut chooser, |ui| {
                    for p in self.items() {
                        let path = p["path"].as_str().unwrap_or_default();
                        let name = p["label"].as_str().unwrap_or(path);
                        let item = ui.add_enabled(
                            p["missing"] != true,
                            egui::Button::selectable(path == self.project, name),
                        );
                        option_feedback(ui, &item);
                        if item.clicked() && self.project != path {
                            next = Some(path.to_owned());
                        }
                    }
                });
            option_feedback(&chooser, &picker.response);
            if let Some(next) = next {
                if self.can_leave(s) {
                    self.switch(s, next)?;
                    query.clear();
                }
            }
        }
        let bar = Rect::from_min_size(head.left_bottom(), vec2(area.width(), 44.));
        label(
            ui,
            bar.left_center() + vec2(18., 0.),
            Align2::LEFT_CENTER,
            "문서",
            13.,
            true,
            c.ink,
        );
        if glyph(
            ui,
            "plus",
            shortcut!("새 문서 (", "N)"),
            bar.right_center() - vec2(27.5, 0.),
            false,
            !self.detached(),
        ) {
            self.add = true;
        }
        let search = Rect::from_min_size(
            bar.left_bottom() + vec2(12., 2.),
            vec2(area.width() - 24., 36.),
        );
        let field = search_field(ui, search, query, "파일 찾기", "검색어 지우기", c);
        self.file_list.tree.bind(("editor", &s.root, &self.project));
        self.file_list
            .tree
            .select(self.files.iter().position(|file| file == &self.file));
        self.file_list.filter(query);
        let mut toggle = None;
        let mut next = None;
        let mut list = child(
            ui,
            Rect::from_min_max(search.left_bottom() + vec2(-12., 8.), area.max),
            "file-list",
        );
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt(("files", &self.project))
            .show_viewport(&mut list, |ui, viewport| {
                let rows = &self.file_list.rows;
                let origin = ui.cursor().min;
                let width = ui.available_width();
                let rect = |top: f32, height: f32| {
                    Rect::from_min_size(origin + vec2(0., top), vec2(width, height))
                };
                let tree = &self.file_list.tree;
                ui.set_height(rows.last().map_or(30., |r| r.top + r.height) + 24.);
                if self.scroll_to_file {
                    if let Some(r) = rows.iter().find(|r| {
                        tree.nodes[r.index]
                            .page
                            .is_some_and(|i| self.files[i] == self.file)
                    }) {
                        ui.scroll_to_rect(rect(r.top, ROW), None);
                    }
                } else if field.changed() {
                    ui.scroll_to_rect(rect(0., ROW), Some(Align::Min));
                }
                for entry in self.file_list.visible(viewport) {
                    let node = &tree.nodes[entry.index];
                    let Some(page) = node.page else {
                        let group = rect(entry.top + 4., GROUP - 4.).shrink2(vec2(10., 0.));
                        if branch(ui, group, node, tree.expanded(entry.index), c) {
                            toggle = Some(entry.index);
                        }
                        continue;
                    };
                    let file = &self.files[page];
                    let name = file.rsplit('/').next().unwrap_or(file);
                    let mut row = rect(entry.top, ROW).shrink2(vec2(10., 0.));
                    row.min.x += node.level.saturating_sub(1).min(6) as f32 * 11.;
                    if !ui.is_rect_visible(row) {
                        continue;
                    }
                    let selected = self.file == *file;
                    let response = ui
                        .interact(row, ui.id().with(file), Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(file);
                    let highlight = motion(ui.ctx(), response.id.with("select"), selected, 0.165);
                    let (hover, press) = feedback(&response);
                    if highlight > 0. || hover > 0. || press > 0. {
                        ui.painter().rect_filled(
                            row,
                            6,
                            c.paper
                                .lerp_to_gamma(c.hover, hover)
                                .lerp_to_gamma(c.tint, highlight.max(press)),
                        );
                    }
                    focus_ring(ui, &response, c.tone);
                    icon(
                        ui,
                        "file",
                        row.left_center() + vec2(17.5, 0.),
                        17.,
                        c.muted
                            .lerp_to_gamma(c.ink, hover)
                            .lerp_to_gamma(c.tone, highlight.max(press)),
                    );
                    clipped(
                        ui,
                        Rect::from_min_max(row.min + vec2(34., 0.), row.max - vec2(9., 0.)),
                        name,
                        14.,
                        selected,
                        c.ink.lerp_to_gamma(c.tone, highlight.max(press)),
                    );
                    if response.clicked() && !selected {
                        next = Some(file.clone());
                    }
                }
                if rows.is_empty() {
                    let row = rect(12., 18.);
                    clipped(
                        ui,
                        row.shrink2(vec2(19., 0.)),
                        if query.is_empty() {
                            "새 문서를 만들어 주세요."
                        } else {
                            "일치하는 파일이 없습니다."
                        },
                        12.,
                        false,
                        c.muted,
                    );
                }
            });
        if let Some(i) = toggle {
            self.file_list.tree.toggle(i);
            ui.ctx().request_repaint();
        }
        self.scroll_to_file = false;
        if let Some(file) = next {
            self.read(s, &file)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filtered_file_rows_keep_group_positions_and_invalidate_when_catalog_changes() {
        let mut editor = Editor::default();
        editor.set_files(vec![
            "docs/a.md".into(),
            "docs/안내.md".into(),
            "other/a.md".into(),
        ]);
        let list = &mut editor.file_list;
        list.filter("");
        assert_eq!(list.rows[2].top, GROUP + ROW);
        assert_eq!(list.tree.nodes[list.rows[2].index].page, Some(1));
        let group_y = GROUP + ROW * 2.;
        let heading = list.visible(Rect::from_min_size(pos2(0., group_y + 5.), vec2(200., 8.)));
        assert_eq!(heading.len(), 1);
        assert_eq!(list.tree.nodes[heading[0].index].title, "other");
        list.filter("A.md");
        assert_eq!(list.rows.len(), 4);
        assert_eq!(list.rows[3].top, GROUP * 2. + ROW);
        editor.set_files(vec!["docs/fresh.md".into()]);
        editor.file_list.filter("A.md");
        assert!(editor.file_list.rows.is_empty());
    }
}
