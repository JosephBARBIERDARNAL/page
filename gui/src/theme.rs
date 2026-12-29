use crate::preferences::{Appearance, Preferences};
use gpui_kit::{
    component::{ActiveTheme, Theme, ThemeMode},
    *,
};
use std::{
    borrow::Cow,
    sync::{Arc, LazyLock},
};

pub fn fonts(cx: &App) {
    let fonts: &[&'static [u8]] = &[
        include_bytes!("../fonts/Inter-Regular.ttf"),
        include_bytes!("../fonts/Inter-Medium.ttf"),
        include_bytes!("../fonts/Inter-SemiBold.ttf"),
        include_bytes!("../fonts/InterDisplay-Bold.ttf"),
        include_bytes!("../fonts/DejaVuSansMono.ttf"),
    ];
    cx.text_system()
        .add_fonts(fonts.iter().copied().map(Cow::Borrowed).collect())
        .expect("bundled fonts");
}

// The documentation site's palette and sRGB mixes from docs/style.css.
pub fn apply(prefs: &Preferences, window: &mut Window, cx: &mut App) {
    match prefs.appearance {
        Appearance::System => Theme::sync_system_appearance(Some(window), cx),
        Appearance::Light => Theme::change(ThemeMode::Light, Some(window), cx),
        Appearance::Dark => Theme::change(ThemeMode::Dark, Some(window), cx),
    }
    let scale = cx.text_scale_factor();
    Theme::update(cx, |t| {
        let dark = t.is_dark();
        let color = |light, night| Hsla::from(rgb(if dark { night } else { light }));
        t.font_family = "Inter".into();
        t.mono_font_family = "DejaVu Sans Mono".into();
        t.font_size = px(f32::from(prefs.font) * scale);
        t.radius = px(6.);
        t.radius_lg = px(12.);
        t.foreground = color(0x071a38, 0xffffff);
        t.background = color(0xf1f5f9, 0x061732);
        t.group_box = color(0xffffff, 0x2c3c56);
        t.group_box_foreground = t.foreground;
        t.sidebar = color(0xf1f5f9, 0x071a38);
        t.sidebar_foreground = t.foreground;
        t.popover = t.group_box;
        t.popover_foreground = t.foreground;
        t.primary = rgb(0x10b981).into();
        t.primary_hover = rgb(0x37d49c).into();
        t.primary_active = rgb(0xa7f3d0).into();
        t.primary_foreground = rgb(0x071a38).into();
        t.button_primary = t.primary;
        t.button_primary_foreground = t.primary_foreground;
        t.button_primary_hover = t.primary_hover;
        t.button_primary_active = t.primary_active;
        t.muted = t.background;
        t.muted_foreground = color(0x52647d, 0xcbd5e1);
        t.border = color(0xcbd5e1, 0x5e6a7e);
        t.accent = color(0xa7f3d0, 0x174d50);
        t.accent_foreground = t.foreground;
        t.button = t.group_box;
        t.button_foreground = t.foreground;
        t.secondary = t.group_box;
        t.secondary_foreground = t.foreground;
        t.secondary_hover = color(0xe0f7ef, 0x244962);
        t.secondary_active = t.accent;
        t.button_hover = t.secondary_hover;
        t.button_active = t.accent;
        t.list_hover = t.secondary_hover;
        t.list_active = t.accent;
        t.list_active_border = t.primary;
        t.link = color(0x007a55, 0xa7f3d0);
        t.link_hover = t.link;
        t.link_active = t.link;
        t.ring = color(0x007a55, 0xa7f3d0);
        t.success = color(0x16a34a, 0xa7f3d0);
        t.danger = color(0xef4444, 0xff8585);
        if prefs.contrast {
            t.foreground = color(0, 0xffffff);
            t.muted_foreground = t.foreground;
            t.border = t.foreground;
            t.ring = t.foreground;
        }
        t.input = t.border;
        t.sidebar_border = t.border;
    });
}

pub fn logo(cx: &App) -> impl IntoElement {
    static LIGHT: LazyLock<Arc<Image>> = LazyLock::new(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Svg,
            include_bytes!("../../docs/images/logo-mark-on-light.svg").to_vec(),
        ))
    });
    static DARK: LazyLock<Arc<Image>> = LazyLock::new(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Svg,
            include_bytes!("../../docs/images/logo-mark-on-dark.svg").to_vec(),
        ))
    });
    img(if cx.theme().is_dark() {
        DARK.clone()
    } else {
        LIGHT.clone()
    })
    .object_fit(ObjectFit::Contain)
    .w(rems(8.))
    .h(rems(2.8))
}

pub fn title(text: impl Into<SharedString>) -> impl IntoElement {
    let text = text.into();
    div()
        .id(text.clone())
        .role(Role::Heading)
        .aria_label(text.clone())
        .font_family("Inter Display")
        .font_weight(FontWeight::BOLD)
        .text_xl()
        .child(text)
}
