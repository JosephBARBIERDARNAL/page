use super::*;
use page_validation::StructureTree;
use std::collections::BTreeSet;

const CATALOGUE: &str = include_str!(concat!(env!("OUT_DIR"), "/rules.tsv"));
const CHUNK: usize = 24;

#[derive(Default)]
pub(super) struct Inspector {
    pub active: Option<Mode>,
    page: usize,
    collapsed: BTreeSet<usize>,
    tree: Option<Result<StructureTree, String>>,
    restore: Option<FocusHandle>,
}
#[derive(PartialEq, Eq, Clone, Copy)]
pub(super) enum Mode {
    Rules(Profile),
    Metadata,
    Structure,
}

fn catalogue(profile: Profile) -> impl Iterator<Item = &'static str> + Clone {
    CATALOGUE.lines().filter_map(move |line| {
        let (p, id) = line.split_once('\t')?;
        (p == profile.as_str()).then_some(id)
    })
}

impl Workspace {
    pub(super) fn inspect(&mut self, mode: Mode, w: &mut Window, c: &mut Context<Self>) {
        self.inspector = Inspector {
            active: Some(mode),
            restore: w.focused(c),
            ..Default::default()
        };
        self.focus.focus(w, c);
        c.notify();
        if mode != Mode::Structure {
            return;
        }
        let Some(doc) = self.session.current() else {
            return;
        };
        let path = doc.path.clone();
        let ticket = doc.ticket;
        let limits = preferences::parse(&self.session.prefs.limits).unwrap();
        let task = c.background_spawn(async move {
            page_validation::inspect_structure(path, &limits).map_err(|e| e.to_string())
        });
        c.spawn(async move |weak, c| {
            let tree = task.await;
            let _ = weak.update(c, |this, c| {
                if this.session.current().is_some_and(|d| d.ticket == ticket)
                    && this.inspector.active == Some(Mode::Structure)
                {
                    this.inspector.tree = Some(tree);
                    c.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn dismiss_inspector(&mut self, w: &mut Window, c: &mut Context<Self>) {
        let inspector = std::mem::take(&mut self.inspector);
        inspector
            .restore
            .unwrap_or_else(|| self.focus.clone())
            .focus(w, c);
        c.notify();
    }

    pub(super) fn inspection(&self, mode: Mode, cx: &Context<Self>) -> Div {
        let title = match mode {
            Mode::Rules(_) => tr("Implemented rules"),
            Mode::Metadata => tr("Document metadata"),
            Mode::Structure => tr("Logical structure"),
        };
        let mut top = row()
            .p_3()
            .justify_between()
            .child(theme::title(title))
            .child(
                button("back-inspector", tr("Back"))
                    .on_click(cx.listener(|this, _, w, c| this.dismiss_inspector(w, c))),
            );
        let state = &self.inspector;
        let start = state.page * CHUNK;
        let mut body = v_flex().p_4().gap_3();
        let total = match mode {
            Mode::Rules(profile) => {
                let mut profiles = row();
                for &p in Profile::all() {
                    profiles = profiles.child(
                        button(p.as_str(), p.to_string())
                            .selected(profile == p)
                            .toggled(profile == p)
                            .on_click(cx.listener(move |this, _, _, c| {
                                this.inspector.active = Some(Mode::Rules(p));
                                this.inspector.page = 0;
                                c.notify();
                            })),
                    );
                }
                let ids = catalogue(profile);
                let count = ids.clone().count();
                body=body.child(profiles).child(Label::new(format!("{profile} · {} implemented checks · {count} distinct ISO identifiers",profile.implemented_check_count())))
                    .child(Label::new(tr("This catalogue lists identifiers the engine can report. It does not show which tests ran on a particular document.")));
                for id in ids.skip(start).take(CHUNK) {
                    let mut line = v_flex()
                        .id(id)
                        .gap_1()
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .pt_2()
                        .child(
                            div()
                                .font_family(cx.theme().mono_font_family.clone())
                                .child(Label::new(id)),
                        );
                    if let Some((title, why)) = crate::explanations::explanation(id) {
                        line = line
                            .child(Label::new(title))
                            .child(div().text_sm().child(Label::new(why)));
                    }
                    body = body.child(line);
                }
                count
            }
            Mode::Metadata => {
                let mut count = 0;
                if let Some(report) = self
                    .session
                    .current()
                    .and_then(|d| d.run.as_ref())
                    .and_then(|r| r.result.as_ref().ok())
                {
                    body = body.child(Label::new(tr(
                        "Normalized document information and XMP fields retained by page.",
                    )));
                    for (ix, (key, value)) in report.document.metadata_fields().enumerate() {
                        count += 1;
                        if (start..start + CHUNK).contains(&ix) {
                            let mut text = value.chars().take(2048).collect::<String>();
                            if text.len() < value.len() {
                                text.push_str("… (truncated)");
                            }
                            body = body.child(
                                v_flex()
                                    .id(("metadata-entry", ix))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(Label::new(key.to_owned())),
                                    )
                                    .child(Label::new(text)),
                            );
                        }
                    }
                }
                if count == 0 {
                    body = body.child(Label::new(tr("No metadata fields available.")));
                }
                count
            }
            Mode::Structure => {
                let mut count = 0;
                match &state.tree {
                    None => body = body.child(Label::new(tr("Reading structure…"))),
                    Some(Err(message)) => body = body.child(Label::new(message.clone())),
                    Some(Ok(tree)) => {
                        if tree.truncated {
                            body = body.child(Label::new(tr(
                                "Structure truncated at the inspection limit.",
                            )));
                        }
                        if tree.entries.is_empty() {
                            body = body.child(Label::new(tr("No logical structure root found.")));
                        }
                        let mut hidden = None;
                        for (ix, node) in tree.entries.iter().enumerate() {
                            if hidden.is_some_and(|depth| node.depth > depth) {
                                continue;
                            }
                            let closed = state.collapsed.contains(&ix);
                            hidden = closed.then_some(node.depth);
                            count += 1;
                            if !(start..start + CHUNK).contains(&(count - 1)) {
                                continue;
                            }
                            let mut item = row().pl(rems(node.depth.min(12) as f32));
                            if tree
                                .entries
                                .get(ix + 1)
                                .is_some_and(|child| child.depth > node.depth)
                            {
                                item = item.child(
                                    button(
                                        ("branch", ix),
                                        if closed { tr("Expand") } else { tr("Collapse") },
                                    )
                                    .aria_expanded(!closed)
                                    .on_click(cx.listener(
                                        move |this, _, _, c| {
                                            if !this.inspector.collapsed.remove(&ix) {
                                                this.inspector.collapsed.insert(ix);
                                            }
                                            c.notify();
                                        },
                                    )),
                                );
                            }
                            if !node.role.is_empty() {
                                item = item.child(Label::new(node.role.clone()));
                            }
                            if let Some((n, g)) = node.object {
                                item = item.child(Label::new(format!("Object {n} {g} R")));
                            }
                            if let Some(id) = node.marked_content_id {
                                item = item.child(Label::new(format!("MCID {id}")));
                            }
                            if node.repeated {
                                item = item.child(Label::new(tr("Repeated reference")));
                            }
                            if node.role.is_empty() && node.marked_content_id.is_none() {
                                item = item.child(Label::new(tr("Role unavailable")));
                            }
                            body = body.child(
                                item.id(("node", ix))
                                    .role(Role::TreeItem)
                                    .aria_level(node.depth + 1),
                            );
                        }
                    }
                }
                count
            }
        };
        if total > CHUNK {
            top = top.child(Label::new(format!(
                "{}–{} of {total}",
                start + 1,
                (start + CHUNK).min(total)
            )));
            for (id, label, next) in [
                ("before", tr("Previous"), state.page.checked_sub(1)),
                (
                    "after",
                    tr("Next"),
                    Some(state.page + 1).filter(|n| n * CHUNK < total),
                ),
            ] {
                if let Some(n) = next {
                    top = top.child(button(id, label).on_click(cx.listener(
                        move |this, _, _, c| {
                            this.inspector.page = n;
                            c.notify();
                        },
                    )));
                }
            }
        }
        v_flex().flex_1().min_h_0().child(top).child(
            v_flex()
                .flex_1()
                .min_h_0()
                .bg(cx.theme().group_box)
                .child(body)
                .id(("inspect-content", start))
                .overflow_y_scrollbar(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Profile, catalogue};
    #[test]
    fn distinguishes_unicode_and_tagged_catalogues() {
        for &p in Profile::all() {
            assert!(catalogue(p).count() > 50);
        }
        let unicode = "ISO 19005-2:2011:6.2.11.7.2:1";
        let tagged = "ISO 19005-2:2011:6.7.2.2:1";
        assert!(catalogue(Profile::PdfA2a).any(|id| id == tagged));
        assert!(!catalogue(Profile::PdfA2u).any(|id| id == tagged));
        assert!(catalogue(Profile::PdfA2u).any(|id| id == unicode));
        assert!(!catalogue(Profile::PdfA2b).any(|id| id == unicode));
        assert!(catalogue(Profile::PdfUa1).all(|id| id.starts_with("ISO 14289-1:2014:")));
    }
}
