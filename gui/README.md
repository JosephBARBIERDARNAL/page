# page desktop

This is a separate Cargo workspace so contributors to the validator and its CLI, Python and Wasm clients can run the root checks without desktop development libraries. The application links the local `page_validation` crate at the repository version. Update both version entries in `gui/Cargo.toml` when bumping the root workspace version.

GPUI Kit supplies native windows, menus, focus traversal, AccessKit semantics and virtual lists on a shared Rust codebase. The GPUI Fast backend draws the interface directly and loads the bundled fonts and logos without a web runtime. Startup and memory use depend on the graphics driver and the open files. The desktop-only Cargo patch excludes a WebAssembly backend with an incompatible exact Unicode pin. It refuses to compile if selected for a real build.

## Run locally

Install Rust through rustup and install just. Run the following in `gui/`. The directory pins its own toolchain for GPUI.

```sh
just run
just run ../crates/page_validation/tests/fixtures/canonical-pdfa-1b.pdf
just check
just build
```

The first build downloads dependencies. The application works offline. Run `cargo run --locked --offline` after the first build to check this. Run `just check` separately from the repository root for the engine and bindings. The optional debug driver can be exercised with `printf 'wait 400\nscreenshot /tmp/page.png\n' | GPUI_KIT_DRIVER=stdin cargo run --locked --features driver` on macOS and Linux. Leave this feature off for distribution.

## Check a PDF

Open or drop one or more files. Auto-detect uses the document's XMP declaration. Choose an explicit profile and validate to override the declaration. PDF/UA evaluates machine-checkable accessibility requirements. PDF/A evaluates archival requirements. A passing result covers the implemented checks only. The diagnostic can refer to the first occurrence of a rule that affects several objects.

Use Command on macOS or Control on Windows and Linux with O to open, R to recheck, F to search, E to export, W to close a document and comma for settings. F3 and Shift+F3 navigate findings. Escape dismisses settings or cancels pending work. A synchronous check already running finishes in the background.

Preferences stay in the per-user configuration directory. File history is off by default. Private exports omit the JSON source and remove local paths from diagnostics. Export always uses the complete result and requires a new destination name to protect originals, including hard links. Documents are opened for reading only.

## Assets

The interface follows `docs/style.css` and uses the existing theme-specific wordmarks. [Inter and Inter Display 4.1](https://github.com/rsms/inter/releases/tag/v4.1) are bundled under the [SIL Open Font License](fonts/LICENSE.txt). [DejaVu Sans Mono](https://dejavu-fonts.github.io/) is bundled with its [license](fonts/LICENSE_DEJAVU).
