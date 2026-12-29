use super::*;
use gpui_kit::component::checkbox::Checkbox;
use preferences::{Appearance, Format};

pub(super) struct Settings {
    draft: Preferences,
    profile: Choice,
    limits: Vec<Entity<InputState>>,
    error: String,
    advanced: bool,
    about: bool,
    restore: Option<FocusHandle>,
}

impl Workspace {
    pub(super) fn options(&mut self, w: &mut Window, c: &mut Context<Self>) {
        let draft = self.session.prefs.clone();
        let profile = profiles(draft.profile, w, c);
        let limits = draft
            .limits
            .iter()
            .map(|value| c.new(|c| InputState::new(w, c).default_value(value.clone())))
            .collect();
        self.settings = Some(Settings {
            draft,
            profile,
            limits,
            error: String::new(),
            advanced: false,
            about: false,
            restore: w.focused(c),
        });
        self.focus.focus(w, c);
        c.notify();
    }

    pub(super) fn dismiss(&mut self, w: &mut Window, c: &mut Context<Self>) {
        if let Some(settings) = self.settings.take() {
            theme::apply(&self.session.prefs, w, c);
            settings
                .restore
                .unwrap_or_else(|| self.focus.clone())
                .focus(w, c);
        }
        c.notify();
    }

    fn save_settings(&mut self, w: &mut Window, c: &mut Context<Self>) {
        let Some(s) = self.settings.as_mut() else {
            return;
        };
        s.draft.limits = s
            .limits
            .iter()
            .map(|v| v.read(c).value().to_string())
            .collect();
        if let Err(label) = preferences::parse(&s.draft.limits) {
            s.error = format!("{label} must be a positive whole number within range.");
            s.advanced = true;
            if let Some(ix) = preferences::LABELS.iter().position(|v| *v == label) {
                s.limits[ix].update(c, |state, c| state.focus(w, c));
            }
            c.notify();
            return;
        }
        s.draft.profile = s
            .profile
            .read(c)
            .selected_value()
            .and_then(|v| v.parse().ok());
        if !s.draft.remember {
            s.draft.recent.clear();
        }
        if let Err(e) = s.draft.save() {
            s.error = format!("Couldn’t save preferences. {e}");
            c.notify();
            return;
        }
        if s.draft.language != self.session.prefs.language {
            i18n::select(s.draft.language);
            menus(c);
            for field in [&self.profile, &self.retry_profile] {
                field.update(c, |state, c| {
                    let ix = state.selected_index(c);
                    state.set_items(
                        std::iter::once(profile_label(None))
                            .chain(Profile::all().iter().map(ToString::to_string))
                            .collect(),
                        w,
                        c,
                    );
                    state.set_selected_index(ix, w, c);
                });
            }
            self.explorer.search.update(c, |field, c| {
                field.set_placeholder(tr("Search findings or ISO IDs"), w, c)
            });
        }
        self.session.prefs = s.draft.clone();
        self.opening_profile = self.session.prefs.profile;
        self.dismiss(w, c);
        if self.session.current().is_none() {
            self.reset(w, c);
        }
        self.pump(w, c);
    }

    fn choose_directory(&mut self, w: &mut Window, c: &mut Context<Self>) {
        let receiver = c.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(tr("Select folder").into()),
        });
        c.spawn_in(w, async move |weak, c| {
            let result = receiver.await;
            let _ = weak.update(c, |this, c| {
                if let Some(s) = &mut this.settings {
                    match result {
                        Ok(Ok(Some(mut paths))) => s.draft.directory = paths.pop(),
                        Ok(Ok(None)) => return,
                        _ => s.error = tr("Couldn’t open the folder picker.").into(),
                    }
                    c.notify();
                }
            });
        })
        .detach();
    }

    fn setting(
        &self,
        id: &'static str,
        label: &'static str,
        field: fn(&mut Preferences) -> &mut bool,
        cx: &Context<Self>,
    ) -> Checkbox {
        let checked = *field(&mut self.settings.as_ref().unwrap().draft.clone());
        Checkbox::new(id)
            .label(label)
            .checked(checked)
            .on_change(cx.listener(move |this, v, w, c| {
                if let Some(s) = &mut this.settings {
                    *field(&mut s.draft) = *v;
                    theme::apply(&s.draft, w, c);
                    c.notify();
                }
            }))
    }

    pub(super) fn render_settings(&self, cx: &Context<Self>) -> Div {
        let s = self.settings.as_ref().unwrap();
        let p = &s.draft;
        let mut top = row()
            .p_3()
            .justify_between()
            .child(theme::title(if s.about {
                tr("About page")
            } else {
                tr("Settings")
            }))
            .child(
                row()
                    .child(
                        button("about", if s.about { tr("Settings") } else { tr("About") })
                            .on_click(cx.listener(|this, _, _, c| {
                                if let Some(s) = &mut this.settings {
                                    s.about = !s.about;
                                    c.notify();
                                }
                            })),
                    )
                    .child(
                        button("cancel-settings", tr("Cancel"))
                            .on_click(cx.listener(|this, _, w, c| this.dismiss(w, c))),
                    )
                    .child(
                        Button::new("save-settings")
                            .label(tr("Save"))
                            .primary()
                            .on_click(cx.listener(|this, _, w, c| this.save_settings(w, c))),
                    ),
            );
        if !s.error.is_empty() {
            top = top.child(
                div()
                    .id("settings-error")
                    .role(Role::Alert)
                    .aria_label(s.error.clone())
                    .child(s.error.clone()),
            );
        }
        let mut content = v_flex().p_5().gap_4().max_w(rems(52.)).w_full();
        if s.about {
            content=content.child(theme::logo(cx)).child(Label::new(format!("Desktop {} · page_validation {}",export::VERSION,export::VERSION)))
                .child(Label::new(Profile::all().iter().map(ToString::to_string).collect::<Vec<_>>().join(" · ")))
                .child(row().child(button("docs","Documentation").link().on_click(|_,_,cx|cx.open_url("https://josephbarbierdarnal.github.io/page/")))
                    .child(button("issues",tr("Issue tracker")).link().on_click(|_,_,cx|cx.open_url("https://github.com/josephbarbierdarnal/page/issues"))))
                .child(theme::title(tr("Third-party notices")))
                .child(Label::new("GPUI Kit · Apache 2.0. Hayro · MIT or Apache 2.0. Inter and Inter Display · SIL Open Font License. DejaVu Sans Mono · Bitstream Vera license. Additional notices and source links are included with the installation."))
                .child(div().text_sm().child(Label::new(include_str!("../../fonts/LICENSE.txt"))))
                .child(div().text_sm().child(Label::new(include_str!("../../fonts/LICENSE_DEJAVU"))));
        } else {
            let mut languages = row().child(Label::new(tr("Language")));
            for (lang, name) in [
                (Language::English, "English"),
                (Language::French, "Français"),
            ] {
                languages = languages.child(
                    button(name, name)
                        .selected(p.language == lang)
                        .toggled(p.language == lang)
                        .on_click(cx.listener(move |this, _, _, c| {
                            if let Some(s) = &mut this.settings {
                                s.draft.language = lang;
                                c.notify();
                            }
                        })),
                );
            }
            content = content.child(languages);
            let mut appearance = row().child(Label::new(tr("Appearance")));
            for (mode, label) in [
                (Appearance::System, tr("System")),
                (Appearance::Light, tr("Light")),
                (Appearance::Dark, tr("Dark")),
            ] {
                appearance = appearance.child(
                    button(label, label)
                        .selected(p.appearance == mode)
                        .toggled(p.appearance == mode)
                        .on_click(cx.listener(move |this, _, w, c| {
                            if let Some(s) = &mut this.settings {
                                s.draft.appearance = mode;
                                theme::apply(&s.draft, w, c);
                                c.notify();
                            }
                        })),
                );
            }
            let mut scale = row().child(Label::new(tr("Interface size")));
            for font in [14, 16, 18, 20, 24] {
                scale = scale.child(
                    button(("size", font as usize), format!("{}%", font * 100 / 16))
                        .selected(p.font == font)
                        .toggled(p.font == font)
                        .on_click(cx.listener(move |this, _, w, c| {
                            if let Some(s) = &mut this.settings {
                                s.draft.font = font;
                                theme::apply(&s.draft, w, c);
                                c.notify();
                            }
                        })),
                );
            }
            let mut workers = row().child(Label::new(tr("Concurrent checks")));
            for n in 1..=8 {
                workers = workers.child(
                    button(("workers", n), n.to_string())
                        .selected(p.concurrency == n)
                        .toggled(p.concurrency == n)
                        .on_click(cx.listener(move |this, _, _, c| {
                            if let Some(s) = &mut this.settings {
                                s.draft.concurrency = n;
                                c.notify();
                            }
                        })),
                );
            }
            let mut format = row().child(Label::new(tr("Report format")));
            for (kind, label) in [
                (Format::Text, tr("Plain text")),
                (Format::Json, "JSON"),
                (Format::Html, "HTML"),
                (Format::Csv, "CSV"),
            ] {
                format = format.child(
                    button(label, label)
                        .selected(p.format == kind)
                        .toggled(p.format == kind)
                        .on_click(cx.listener(move |this, _, _, c| {
                            if let Some(s) = &mut this.settings {
                                s.draft.format = kind;
                                c.notify();
                            }
                        })),
                );
            }
            content =
                content
                    .child(appearance)
                    .child(scale)
                    .child(self.setting("contrast", tr("High contrast"), |p| &mut p.contrast, cx))
                    .child(theme::title("Validation"))
                    .child(row().child(Label::new(tr("Default profile"))).child(
                        div().w_48().child(
                            Select::new(&s.profile).accessibility_label(tr("Default profile")),
                        ),
                    ))
                    .child(self.setting(
                        "watch",
                        tr("Revalidate after external changes"),
                        |p| &mut p.watch,
                        cx,
                    ))
                    .child(self.setting(
                        "automatic",
                        tr("Validate on open"),
                        |p| &mut p.automatic,
                        cx,
                    ))
                    .child(workers)
                    .child(self.setting(
                        "remember",
                        tr("Remember recent files"),
                        |p| &mut p.remember,
                        cx,
                    ));
            if !p.recent.is_empty() {
                for path in &p.recent {
                    let path = path.clone();
                    content = content.child(
                        button(
                            format!("recent-{}", path.display()),
                            path.display().to_string(),
                        )
                        .on_click(cx.listener(move |this, _, w, c| {
                            this.dismiss(w, c);
                            this.open(vec![path.clone()], w, c);
                        })),
                    );
                }
                content = content.child(button("forget", tr("Clear history")).on_click(
                    cx.listener(|this, _, _, c| {
                        if let Some(s) = &mut this.settings {
                            s.draft.recent.clear();
                            c.notify();
                        }
                    }),
                ));
            }
            content = content
                .child(theme::title(tr("Export")))
                .child(format)
                .child(self.setting(
                    "private",
                    tr("Omit local paths from shared reports"),
                    |p| &mut p.private,
                    cx,
                ))
                .child(
                    row()
                        .child(
                            button("directory", tr("Choose export folder…"))
                                .on_click(cx.listener(|this, _, w, c| this.choose_directory(w, c))),
                        )
                        .child(Label::new(p.directory.as_ref().map_or_else(
                            || tr("PDF folder").into(),
                            |d| d.display().to_string(),
                        )))
                        .when(p.directory.is_some(), |r| {
                            r.child(button("use-parent", tr("Use PDF folder")).on_click(
                                cx.listener(|this, _, _, c| {
                                    if let Some(s) = &mut this.settings {
                                        s.draft.directory = None;
                                        c.notify();
                                    }
                                }),
                            ))
                        }),
                )
                .child(
                    Button::new("advanced")
                        .label(tr("Advanced safety limits"))
                        .aria_expanded(s.advanced)
                        .on_click(cx.listener(|this, _, _, c| {
                            if let Some(s) = &mut this.settings {
                                s.advanced = !s.advanced;
                                c.notify();
                            }
                        })),
                );
            if s.advanced {
                content = content.child(button("defaults", tr("Reset limits")).on_click(
                    cx.listener(|this, _, w, c| {
                        if let Some(s) = &mut this.settings {
                            for (field, value) in s.limits.iter().zip(preferences::defaults()) {
                                field.update(c, |state, c| state.set_value(value, w, c));
                            }
                            s.error.clear();
                            c.notify();
                        }
                    }),
                ));
                for (&label, field) in preferences::LABELS.iter().zip(&s.limits) {
                    content = content.child(
                        row()
                            .justify_between()
                            .child(tr(label))
                            .child(div().w_48().child(Input::new(field).aria_label(tr(label)))),
                    );
                }
            }
        }
        v_flex().flex_1().min_h_0().child(top).child(
            v_flex()
                .flex_1()
                .min_h_0()
                .items_center()
                .bg(cx.theme().group_box)
                .child(content)
                .id(if s.about { "about-page" } else { "preferences" })
                .overflow_y_scrollbar(),
        )
    }
}
