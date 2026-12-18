//! Render a single page in a short-lived copy of the desktop executable.
//! Only inherited, read-only PDF bytes enter the rasterizer. No file names,
//! URI callbacks, document actions, or JavaScript are passed to it.
use hayro::{PixmapSettings, RenderCache, hayro_syntax::Pdf};
use std::{
    fs::File,
    io::{self, Read, Write},
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};
use wait_timeout::ChildExt;

const BYTES: u64 = 64 * 1024 * 1024;
const MAX_SIDE: u16 = 1800;
const MAX_PNG: u64 = 16 * 1024 * 1024;

pub fn worker() -> Option<()> {
    let mut args = std::env::args().skip(2);
    let page = args.next()?.parse().ok()?;
    let side = args.next()?.parse().ok()?;
    let png = rasterize(io::stdin().lock(), page, side)?;
    io::stdout().write_all(&png).ok()
}

fn rasterize(reader: impl Read, number: usize, side: u16) -> Option<Vec<u8>> {
    if !(1..=MAX_SIDE).contains(&side) {
        return None;
    }
    let mut bytes = Vec::new();
    reader.take(BYTES + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > BYTES {
        return None;
    }
    let pdf = Pdf::new(bytes).ok()?;
    let page = pdf.pages().get(number.checked_sub(1)?)?;
    let (width, height) = page.render_dimensions();
    if ![width, height].iter().all(|v| v.is_finite() && *v > 0.) {
        return None;
    }
    let scale = f32::from(side) / width.max(height);
    if !scale.is_finite() || width.min(height) * scale < 1. {
        return None;
    }
    let settings = PixmapSettings {
        x_scale: scale,
        y_scale: scale,
        bg_color: hayro::vello_cpu::color::palette::css::WHITE,
    };
    let rendered = hayro::render(
        page,
        &RenderCache::new(),
        &Default::default(),
        &Default::default(),
        &settings,
    );
    rendered.into_png().ok()
}

pub fn page(path: &Path, number: usize, thumbnail: bool, limit: u64) -> io::Result<Vec<u8>> {
    let file = File::open(path)?;
    if file.metadata()?.len() > BYTES.min(limit) {
        return Err(io::Error::other("Preview exceeds the input limit."));
    }
    let mut child = Command::new(std::env::current_exe()?)
        .arg("--page-render-worker")
        .arg(number.to_string())
        .arg(if thumbnail { "160" } else { "1800" })
        .stdin(file)
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let pipe = child
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("Preview pipe unavailable"))?;
    let output = std::thread::spawn(move || {
        let mut png = Vec::new();
        pipe.take(MAX_PNG + 1).read_to_end(&mut png)?;
        io::Result::Ok(png)
    });
    let status = child.wait_timeout(Duration::from_secs(12));
    if !matches!(status, Ok(Some(_))) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(io::Error::other("Preview timed out."));
    }
    let png = output
        .join()
        .map_err(|_| io::Error::other("Preview stopped."))??;
    if !status?.is_some_and(|s| s.success()) || png.len() as u64 > MAX_PNG || png.is_empty() {
        return Err(io::Error::other("Preview unavailable for this page."));
    }
    Ok(png)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rasterizes_only_requested_page_and_bounds_dimensions() {
        let pdf =
            include_bytes!("../../crates/page_validation/tests/fixtures/canonical-pdfa-1b.pdf");
        let png = rasterize(&pdf[..], 1, 160).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert!(rasterize(&pdf[..], 0, 160).is_none());
        assert!(rasterize(&pdf[..], 1, MAX_SIDE + 1).is_none());
        assert!(rasterize(&b"bad"[..], 1, 160).is_none());
    }
}
