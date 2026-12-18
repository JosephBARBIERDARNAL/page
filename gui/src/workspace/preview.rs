use super::*;
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Fit {
    #[default]
    Page,
    Width,
    Zoom(u16),
}

#[derive(Default)]
pub(super) struct Preview {
    pub visible: bool,
    thumbnails: bool,
    pub page: usize,
    fit: Fit,
    ticket: Option<u64>,
    busy: bool,
    images: std::collections::BTreeMap<(usize, bool), Result<Arc<RenderImage>, String>>,
    scroll: ScrollHandle,
    pub results_scroll: ScrollHandle,
}

impl Workspace {
    pub(super) fn page_count(&self) -> usize {
        self.session
            .current()
            .and_then(|d| d.run.as_ref())
            .and_then(|r| r.result.as_ref().ok())
            .map_or(0, |r| r.document.page_count)
    }

    pub(super) fn show_page(&mut self, number: usize, w: &mut Window, c: &mut Context<Self>) {
        if !(1..=self.page_count()).contains(&number) {
            self.notice = tr("Page unavailable.").into();
            c.notify();
            return;
        }
        self.preview.visible = true;
        self.preview.page = number;
        self.preview.scroll = ScrollHandle::new();
        if self.is_narrow(w) {
            self.focus.focus(w, c);
            self.session.sidebar = false;
        }
        self.load_preview(w, c);
        c.notify();
    }

    // One worker per window. If navigation outruns it, coalesce requests and
    // retain only the current page and the three visible thumbnail positions.
    pub(super) fn load_preview(&mut self, w: &mut Window, c: &mut Context<Self>) {
        let count = self.page_count();
        let ticket = self.session.current().map(|d| d.ticket);
        let p = &mut self.preview;
        let reset = p.ticket != ticket;
        if reset {
            p.ticket = ticket;
            p.page = 1;
            p.scroll = ScrollHandle::new();
            p.results_scroll = ScrollHandle::new();
        }
        let mut wanted = Vec::new();
        if p.visible && count > 0 {
            wanted.push((p.page, false));
            if p.thumbnails {
                let first = p.page.saturating_sub(1).max(1);
                wanted.extend((first..=(first + 2).min(count)).map(|n| (n, true)));
            }
        }
        p.images.retain(|key, value| {
            if !reset && wanted.contains(key) {
                return true;
            }
            if let Ok(image) = value {
                c.drop_image(image.clone(), Some(w));
            }
            false
        });
        if p.busy {
            return;
        }
        let Some(key) = wanted.into_iter().find(|k| !p.images.contains_key(k)) else {
            return;
        };
        let path = self.session.current().unwrap().path.clone();
        let limit = preferences::parse(&self.session.prefs.limits)
            .unwrap()
            .max_input_size();
        p.busy = true;
        let svg = c.svg_renderer();
        let task = c.background_spawn(async move {
            let bytes =
                crate::renderer::page(&path, key.0, key.1, limit).map_err(|e| e.to_string())?;
            Image::from_bytes(ImageFormat::Png, bytes)
                .to_image_data(svg)
                .map_err(|_| "Couldn’t display preview.".to_string())
        });
        c.spawn_in(w, async move |weak, c| {
            let result = task.await;
            let _ = weak.update_in(c, |this, w, c| {
                let p = &mut this.preview;
                p.busy = false;
                if p.ticket == ticket {
                    p.images.insert(key, result);
                }
                this.load_preview(w, c);
                c.notify();
            });
        })
        .detach();
    }

    pub(super) fn reveal_results(&mut self, w: &Window) {
        self.menu_open = false;
        if self.is_narrow(w) {
            self.preview.visible = false;
            self.session.sidebar = false;
        }
    }

    fn is_narrow(&self, w: &Window) -> bool {
        w.viewport_size().width < w.rem_size() * if self.session.sidebar { 69. } else { 55. }
    }

    pub(super) fn panels(&self, w: &Window, cx: &Context<Self>) -> AnyElement {
        let rem = w.rem_size();
        let preview = self.preview.visible && self.page_count() > 0;
        if self.session.sidebar && w.viewport_size().width < rem * 46. {
            return self.sidebar(cx).w_full().into_any_element();
        }
        let split = preview && !self.is_narrow(w);
        let mut group = h_resizable((
            "panels",
            usize::from(self.session.sidebar) * 2 + usize::from(split),
        ));
        if self.session.sidebar {
            group = group.child(
                resizable_panel()
                    .size(rem * 14.)
                    .size_range(rem * 11. ..rem * 22.)
                    .child(self.sidebar(cx).w_full()),
            );
        }
        if preview {
            group = group.child(
                resizable_panel()
                    .size_range(rem * 19. ..Pixels::MAX)
                    .child(self.render_preview(cx)),
            );
        }
        if !preview || split {
            group = group.child(
                resizable_panel()
                    .size_range(rem * 21. ..Pixels::MAX)
                    .child(self.results(cx)),
            );
        }
        group.into_any_element()
    }

    pub(super) fn preview_button(&self, cx: &Context<Self>) -> Button {
        button(
            "preview",
            if self.preview.visible {
                tr("Hide preview")
            } else {
                tr("Preview")
            },
        )
        .selected(self.preview.visible)
        .toggled(self.preview.visible)
        .on_click(cx.listener(|this, _, w, c| {
            if this.menu_open {
                this.focus.focus(w, c);
            }
            this.menu_open = false;
            this.preview.visible = !this.preview.visible;
            if this.is_narrow(w) {
                this.session.sidebar = false;
            }
            this.load_preview(w, c);
            c.notify();
        }))
    }

    fn render_preview(&self, cx: &Context<Self>) -> Div {
        let p = &self.preview;
        let number = p.page;
        let count = self.page_count();
        let mut nav =
            row()
                .justify_center()
                .when(number > 1, |r| {
                    r.child(button("back-page", tr("Previous page")).on_click(
                        cx.listener(move |this, _, w, c| this.show_page(number - 1, w, c)),
                    ))
                })
                .child(Label::new(format!("{number} / {count}")))
                .when(number < count, |r| {
                    r.child(button("next-page", tr("Next page")).on_click(
                        cx.listener(move |this, _, w, c| this.show_page(number + 1, w, c)),
                    ))
                });
        nav = nav.child(
            button("thumbs", tr("Thumbnails"))
                .selected(p.thumbnails)
                .toggled(p.thumbnails)
                .on_click(cx.listener(|this, _, w, c| {
                    this.preview.thumbnails = !this.preview.thumbnails;
                    this.load_preview(w, c);
                    c.notify();
                })),
        );
        let zoom = if let Fit::Zoom(z) = p.fit { z } else { 100 };
        let mut controls = row().justify_center();
        for (id, label, fit) in [
            ("fit-page", tr("Fit page"), Fit::Page),
            ("fit-width", tr("Fit width"), Fit::Width),
            (
                "out",
                tr("Zoom out"),
                Fit::Zoom(zoom.saturating_sub(25).max(25)),
            ),
            ("in", tr("Zoom in"), Fit::Zoom((zoom + 25).min(400))),
        ] {
            controls = controls.child(
                button(id, label)
                    .selected(fit == p.fit)
                    .toggled(fit == p.fit)
                    .on_click(cx.listener(move |this, _, _, c| {
                        this.preview.fit = fit;
                        this.preview.scroll.set_offset(Default::default());
                        c.notify();
                    })),
            );
        }
        if let Fit::Zoom(z) = p.fit {
            controls = controls.child(Label::new(format!("{z}%")));
        }
        let mut panel = v_flex().size_full().min_w_0().gap_2().p_2().child(nav);
        let mut canvas = div()
            .flex_1()
            .min_h_0()
            .id("canvas")
            .when(p.fit != Fit::Page, |d| {
                d.overflow_scroll().track_scroll(&p.scroll)
            });
        canvas = match p.images.get(&(number, false)) {
            Some(Ok(image)) => {
                let size = image.size(0);
                let ratio = size.width.0 as f32 / size.height.0 as f32;
                let bitmap = img(image.clone()).object_fit(ObjectFit::Contain);
                canvas.child(match p.fit {
                    Fit::Page => bitmap.absolute().inset_0().size_full().into_any_element(),
                    Fit::Width => div()
                        .w_full()
                        .aspect_ratio(ratio)
                        .child(bitmap.absolute().inset_0().size_full())
                        .into_any_element(),
                    Fit::Zoom(z) => div()
                        .w(relative(z as f32 / 100.))
                        .aspect_ratio(ratio)
                        .child(bitmap.absolute().inset_0().size_full())
                        .into_any_element(),
                })
            }
            Some(Err(message)) => canvas.child(Label::new(message.clone())),
            None => canvas.child(Label::new(tr("Rendering page…"))),
        };
        panel = panel.child(canvas);
        if p.thumbnails {
            let mut strip = row().justify_center();
            let first = number.saturating_sub(1).max(1);
            for n in first..=(first + 2).min(count) {
                let mut thumb = v_flex().items_center();
                if let Some(Ok(image)) = p.images.get(&(n, true)) {
                    thumb = thumb.child(
                        img(image.clone())
                            .w_12()
                            .h_16()
                            .object_fit(ObjectFit::Contain),
                    );
                }
                strip = strip.child(
                    thumb.child(
                        button(("thumb", n), format!("Page {n}"))
                            .selected(n == number)
                            .toggled(n == number)
                            .on_click(cx.listener(move |this, _, w, c| this.show_page(n, w, c))),
                    ),
                );
            }
            panel = panel.child(strip);
        }
        panel.child(controls).child(
            button("filter-visible", tr("Findings on this page")).on_click(cx.listener(
                move |this, _, w, c| {
                    this.explorer
                        .page
                        .update(c, |s, c| s.set_value(number.to_string(), w, c));
                    if this.is_narrow(w) {
                        this.preview.visible = false;
                    }
                    c.notify();
                },
            )),
        )
    }
}
