use super::*;
use crate::session::{Document, Id};
use gpui_kit::component::checkbox::Checkbox;
use std::collections::{BTreeSet, HashSet};

const PAGE: usize = 30;
#[derive(Default)]
pub(super) struct Batch {
    pub visible: bool,
    column: usize,
    descending: bool,
    filter: Option<Status>,
    offset: usize,
    pub selected: HashSet<Id>,
}

fn profile(d: &Document) -> String {
    profile_label(d.run.as_ref().and_then(|r| r.profile()).or(d.profile))
}
fn failed(d: &Document) -> Option<usize> {
    d.run.as_ref()?.result.as_ref().ok().map(|r| r.rules.failed)
}

impl Batch {
    fn ordered<'a>(&self, docs: &'a [Document]) -> Vec<&'a Document> {
        let mut rows = docs
            .iter()
            .filter(|d| self.filter.is_none_or(|f| d.status == f))
            .collect::<Vec<_>>();
        rows.sort_by(|a, b| {
            let order = match self.column {
                1 => profile(a).cmp(&profile(b)),
                2 => a.status.cmp(&b.status),
                3 => failed(a).cmp(&failed(b)),
                4 => a
                    .run
                    .as_ref()
                    .map(|r| r.elapsed)
                    .cmp(&b.run.as_ref().map(|r| r.elapsed)),
                _ => a.path.file_name().cmp(&b.path.file_name()),
            };
            if self.descending {
                order.reverse()
            } else {
                order
            }
        });
        rows
    }
}

fn folder(path: PathBuf) -> std::io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in path.read_dir()? {
        let entry = entry?;
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
            && entry.file_type()?.is_file()
        {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

impl Workspace {
    pub(super) fn folder_button(&self, cx: &Context<Self>) -> Button {
        button("folder", tr("Open folder…"))
            .on_click(cx.listener(|this, _, w, c| this.pick_folder(w, c)))
    }

    fn pick_folder(&mut self, w: &mut Window, c: &mut Context<Self>) {
        let prompt = c.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(tr("Import PDFs").into()),
        });
        c.spawn_in(w, async move |weak, c| {
            let paths = match prompt.await {
                Ok(Ok(Some(mut items))) if !items.is_empty() => {
                    let path = items.remove(0);
                    c.background_executor()
                        .spawn(async move { folder(path) })
                        .await
                }
                Ok(Ok(None)) => return,
                _ => Err(std::io::Error::other("Folder picker unavailable.")),
            };
            let _ = weak.update_in(c, |this, w, c| {
                match paths {
                    Ok(paths) if !paths.is_empty() => {
                        this.open(paths, w, c);
                        this.batch.visible = true;
                    }
                    Ok(_) => this.notice = tr("No PDFs found in this folder.").into(),
                    Err(e) => this.notice = format!("Couldn’t read folder. {e}"),
                }
                c.notify();
            });
        })
        .detach();
    }

    pub(super) fn validate_selection(&mut self, w: &mut Window, c: &mut Context<Self>) {
        let requests = self
            .session
            .docs
            .iter()
            .filter(|d| self.batch.selected.contains(&d.id))
            .map(|d| (d.id, d.profile))
            .collect::<Vec<_>>();
        for (id, profile) in requests {
            self.session.request(id, profile, true);
        }
        self.load_preview(w, c);
        self.pump(w, c);
    }

    pub(super) fn table(&self, cx: &Context<Self>) -> impl IntoElement {
        let b = &self.batch;
        let docs = &self.session.docs;
        let sorted = b.ordered(docs);
        let count = sorted.len();
        let start = b.offset.min(count.saturating_sub(1) / PAGE * PAGE);
        let mut filters = row().child(
            button("all-status", tr("All statuses"))
                .selected(b.filter.is_none())
                .toggled(b.filter.is_none())
                .on_click(cx.listener(|this, _, _, c| {
                    this.batch.filter = None;
                    this.batch.offset = 0;
                    c.notify();
                })),
        );
        for status in docs
            .iter()
            .map(|d| d.status)
            .chain(b.filter)
            .collect::<BTreeSet<_>>()
        {
            filters = filters.child(
                button(format!("status-{status:?}"), tr(status.label()))
                    .selected(b.filter == Some(status))
                    .toggled(b.filter == Some(status))
                    .on_click(cx.listener(move |this, _, _, c| {
                        this.batch.filter = Some(status);
                        this.batch.offset = 0;
                        c.notify();
                    })),
            );
        }
        let mut actions = row().child(self.folder_button(cx)).child(
            button("check-visible", tr("Select filtered")).on_click(cx.listener(
                |this, _, _, c| {
                    this.batch.selected = this
                        .batch
                        .ordered(&this.session.docs)
                        .into_iter()
                        .map(|d| d.id)
                        .collect();
                    c.notify();
                },
            )),
        );
        if !b.selected.is_empty() {
            actions = actions
                .child(Label::new(if i18n::french() {
                    format!("Sélection · {}", b.selected.len())
                } else {
                    format!("{} selected", b.selected.len())
                }))
                .child(button("deselect", tr("Deselect all")).on_click(cx.listener(
                    |this, _, _, c| {
                        this.batch.selected.clear();
                        c.notify();
                    },
                )))
                .child(
                    button("run-selected", tr("Revalidate selected"))
                        .on_click(cx.listener(|this, _, w, c| this.validate_selection(w, c))),
                );
        }
        actions = actions.child(
            button(
                "export-batch",
                if b.selected.is_empty() {
                    tr("Export all…")
                } else {
                    tr("Export selected…")
                },
            )
            .on_click(cx.listener(|this, _, w, c| this.export(w, c))),
        );
        let mut head = h_flex().pl_8().gap_2();
        for (col, label) in [
            tr("File"),
            tr("Profile"),
            tr("Status"),
            tr("Failed rules"),
            tr("Duration"),
        ]
        .into_iter()
        .enumerate()
        {
            let arrow = if b.column != col {
                ""
            } else if b.descending {
                " ↓"
            } else {
                " ↑"
            };
            head = head.child(cell(col).items_start().child(
                button(("sort", col), format!("{label}{arrow}")).on_click(cx.listener(
                    move |this, _, _, c| {
                        let b = &mut this.batch;
                        b.descending = b.column == col && !b.descending;
                        b.column = col;
                        b.offset = 0;
                        c.notify();
                    },
                )),
            ));
        }
        let mut table = v_flex().px_3().min_w(rems(55.)).gap_1().child(head);
        for d in sorted.into_iter().skip(start).take(PAGE) {
            let id = d.id;
            let name = d.name();
            let path = d.path.display().to_string();
            let selected = b.selected.contains(&id);
            let line = h_flex()
                .id(("batch-row", id))
                .gap_2()
                .py_2()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(
                    div().w_6().child(
                        Checkbox::new(("include", id))
                            .checked(selected)
                            .accessibility_label(format!(
                                "{} {path} · {}",
                                if i18n::french() {
                                    "Sélectionner"
                                } else {
                                    "Select"
                                },
                                profile(d)
                            ))
                            .on_change(cx.listener(move |this, v, _, c| {
                                if *v {
                                    this.batch.selected.insert(id);
                                } else {
                                    this.batch.selected.remove(&id);
                                }
                                c.notify();
                            })),
                    ),
                )
                .child(
                    cell(0)
                        .items_start()
                        .child(
                            button(("inspect", id), name)
                                .accessibility_label(format!("{path} · {}", profile(d)))
                                .tooltip(path.clone())
                                .on_click(cx.listener(move |this, _, w, c| {
                                    this.batch.visible = false;
                                    this.session.selected = Some(id);
                                    this.session.sidebar = false;
                                    this.reset(w, c);
                                })),
                        )
                        .child(div().text_xs().truncate().child(path)),
                )
                .child(cell(1).pl_2().child(Label::new(profile(d))))
                .child(
                    cell(2).pl_2().child(
                        h_flex()
                            .gap_1()
                            .child(results::status_icon(d.status, cx).small())
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Label::new(tr(d.status.label()))),
                            ),
                    ),
                )
                .child(cell(3).pl_2().child(Label::new(
                    failed(d).map_or_else(|| "—".into(), |v| v.to_string()),
                )))
                .child(cell(4).pl_2().child(Label::new(d.run.as_ref().map_or_else(
                    || "—".into(),
                    |r| format!("{:.1} ms", r.elapsed.as_secs_f64() * 1000.),
                ))));
            table = table.child(line);
        }
        let mut page = row().child(Label::new(if i18n::french() {
            format!("Vérifications affichées · {count}")
        } else {
            format!(
                "{count} matching check{}",
                if count == 1 { "" } else { "s" }
            )
        }));
        for (label, next) in [
            (tr("Previous rows"), start.checked_sub(PAGE)),
            (tr("More rows"), Some(start + PAGE).filter(|n| *n < count)),
        ] {
            if let Some(n) = next {
                page = page.child(button(label, label).on_click(cx.listener(
                    move |this, _, _, c| {
                        this.batch.offset = n;
                        c.notify();
                    },
                )));
            }
        }
        v_flex()
            .flex_1()
            .min_h_0()
            .bg(cx.theme().group_box)
            .id("batch-scroll")
            .overflow_y_scroll()
            .child(
                v_flex()
                    .flex_none()
                    .p_3()
                    .gap_2()
                    .child(actions)
                    .child(filters)
                    .child(page),
            )
            .child(
                div()
                    .flex_none()
                    .id("table-scroll")
                    .overflow_x_scroll()
                    .child(table),
            )
    }
}
fn cell(col: usize) -> Div {
    match col {
        0 => v_flex().flex_1().min_w(rems(12.)).overflow_hidden(),
        2 => v_flex().w(rems(11.)),
        _ => v_flex().w(rems(9.)),
    }
}
