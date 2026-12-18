#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod changes;
mod comparison;
mod explanations;
mod export;
mod i18n;
mod instance;
mod preferences;
mod renderer;
mod session;
mod theme;
mod workspace;

use gpui_kit::*;
use std::path::PathBuf;
use workspace::Workspace;

fn main() {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == "--page-render-worker")
    {
        std::process::exit(if renderer::worker().is_some() { 0 } else { 1 });
    }
    let paths = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .filter_map(|path| std::path::absolute(path).ok())
        .collect::<Vec<_>>();
    let app = gpui_kit::application().with_assets(gpui_kit::assets::Assets);
    let (send, receive) = std::sync::mpsc::channel();
    if !cfg!(feature = "driver") && instance::forward(&paths, send.clone()).unwrap_or(false) {
        return;
    }
    app.on_open_urls(move |urls| {
        let paths = urls
            .iter()
            .filter_map(|s| url::Url::parse(s).ok()?.to_file_path().ok())
            .collect();
        let _ = send.send(paths);
    });
    app.run(move |cx| {
        gpui_kit::init(cx);
        theme::fonts(cx);
        workspace::commands(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1160.), px(760.)),
                cx,
            ))),
            window_min_size: Some(size(px(540.), px(460.))),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, move |window, cx| {
            window.set_window_title("page");
            cx.new(|cx| {
                let mut view = Workspace::new(preferences::Preferences::load(), window, cx);
                view.open(paths, window, cx);
                cx.spawn_in(window, async move |weak, cx| {
                    loop {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(300))
                            .await;
                        while let Ok(paths) = receive.try_recv() {
                            if weak
                                .update_in(cx, |view, window, cx| {
                                    cx.activate(true);
                                    window.activate_window();
                                    view.open(paths, window, cx)
                                })
                                .is_err()
                            {
                                return;
                            }
                        }
                        if weak
                            .update_in(cx, |view, w, c| view.poll_changes(w, c))
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach();
                view
            })
        })
        .detach_and_log_err(cx);
    });
}

#[cfg(test)]
mod tests;
