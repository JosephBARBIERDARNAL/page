use super::*;
use gpui_kit::{
    assets::IconName as Glyph,
    component::{Disableable, Icon},
};
use page_validation::{ValidationFailure, ValidationReport};
use std::collections::{BTreeMap, HashMap, HashSet};

const GROUPS: usize = 12;
const LOCATIONS: usize = 20;

pub(super) struct Explorer {
    pub search: Entity<InputState>,
    pub page: Entity<InputState>,
    category: Option<String>,
    by_page: bool,
    expanded: HashSet<String>,
    offsets: HashMap<String, usize>,
    cursor: Option<usize>,
    active: FocusHandle,
    anchor: Option<ScrollAnchor>,
    start: usize,
    properties: bool,
    compare: bool,
}

struct Group<'a> {
    label: String,
    findings: Vec<&'a ValidationFailure>,
}

impl Explorer {
    pub fn new(w: &mut Window, c: &mut Context<Workspace>) -> Self {
        Self {
            search: c.new(|c| InputState::new(w, c).placeholder(tr("Search findings or ISO IDs"))),
            page: c.new(|c| InputState::new(w, c).placeholder("Page")),
            category: None,
            by_page: false,
            expanded: HashSet::new(),
            offsets: HashMap::new(),
            cursor: None,
            active: c.focus_handle().tab_stop(true),
            anchor: None,
            start: 0,
            properties: false,
            compare: false,
        }
    }
    pub fn rewind(&mut self) {
        self.start = 0;
        self.cursor = None;
        self.anchor = None;
        self.offsets.clear();
    }
    pub fn reset(&mut self, w: &mut Window, c: &mut Context<Workspace>) {
        self.search.update(c, |s, c| s.set_value("", w, c));
        self.page.update(c, |s, c| s.set_value("", w, c));
        self.category = None;
        self.by_page = false;
        self.expanded.clear();
        self.rewind();
    }
    fn groups<'a>(&self, report: &'a ValidationReport, cx: &App) -> Vec<Group<'a>> {
        let query = self.search.read(cx).value().trim().to_lowercase();
        let number = self.page.read(cx).value();
        let page = (!number.is_empty()).then(|| number.parse::<usize>().unwrap_or(0));
        let mut rules = BTreeMap::<String, Vec<_>>::new();
        let mut pages = BTreeMap::<Option<usize>, Vec<_>>::new();
        for f in &report.failures {
            if self
                .category
                .as_ref()
                .is_some_and(|cat| *cat != f.category.to_string())
                || (!query.is_empty()
                    && !f.message.to_lowercase().contains(&query)
                    && !f.rule_id.to_lowercase().contains(&query)
                    && !crate::explanations::explanation(&f.rule_id)
                        .is_some_and(|(title, _)| title.to_lowercase().contains(&query)))
            {
                continue;
            }
            if !self.by_page {
                if page.is_none_or(|p| f.locations.iter().any(|l| l.page_numbers.contains(&p))) {
                    rules.entry(f.rule_id.clone()).or_default().push(f);
                }
            } else {
                let mut known = HashSet::new();
                if f.locations.is_empty() {
                    known.insert(None);
                }
                for loc in &f.locations {
                    if loc.page_numbers.is_empty() {
                        known.insert(None);
                    }
                    known.extend(loc.page_numbers.iter().copied().map(Some));
                }
                for p in known {
                    if page.is_none() || page == p {
                        pages.entry(p).or_default().push(f);
                    }
                }
            }
        }
        if self.by_page {
            pages
                .into_iter()
                .map(|(p, findings)| Group {
                    label: p.map_or_else(|| tr("No known page").into(), |n| format!("Page {n}")),
                    findings,
                })
                .collect()
        } else {
            rules
                .into_iter()
                .map(|(label, findings)| Group { label, findings })
                .collect()
        }
    }
}

pub(super) fn status_icon(status: Status, cx: &App) -> Icon {
    let (glyph, color) = match status {
        Status::Passed => (Glyph::CircleCheck, cx.theme().success),
        Status::Error | Status::Failed => (Glyph::CircleX, cx.theme().danger),
        Status::NeedsProfile => (Glyph::CircleAlert, cx.theme().warning),
        Status::Validating => (Glyph::Loader, cx.theme().ring),
        Status::Cancelled => (Glyph::Ban, cx.theme().muted_foreground),
        _ => (Glyph::Clock, cx.theme().muted_foreground),
    };
    Icon::new(glyph).text_color(color)
}

impl Workspace {
    pub(super) fn navigate(&mut self, back: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(report) = self
            .session
            .current()
            .and_then(|d| d.run.as_ref())
            .and_then(|r| r.result.as_ref().ok())
        else {
            return;
        };
        let groups = self.explorer.groups(report, cx);
        let count = groups.len();
        if count == 0 {
            return;
        }
        let ix = match (self.explorer.cursor, back) {
            (None, false) => 0,
            (None, true) => count - 1,
            (Some(n), false) => (n + 1) % count,
            (Some(n), true) => (n + count - 1) % count,
        };
        self.batch.visible = false;
        self.explorer.cursor = Some(ix);
        self.explorer.active.focus(w, cx);
        let anchor = ScrollAnchor::for_handle(self.preview.results_scroll.clone());
        anchor.scroll_to(w, cx);
        self.explorer.anchor = Some(anchor);
        self.explorer.start = ix;
        self.explorer.expanded.insert(groups[ix].label.clone());
        cx.notify();
    }

    fn copy(&mut self, id: Option<&str>, cx: &mut Context<Self>) {
        if let Some(run) = self.session.current().and_then(|d| d.run.as_ref()) {
            cx.write_to_clipboard(ClipboardItem::new_string(export::text(
                run,
                self.session.prefs.private,
                id,
            )));
            self.notice = if id.is_some() {
                tr("Finding copied.")
            } else {
                tr("Report copied.")
            }
            .into();
            cx.notify();
        }
    }

    pub(super) fn results(&self, cx: &Context<Self>) -> impl IntoElement {
        let doc = self.session.current().expect("selected document");
        let status = doc.status;
        let path = doc.path.clone();
        let reveal = path.clone();
        let mut actions = row()
            .child(
                button("properties", "Document")
                    .selected(self.explorer.properties)
                    .toggled(self.explorer.properties)
                    .on_click(cx.listener(|this, _, _, c| {
                        this.explorer.properties = !this.explorer.properties;
                        c.notify();
                    })),
            )
            .child(
                button("close", tr("Close"))
                    .on_click(cx.listener(|this, _, w, c| this.close(false, w, c))),
            );
        if doc.run.is_some() {
            actions = actions.child(
                button("copy", tr("Copy report"))
                    .on_click(cx.listener(|this, _, _, c| this.copy(None, c))),
            );
        }
        let comparison = doc
            .previous
            .as_ref()
            .zip(doc.run.as_ref())
            .filter(|(a, b)| a.result.is_ok() && b.result.is_ok() && a.profile() == b.profile());
        if comparison.is_some() {
            actions = actions.child(
                button("compare", tr("Compare"))
                    .selected(self.explorer.compare)
                    .toggled(self.explorer.compare)
                    .on_click(cx.listener(|this, _, _, c| {
                        this.explorer.compare = !this.explorer.compare;
                        c.notify();
                    })),
            );
        }
        let mut body = v_flex().p_5().gap_3().child(
            row()
                .justify_between()
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(Label::new(doc.name())),
                )
                .child(actions),
        );
        if self.explorer.compare
            && let Some((a, b)) = comparison
        {
            body = body.child(
                v_flex().text_sm().gap_1().children(
                    crate::comparison::summary(a, b)
                        .unwrap_or_else(|| {
                            vec![
                                tr("Comparison requires two completed checks of the same profile.")
                                    .into(),
                            ]
                        })
                        .into_iter()
                        .enumerate()
                        .map(|(ix, text)| Label::new(text).id(("comparison", ix))),
                ),
            );
        }
        if self.explorer.properties {
            let mut props = v_flex()
                .gap_2()
                .text_sm()
                .child(Label::new(path.display().to_string()));
            let mut profiles = row().child(Label::new(tr("Add a separate check")));
            for &profile in Profile::all() {
                if self
                    .session
                    .docs
                    .iter()
                    .any(|d| d.path == doc.path && d.profile == Some(profile))
                {
                    continue;
                }
                profiles = profiles.child(
                    button(format!("add-{}", profile.as_str()), profile.to_string()).on_click(
                        cx.listener(move |this, _, w, c| {
                            this.session.add_profile(profile);
                            this.reset(w, c);
                            this.pump(w, c);
                        }),
                    ),
                );
            }
            props = props.child(profiles);
            if let Some(run) = &doc.run {
                props = props.child(Label::new(
                    run.bytes
                        .map_or_else(|| tr("Size unavailable").into(), |s| format!("{s} bytes")),
                ));
                if let Ok(r) = &run.result {
                    props = props.child(
                        row()
                            .child(button("metadata", tr("Metadata")).on_click(
                                cx.listener(|this, _, w, c| this.inspect(Mode::Metadata, w, c)),
                            ))
                            .child(button("structure", "Structure").on_click(
                                cx.listener(|this, _, w, c| this.inspect(Mode::Structure, w, c)),
                            )),
                    );
                    let d = &r.document;
                    props = props.child(Label::new(format!(
                        "PDF {} · {} pages · {} objects · {}",
                        d.version,
                        d.page_count,
                        d.object_count,
                        if d.encrypted {
                            tr("Encrypted")
                        } else {
                            tr("Unencrypted")
                        }
                    )));
                } else {
                    props = props.child(Label::new(tr("PDF properties unavailable")));
                }
            }
            body = body.child(
                props.child(
                    row()
                        .child(
                            button("viewer", tr("Open in viewer"))
                                .disabled(
                                    !path
                                        .extension()
                                        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf")),
                                )
                                .on_click(move |_, _, cx| cx.open_with_system(&path)),
                        )
                        .child(
                            button("reveal", tr("Reveal in folder"))
                                .on_click(move |_, _, cx| cx.reveal_path(&reveal)),
                        ),
                ),
            );
        }
        let mut heading = row()
            .child(status_icon(status, cx))
            .child(theme::title(tr(status.label())));
        if let Some(run) = &doc.run {
            if let Some(profile) = run.profile() {
                heading = heading.child(Label::new(format!(
                    "{profile} · {}",
                    if run.requested.is_some() {
                        tr("Manual")
                    } else {
                        tr("Detected")
                    }
                )));
            }
            body = body.child(heading);
            match &run.result {
                Ok(report) => {
                    let r = report.rules;
                    let elapsed = run.elapsed.as_secs_f64() * 1000.;
                    body = body.child(
                        Label::new(if i18n::french() {
                            format!(
                                "{} échec{} sur {} règles · {} réussites · {elapsed:.1} ms",
                                r.failed,
                                if r.failed > 1 { "s" } else { "" },
                                r.total,
                                r.passed
                            )
                        } else {
                            format!(
                                "{} of {} rules failed · {} passed · {elapsed:.1} ms",
                                r.failed, r.total, r.passed
                            )
                        })
                        .id("rule-counts"),
                    );
                    if report.is_compliant {
                        body = body.child(Label::new(tr("All implemented checks passed.")));
                    }
                    if report.profile == Profile::PdfUa1 {
                        body = body.child(div().text_sm().child(Label::new(tr(
                            "Automated checks alone cannot establish full accessibility.",
                        ))));
                    }
                    if !report.failures.is_empty() {
                        body = body.child(self.findings(report, cx));
                    }
                }
                Err((kind, json)) => {
                    if let Some(e) = &json.error {
                        body = body.child(
                            Label::new(format!("{} · {}", e.rule_id, e.message))
                                .id("validation-error"),
                        );
                    }
                    body=body.child(Label::new(match kind {
                        ValidationErrorKind::Profile=>tr("Choose PDF/UA for accessibility or PDF/A for archiving, then validate again."),
                        ValidationErrorKind::Parser=>tr("The parser rejected this PDF. Reopen a readable copy."),
                        ValidationErrorKind::SafetyLimit=>tr("Review safety limits in Settings before retrying."),
                        ValidationErrorKind::InputIo=>tr("Check that the file is available and readable, then reopen it."),
                        _=>tr("Reopen the file to retry."),
                    }));
                    if *kind == ValidationErrorKind::Profile {
                        body = body.child(self.retry(cx));
                    }
                }
            }
        } else {
            body = body.child(heading);
            match status {
                Status::Pending => {
                    body = body.child(button("cancel", tr("Cancel pending check")).on_click(
                        cx.listener(|this, _, _, c| {
                            this.session.cancel();
                            c.notify();
                        }),
                    ))
                }
                Status::Stale => {
                    body = body.child(Label::new(if doc.stamp.is_none() {
                        tr("File missing or inaccessible. Reopen it from its new location.")
                    } else {
                        tr("The file changed. Revalidate to see current results.")
                    }))
                }
                Status::Ready | Status::Cancelled => body = body.child(self.retry(cx)),
                Status::Validating => {
                    body = body.child(Label::new(tr("Checking the document locally…")))
                }
                _ => {}
            }
        }
        v_flex()
            .size_full()
            .min_h_0()
            .min_w_0()
            .bg(cx.theme().group_box)
            .child(body.flex_none())
            .id(("results", doc.id))
            .overflow_y_scroll()
            .track_scroll(&self.preview.results_scroll)
            .vertical_scrollbar(&self.preview.results_scroll)
    }

    fn retry(&self, cx: &Context<Self>) -> Div {
        row()
            .child(
                div().w(rems(11.)).child(
                    Select::new(&self.retry_profile)
                        .id("retry-profile")
                        .accessibility_label(tr("Choose profile to retry")),
                ),
            )
            .child(
                Button::new("retry")
                    .primary()
                    .label(tr("Validate"))
                    .on_click(cx.listener(|this, _, w, c| this.validate(w, c))),
            )
    }

    fn findings(&self, report: &ValidationReport, cx: &Context<Self>) -> Div {
        let explorer = &self.explorer;
        let groups = explorer.groups(report, cx);
        let count = groups.len();
        let mut filters = row()
            .child(
                div().flex_1().min_w(rems(12.)).child(
                    Input::new(&explorer.search)
                        .id("search")
                        .aria_label(tr("Search findings"))
                        .cleanable(true),
                ),
            )
            .child(
                div().w_20().child(
                    Input::new(&explorer.page)
                        .aria_label(tr("Filter by page number"))
                        .cleanable(true),
                ),
            );
        for category in report
            .failures
            .iter()
            .map(|f| f.category)
            .collect::<std::collections::BTreeSet<_>>()
        {
            let label = category.to_string();
            filters = filters.child(
                button(format!("category-{label}"), label.clone())
                    .selected(explorer.category.as_ref() == Some(&label))
                    .toggled(explorer.category.as_ref() == Some(&label))
                    .on_click(cx.listener(move |this, _, _, c| {
                        let e = &mut this.explorer;
                        e.category = (e.category.as_ref() != Some(&label)).then(|| label.clone());
                        e.rewind();
                        c.notify();
                    })),
            );
        }
        let tools = row()
            .child(
                button("reset", tr("Reset filters"))
                    .on_click(cx.listener(|this, _, w, c| this.explorer.reset(w, c))),
            )
            .child(
                button(
                    "group",
                    if explorer.by_page {
                        tr("Group by rule")
                    } else {
                        tr("Group by page")
                    },
                )
                .on_click(cx.listener(|this, _, _, c| {
                    this.explorer.by_page = !this.explorer.by_page;
                    this.explorer.rewind();
                    c.notify();
                })),
            )
            .child(
                button("expand", tr("Expand all")).on_click(cx.listener(|this, _, _, c| {
                    if let Some(r) = this
                        .session
                        .current()
                        .and_then(|d| d.run.as_ref())
                        .and_then(|r| r.result.as_ref().ok())
                    {
                        this.explorer.expanded = this
                            .explorer
                            .groups(r, c)
                            .into_iter()
                            .map(|g| g.label)
                            .collect();
                        c.notify();
                    }
                })),
            )
            .child(
                button("collapse", tr("Collapse all")).on_click(cx.listener(|this, _, _, c| {
                    this.explorer.expanded.clear();
                    c.notify();
                })),
            )
            .child(
                button("prev", tr("Previous"))
                    .on_click(cx.listener(|this, _, w, c| this.navigate(true, w, c))),
            )
            .child(
                button("next", tr("Next"))
                    .on_click(cx.listener(|this, _, w, c| this.navigate(false, w, c))),
            );
        let mut list = v_flex().gap_2().child(filters).child(tools);
        if count == 0 {
            return list.child(Label::new(tr("No matching findings.")));
        }
        let start = explorer.start.min(count - 1);
        for (ix, group) in groups.into_iter().enumerate().skip(start).take(GROUPS) {
            let label = group.label;
            let open = explorer.expanded.contains(&label);
            let key = label.clone();
            let title = if explorer.by_page {
                format!("{label} · {} findings", group.findings.len())
            } else {
                crate::explanations::explanation(&group.findings[0].rule_id).map_or_else(
                    || group.findings[0].message.clone(),
                    |(title, _)| title.into(),
                )
            };
            let mut section = v_flex()
                .id(format!("section-{label}"))
                .when(explorer.cursor == Some(ix), |d| {
                    d.anchor_scroll(explorer.anchor.clone())
                })
                .gap_2()
                .py_2()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(
                    row()
                        .child(
                            button(
                                format!("group-{label}"),
                                if open { tr("Collapse") } else { tr("Expand") },
                            )
                            .icon(if open {
                                IconName::ChevronDown
                            } else {
                                IconName::ChevronRight
                            })
                            .aria_expanded(open)
                            .accessibility_label(format!(
                                "{} {title}",
                                if open { tr("Collapse") } else { tr("Expand") }
                            ))
                            .when(explorer.cursor == Some(ix), |b| {
                                b.track_focus(&explorer.active)
                            })
                            .selected(explorer.cursor == Some(ix))
                            .on_click(cx.listener(
                                move |this, _, _, c| {
                                    let e = &mut this.explorer;
                                    e.cursor = Some(ix);
                                    if !e.expanded.remove(&key) {
                                        e.expanded.insert(key.clone());
                                    }
                                    c.notify();
                                },
                            )),
                        )
                        .child(div().flex_1().min_w_0().child(title)),
                );
            if !explorer.by_page && !open {
                let f = group.findings[0];
                section = section.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(Label::new(format!(
                            "{} · {}",
                            f.rule_id,
                            match f.locations.as_slice() {
                                [] => tr("No object location").into(),
                                [one] if one.page_numbers.len() > 3 => format!(
                                    "Object {} {} R · {} pages",
                                    one.object_number,
                                    one.generation,
                                    one.page_numbers.len()
                                ),
                                [one] => one.to_string(),
                                many => format!("{} objects", many.len()),
                            }
                        ))),
                );
            }
            if open {
                for (i, f) in group.findings.into_iter().enumerate() {
                    section = section.child(self.detail(f, &format!("{label}-{i}"), cx));
                }
            }
            list = list.child(section);
        }
        if count > GROUPS || start > 0 {
            let mut nav = row().child(Label::new(format!(
                "{}–{} of {count}",
                start + 1,
                (start + GROUPS).min(count)
            )));
            if start > 0 {
                nav = nav.child(
                    button("earlier", tr("Earlier groups")).on_click(cx.listener(
                        move |this, _, _, c| {
                            this.explorer.start = start.saturating_sub(GROUPS);
                            c.notify();
                        },
                    )),
                );
            }
            if start + GROUPS < count {
                nav = nav.child(button("more", tr("More groups")).on_click(cx.listener(
                    move |this, _, _, c| {
                        this.explorer.start = start + GROUPS;
                        c.notify();
                    },
                )));
            }
            list = list.child(nav);
        }
        list
    }

    fn detail(&self, f: &ValidationFailure, group: &str, cx: &Context<Self>) -> impl IntoElement {
        let key = format!("{group}-{}", f.rule_id);
        let id = f.rule_id.clone();
        let mut detail = v_flex()
            .id(format!("detail-{key}"))
            .gap_2()
            .text_sm()
            .child(
                row()
                    .child(
                        div()
                            .font_family(cx.theme().mono_font_family.clone())
                            .child(Label::new(id.clone())),
                    )
                    .child(Label::new(f.category.to_string()))
                    .child(
                        button(format!("copy-{key}"), tr("Copy finding"))
                            .on_click(cx.listener(move |this, _, _, c| this.copy(Some(&id), c))),
                    ),
            )
            .child(Label::new(f.message.clone()).id("diagnostic"));
        if let Some((_, why)) = crate::explanations::explanation(&f.rule_id) {
            detail = detail.child(Label::new(why));
        }
        if f.locations.is_empty() {
            return detail.child(Label::new(tr("No object location available.")));
        }
        if f.locations.len() > 1 {
            detail = detail.child(Label::new(tr(
                "The diagnostic may describe only the first occurrence.",
            )));
        }
        let offset = self.explorer.offsets.get(&key).copied().unwrap_or_default();
        for l in f.locations.iter().skip(offset).take(LOCATIONS) {
            let object = format!("{} {} R", l.object_number, l.generation);
            let mut location = row()
                .child(Label::new(format!("Object {object}")).id(format!("object-{key}-{object}")));
            let pages_key = format!("{key}-{object}");
            let first = self
                .explorer
                .offsets
                .get(&pages_key)
                .copied()
                .unwrap_or_default();
            for &n in l.page_numbers.iter().skip(first).take(12) {
                location = location.child(
                    button(format!("goto-{pages_key}-{n}"), format!("Page {n}"))
                        .on_click(cx.listener(move |this, _, w, c| this.show_page(n, w, c))),
                );
            }
            for (label, next) in [
                (tr("Previous pages"), first.checked_sub(12)),
                (
                    tr("More pages"),
                    Some(first + 12).filter(|n| *n < l.page_numbers.len()),
                ),
            ] {
                if let Some(n) = next {
                    let pages_key = pages_key.clone();
                    location =
                        location.child(button(format!("pages-{pages_key}-{n}"), label).on_click(
                            cx.listener(move |this, _, _, c| {
                                this.explorer.offsets.insert(pages_key.clone(), n);
                                c.notify();
                            }),
                        ));
                }
            }
            detail = detail.child(location);
        }
        for (label, next) in [
            (tr("Previous objects"), offset.checked_sub(LOCATIONS)),
            (
                tr("More objects"),
                Some(offset + LOCATIONS).filter(|n| *n < f.locations.len()),
            ),
        ] {
            if let Some(n) = next {
                let key = key.clone();
                detail = detail.child(button(format!("{key}-{n}"), label).on_click(cx.listener(
                    move |this, _, _, c| {
                        this.explorer.offsets.insert(key.clone(), n);
                        c.notify();
                    },
                )));
            }
        }
        detail
    }
}
