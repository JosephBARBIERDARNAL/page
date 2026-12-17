use crate::{
    export,
    preferences::{self, Preferences},
    session::{Session, Status},
    theme,
};
use gpui_kit::{
    component::{
        ActiveTheme, IconName, IndexPath, Selectable, Sizable,
        button::{Button, ButtonVariants},
        h_flex,
        input::{Input, InputEvent, InputState},
        scroll::ScrollableElement,
        select::{Select, SelectEvent, SelectState},
        v_flex,
    },
    prelude::*,
    *,
};
use page_validation::{ValidationErrorKind, ValidationProfile as Profile};
use std::path::PathBuf;
mod inspector;
use inspector::Mode;
mod batch;
mod preview;
mod results;
mod settings;
use results::Explorer;
use settings::Settings;

actions!(
    page,
    [
        Open, Revalidate, Find, Export, Close, Options, Next, Previous, Dismiss, Quit
    ]
);

pub fn commands(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-o"
            } else {
                "ctrl-o"
            },
            Open,
            None,
        ),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-r"
            } else {
                "ctrl-r"
            },
            Revalidate,
            None,
        ),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-f"
            } else {
                "ctrl-f"
            },
            Find,
            None,
        ),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-e"
            } else {
                "ctrl-e"
            },
            Export,
            None,
        ),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-w"
            } else {
                "ctrl-w"
            },
            Close,
            None,
        ),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-,"
            } else {
                "ctrl-,"
            },
            Options,
            None,
        ),
        KeyBinding::new("f3", Next, None),
        KeyBinding::new("shift-f3", Previous, None),
        KeyBinding::new("escape", Dismiss, None),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-q"
            } else {
                "ctrl-q"
            },
            Quit,
            None,
        ),
    ]);
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.set_menus([
        Menu::new("page").items([
            MenuItem::action("Settings…", Options),
            MenuItem::action("Quit page", Quit),
        ]),
        Menu::new("File").items([
            MenuItem::action("Open PDFs…", Open),
            MenuItem::action("Revalidate", Revalidate),
            MenuItem::action("Export…", Export),
            MenuItem::action("Close document", Close),
        ]),
        Menu::new("Findings").items([
            MenuItem::action("Search", Find),
            MenuItem::action("Next finding", Next),
            MenuItem::action("Previous finding", Previous),
        ]),
    ]);
}

type Choice = Entity<SelectState<Vec<String>>>;

fn profile_label(profile: Option<Profile>) -> String {
    profile.map_or_else(|| "Auto-detect".into(), |p| p.to_string())
}

fn choice(values: Vec<String>, value: String, window: &mut Window, cx: &mut App) -> Choice {
    let selected = values.iter().position(|v| v == &value).map(IndexPath::new);
    cx.new(|cx| SelectState::new(values, selected, window, cx))
}

fn profiles(value: Option<Profile>, window: &mut Window, cx: &mut App) -> Choice {
    choice(
        std::iter::once(profile_label(None))
            .chain(Profile::all().iter().map(ToString::to_string))
            .collect(),
        profile_label(value),
        window,
        cx,
    )
}

fn row() -> Div {
    h_flex().flex_wrap().gap_2()
}
fn button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id).small().ghost().label(label)
}

pub struct Workspace {
    session: Session,
    polling: bool,
    batch: batch::Batch,
    inspector: inspector::Inspector,
    focus: FocusHandle,
    profile: Choice,
    retry_profile: Choice,
    opening_profile: Option<Profile>,
    settings: Option<Settings>,
    explorer: Explorer,
    preview: preview::Preview,
    notice: String,
    _subscriptions: Vec<Subscription>,
}

impl Workspace {
    pub fn new(prefs: Preferences, window: &mut Window, cx: &mut Context<Self>) -> Self {
        theme::apply(&prefs, window, cx);
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let profile = profiles(prefs.profile, window, cx);
        let retry_profile = profiles(prefs.profile, window, cx);
        let explorer = Explorer::new(window, cx);
        let subscriptions = vec![
            cx.on_text_scale_factor_change({
                let weak = cx.weak_entity();
                move |cx| {
                    let scale = cx.text_scale_factor();
                    let _ = weak.update(cx, |this, c| {
                        gpui_kit::component::Theme::update(c, |t| {
                            t.font_size = px(f32::from(this.session.prefs.font) * scale)
                        })
                    });
                }
            }),
            cx.observe_window_appearance(window, |this, window, cx| {
                theme::apply(&this.session.prefs, window, cx)
            }),
            cx.subscribe_in(&profile, window, Self::profile_changed),
            cx.subscribe_in(&retry_profile, window, Self::profile_changed),
            cx.subscribe_in(&explorer.search, window, |this, _, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.explorer.rewind();
                    cx.notify();
                }
            }),
            cx.subscribe_in(&explorer.page, window, |this, _, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.explorer.rewind();
                    cx.notify();
                }
            }),
        ];
        let opening_profile = prefs.profile;
        let mut session = Session::default();
        session.prefs = prefs;
        Self {
            session,
            polling: false,
            batch: Default::default(),
            inspector: Default::default(),
            focus,
            profile,
            retry_profile,
            opening_profile,
            settings: None,
            explorer,
            preview: Default::default(),
            notice: String::new(),
            _subscriptions: subscriptions,
        }
    }

    fn profile_changed(
        &mut self,
        _state: &Choice,
        event: &SelectEvent<Vec<String>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SelectEvent::Confirm(Some(value)) = event else {
            return;
        };
        let selected = value.parse().ok();
        if let Some(doc) = self.session.current() {
            if doc.profile != selected {
                if let Some(other) = self
                    .session
                    .docs
                    .iter()
                    .find(|d| d.path == doc.path && d.profile == selected)
                {
                    self.session.selected = Some(other.id);
                } else {
                    self.session.request(doc.id, selected, false);
                }
                self.reset(window, cx);
            }
        } else {
            self.opening_profile = selected;
        }
        cx.notify();
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let profile = self
            .session
            .current()
            .map_or(self.opening_profile, |d| d.profile);
        for field in [&self.profile, &self.retry_profile] {
            field.update(cx, |s, cx| {
                s.set_selected_value(&profile_label(profile), window, cx)
            });
        }
        self.inspector = Default::default();
        self.explorer.reset(window, cx);
        self.load_preview(window, cx);
        self.notice.clear();
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub fn open(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        if paths.is_empty() {
            return;
        }
        let default = self.session.prefs.profile;
        self.session.prefs.profile = self.opening_profile;
        self.session.open(paths);
        self.batch.visible = false;
        self.session.prefs.profile = default;
        if self.settings.is_some() {
            self.dismiss(window, cx);
        }
        self.reset(window, cx);
        if self.session.prefs.remember && self.session.prefs.save().is_err() {
            self.notice = "Couldn’t save recent files.".into();
        }
        self.pump(window, cx);
    }

    fn pump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        while let Some(check) = self.session.dispatch() {
            let ticket = check.ticket;
            let task = cx.background_spawn(async move { check.validate() });
            cx.spawn_in(window, async move |weak, cx| {
                let run = task.await;
                let _ = weak.update_in(cx, |this, window, cx| {
                    this.session.finish(ticket, run);
                    this.load_preview(window, cx);
                    this.pump(window, cx);
                });
            })
            .detach();
        }
        cx.notify();
    }

    fn validate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.batch.visible {
            return self.validate_selection(window, cx);
        }
        if let Some(doc) = self.session.current() {
            self.session.request(doc.id, doc.profile, true);
            self.reset(window, cx);
            self.pump(window, cx);
        }
    }

    fn pick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Open PDFs".into()),
        });
        cx.spawn_in(window, async move |weak, cx| {
            let picked = prompt.await;
            let _ = weak.update_in(cx, |this, window, cx| match picked {
                Ok(Ok(Some(paths))) => this.open(paths, window, cx),
                Ok(Ok(None)) => {}
                _ => {
                    this.notice = "Couldn’t open the file picker.".into();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let docs: Vec<_> = if self.batch.visible {
            self.session
                .docs
                .iter()
                .filter(|d| self.batch.selected.is_empty() || self.batch.selected.contains(&d.id))
                .collect()
        } else {
            self.session.current().into_iter().collect()
        };
        let runs: Vec<_> = docs.iter().filter_map(|d| d.run.clone()).collect();
        if runs.len() != docs.len() || runs.is_empty() {
            self.notice = "Validate all chosen files before exporting.".into();
            cx.notify();
            return;
        }
        let run = &runs[0];
        let prefs = &self.session.prefs;
        let (format, private) = (prefs.format, prefs.private);
        let dir = prefs
            .directory
            .as_deref()
            .or(run.path.parent())
            .unwrap_or_else(|| std::path::Path::new("."));
        let prompt = cx.prompt_for_new_path(
            dir,
            Some(&format!(
                "{}.{}",
                if runs.len() > 1 {
                    "page-batch".into()
                } else {
                    export::name(run, true)
                },
                format.extension()
            )),
        );
        cx.spawn_in(window, async move |weak, cx| {
            let message = match prompt.await {
                Ok(Ok(Some(path))) => {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            export::render(
                                &runs.iter().map(AsRef::as_ref).collect::<Vec<_>>(),
                                format,
                                private,
                            )
                            .and_then(|s| export::save(&path, &s))
                        })
                        .await;
                    match result {
                        Ok(()) => "Report saved.".into(),
                        Err(e) => format!("Couldn’t save report. Choose a new filename. {e}"),
                    }
                }
                Ok(Ok(None)) => return,
                _ => "Couldn’t open save dialog.".into(),
            };
            let _ = weak.update(cx, |this, cx| {
                this.notice = message;
                cx.notify();
            });
        })
        .detach();
    }

    fn close(&mut self, all: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.session.close(all);
        self.batch
            .selected
            .retain(|id| self.session.docs.iter().any(|d| d.id == *id));
        self.batch.visible = false;
        self.reset(window, cx);
    }
}
impl Workspace {
    fn open_button(&self, cx: &Context<Self>) -> Button {
        Button::new("open")
            .icon(IconName::FolderOpen)
            .label("Open PDFs…")
            .primary()
            .on_click(cx.listener(|this, _, w, c| this.pick(w, c)))
    }
    fn profile_select(&self) -> impl IntoElement {
        div().w(rems(11.)).flex_none().child(
            Select::new(&self.profile)
                .id("profile")
                .accessibility_label("Validation profile"),
        )
    }

    fn home(&self, cx: &Context<Self>) -> Div {
        v_flex()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .gap_5()
            .child(theme::logo(cx))
            .child(
                v_flex()
                    .items_center()
                    .gap_2()
                    .child(theme::title("Drop PDFs here"))
                    .child(
                        div()
                            .text_color(cx.theme().muted_foreground)
                            .child("All processing happens locally."),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .justify_center()
                    .child(self.profile_select())
                    .child(self.open_button(cx)),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("PDF/UA for accessibility · PDF/A for archiving"),
            )
            .child(self.folder_button(cx))
    }

    fn sidebar(&self, cx: &Context<Self>) -> Div {
        let docs = &self.session.docs;
        let list = uniform_list(
            "files",
            docs.len(),
            cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                range
                    .map(|ix| {
                        let d = &this.session.docs[ix];
                        let id = d.id;
                        let path = d.path.display().to_string();
                        let label = format!("{} · {}", d.name(), d.status.label());
                        v_flex()
                            .px_2()
                            .py_1()
                            .child(
                                button(("file", id), d.name())
                                    .w_full()
                                    .selected(Some(id) == this.session.selected)
                                    .accessibility_label(format!("{label} · {path}"))
                                    .tooltip(path.clone())
                                    .on_click(cx.listener(move |this, _, w, c| {
                                        this.session.selected = Some(id);
                                        if w.viewport_size().width < w.rem_size() * 46. {
                                            this.session.sidebar = false;
                                        }
                                        this.reset(w, c);
                                    })),
                            )
                            .child(div().px_2().text_xs().truncate().child(path))
                            .child(div().px_2().text_sm().child(format!(
                                "{} · {}",
                                d.status.label(),
                                profile_label(d.profile)
                            )))
                    })
                    .collect()
            }),
        )
        .flex_1()
        .min_h_0();
        v_flex()
            .bg(cx.theme().sidebar)
            .w(rems(14.))
            .border_r_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .p_3()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Documents"),
            )
            .child(list)
            .child(
                button("clear", "Clear session")
                    .on_click(cx.listener(|this, _, w, c| this.close(true, w, c))),
            )
    }

    fn status(&self, cx: &Context<Self>) -> impl IntoElement {
        let docs = &self.session.docs;
        let done = docs.iter().filter(|d| d.run.is_some()).count();
        let passed = docs.iter().filter(|d| d.status == Status::Passed).count();
        let failed = docs.iter().filter(|d| d.status == Status::Failed).count();
        let documents = docs
            .iter()
            .map(|d| &d.path)
            .collect::<std::collections::HashSet<_>>()
            .len();
        let summary = format!(
            "{documents} documents · {done} of {} checks completed · {passed} passed · {failed} failed · {} errors",
            docs.len(),
            done - passed - failed
        );
        let announce = if docs
            .iter()
            .any(|d| matches!(d.status, Status::Validating | Status::Pending))
        {
            "Validating batch".into()
        } else if let [doc] = docs.as_slice() {
            format!("{} · {}", doc.name(), doc.status.label())
        } else {
            summary.clone()
        };
        row()
            .border_t_1()
            .border_color(cx.theme().border)
            .px_4()
            .py_2()
            .text_sm()
            .id("progress")
            .child(
                gpui_kit::component::live_region::LiveRegion::new("batch-announcement", announce)
                    .absolute()
                    .size_0()
                    .overflow_hidden(),
            )
            .child(summary)
    }

    fn toolbar(&self, cx: &Context<Self>) -> Div {
        let mut bar = row().p_3().justify_between().flex_none();
        if self.batch.visible {
            bar = bar.child(
                row()
                    .child(button("back", "Back to results").on_click(cx.listener(
                        |this, _, _, c| {
                            this.batch.visible = false;
                            c.notify();
                        },
                    )))
                    .child(self.open_button(cx)),
            );
        } else if let Some(doc) = self.session.current() {
            let mut tools = row()
                .child(
                    button("documents", "Documents")
                        .selected(self.session.sidebar)
                        .on_click(cx.listener(|this, _, _, c| {
                            this.session.sidebar = !this.session.sidebar;
                            c.notify();
                        })),
                )
                .child(self.open_button(cx))
                .child(self.profile_select())
                .child(
                    button(
                        "validate",
                        if doc.status == Status::Ready {
                            "Validate"
                        } else {
                            "Revalidate"
                        },
                    )
                    .icon(IconName::RefreshCw)
                    .on_click(cx.listener(|this, _, w, c| this.validate(w, c))),
                );
            if doc.run.is_some() {
                tools = tools.child(
                    button("export", "Export…")
                        .on_click(cx.listener(|this, _, w, c| this.export(w, c))),
                );
            }
            if self.page_count() > 0 {
                tools = tools.child(self.preview_button(cx));
            }
            bar = bar.child(tools.child(button("batch", "Batch").on_click(cx.listener(
                |this, _, _, c| {
                    this.batch.visible = true;
                    c.notify();
                },
            ))));
        } else {
            bar = bar.justify_end();
        }
        bar.child(
            row()
                .child(
                    button("rules", "Rules").on_click(cx.listener(|this, _, w, c| {
                        let p = this
                            .session
                            .current()
                            .and_then(|d| d.run.as_ref().and_then(|r| r.profile()).or(d.profile))
                            .or(this.opening_profile)
                            .unwrap_or(Profile::PdfUa1);
                        this.inspect(Mode::Rules(p), w, c);
                    })),
                )
                .child(
                    button("settings", "Settings")
                        .icon(IconName::Settings)
                        .on_click(cx.listener(|this, _, w, c| this.options(w, c))),
                ),
        )
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .track_focus(&self.focus)
            .key_context("Page")
            .on_action(cx.listener(|this, _: &Dismiss, w, c| {
                if this.inspector.active.is_some() {
                    this.dismiss_inspector(w, c);
                } else if this.settings.is_some() {
                    this.dismiss(w, c);
                } else if this.batch.visible {
                    this.batch.visible = false;
                    c.notify();
                } else {
                    this.session.cancel();
                    c.notify();
                }
            }));
        if self.settings.is_some() {
            return root.child(self.render_settings(cx)).into_any_element();
        }
        if let Some(mode) = self.inspector.active {
            return root.child(self.inspection(mode, cx)).into_any_element();
        }
        let empty = self.session.docs.is_empty();
        root = root
            .on_action(cx.listener(|this, _: &Open, w, c| this.pick(w, c)))
            .on_action(cx.listener(|this, _: &Revalidate, w, c| this.validate(w, c)))
            .on_action(cx.listener(|this, _: &Close, w, c| this.close(false, w, c)))
            .on_action(cx.listener(|this, _: &Options, w, c| this.options(w, c)))
            .on_action(cx.listener(|this, _: &Export, w, c| this.export(w, c)))
            .on_action(cx.listener(|this, _: &Find, w, c| {
                this.explorer.search.update(c, |s, c| s.focus(w, c))
            }))
            .on_action(cx.listener(|this, _: &Next, _, c| this.navigate(false, c)))
            .on_action(cx.listener(|this, _: &Previous, _, c| this.navigate(true, c)))
            .on_drop(
                cx.listener(|this, paths: &ExternalPaths, w, c| this.open(paths.0.to_vec(), w, c)),
            )
            .child(self.toolbar(cx));
        if !self.notice.is_empty() {
            root = root.child(
                gpui_kit::component::live_region::LiveRegion::new("notice", self.notice.clone())
                    .px_4()
                    .py_2(),
            );
        }
        if self.batch.visible && !empty {
            return root
                .child(self.table(cx))
                .child(self.status(cx))
                .into_any_element();
        }
        if empty {
            root.child(self.home(cx))
                .child(div().h_12())
                .into_any_element()
        } else {
            let panels = h_flex()
                .items_stretch()
                .min_h_0()
                .flex_1()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(self.panels(window, cx));
            root.child(panels).child(self.status(cx)).into_any_element()
        }
    }
}

impl Workspace {
    pub fn poll_changes(&mut self, w: &mut Window, c: &mut Context<Self>) {
        if self.polling {
            return;
        }
        let files = self
            .session
            .docs
            .iter()
            .filter(|d| d.run.is_some() || d.status == Status::Stale)
            .map(|d| (d.ticket, d.path.clone()))
            .collect::<Vec<_>>();
        if files.is_empty() {
            return;
        }
        self.polling = true;
        let work = c.background_spawn(async move {
            files
                .into_iter()
                .map(|(ticket, path)| (ticket, crate::changes::stamp(&path)))
                .collect()
        });
        c.spawn_in(w, async move |weak, c| {
            let observations = work.await;
            let _ = weak.update_in(c, |this, w, c| {
                this.polling = false;
                if this
                    .session
                    .observe(observations, std::time::Instant::now())
                {
                    if this.session.current().is_some_and(|d| d.run.is_none()) {
                        this.inspector = Default::default();
                    }
                    this.load_preview(w, c);
                    this.pump(w, c);
                }
            });
        })
        .detach();
    }
}
