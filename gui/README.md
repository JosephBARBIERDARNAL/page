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

## Find and compare results

Use **Document** for properties, metadata, logical structure and additional profiles. Changing the toolbar profile prepares a replacement check. Adding a profile in **Document** keeps the existing result and queues a separate check. The sidebar lists each check with its status and file path. On a narrow window, **Menu** exposes additional toolbar commands.

Search by ISO identifier, diagnostic or reviewed title. Select a category or enter a one-based page number. Expand groups to see the original messages, object numbers, generations and page links. **Group by page** keeps unlocated findings under **No known page**. Use **More groups**, **More objects** and **More pages** to read long lists. The counts come from the engine and stay the same as filters change.

**Preview** shows the current page. Use its controls for adjacent pages, thumbnails, zoom, fit and filtering. On wide windows, drag the panel dividers to resize them. On narrow windows, hide the preview to return to the results. The engine provides page associations but no reliable object geometry, so page links open a page without drawing an estimated highlight.

**Open folder** imports PDF files directly inside the folder. In **Batch**, sort by a column heading, filter by status and choose rows to recheck or export. With no selection, Export all includes the entire batch, even when a status filter is active. Each check must have a result or an error before export. Text and HTML include complete findings. JSON contains one engine report or an array of engine reports for a batch. CSV has one summary row per check. Private mode retains the filename in human-readable exports and CSV, so check filenames before sharing.

After an external save, page checks size, timestamps and, on Unix, file identity. It polls every 300 ms and marks changed results out of date. Optional automatic revalidation waits for at least 800 ms of stability. **Compare** lists new, recurring and resolved ISO identifiers for consecutive completed checks of the same file and profile. It reports limit changes and declines a comparison if the engine version or coverage changed. History for comparison lasts only for this session.

## Scope and limits

- Settings include English and French interface labels. Diagnostics, reviewed explanations, reports and some technical labels remain in English. The language setting takes effect on Save.
- The rules browser indexes the local engine's ISO identifiers at build time. An identifier can cover multiple checks and a check can emit different identifiers. The engine exposes aggregate counts and failures, so the catalogue cannot show an execution trace. Review the catalogue generator and its profile filters when changing the engine's identifier syntax or coverage.
- Metadata shows the normalized Info and XMP fields retained by the engine, up to 2,048 characters per value. Structure inspection rereads the file under the configured limits and displays a depth-first view of roles, references and marked content IDs. It stops after 10,000 traversal steps, caps role names at 256 bytes and flags repeated references and truncation.
- The local Hayro renderer receives a read-only file handle in a separate process. It renders a single page per call without invoking document actions or JavaScript. The preview accepts up to the smaller of 64 MiB or the configured input limit, limits the long edge to 1,800 pixels and times out after 12 seconds. It caches the visible page and up to three thumbnails. The worker has no separate operating system memory cap. A preview failure leaves the report available.
- Recent files are opt-in. Clear history and save to remove stored entries. Private mode omits JSON source paths and scrubs input paths and recognizable local paths from messages. It does not anonymize document contents. External links, the file manager and the system PDF viewer open only on request.

## Native builds

Install Python 3.11 or newer for packaging and cargo-deny for dependency checks. Run these commands from this directory on the target operating system.

```sh
just licenses
just package
```

The build uses the host architecture and writes packages to `gui/target/packages/`. If Python is called `python`, run `just build` followed by `python packaging/package.py`. Each package includes third-party notices, licenses and source download links. The license policy permits unmodified MPL components individually in `deny.toml`.

- On macOS install the Xcode command line tools and librsvg (`brew install librsvg`). The disk image contains page.app with an ad hoc signature and an Applications shortcut. Drag page.app into Applications. Distribution signing and notarization require separate credentials.
- On Windows x64 install the Visual Studio C++ build tools, Windows SDK, Git Bash and Inno Setup 6. Run the resulting installer to add the application to the current user's Start menu and PDF Open with list. The installer is unsigned.
- On Ubuntu 24.04 install `build-essential pkg-config libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libxcb1-dev libfontconfig1-dev libvulkan-dev libssl-dev libzstd-dev clang dpkg-dev`. Use the generated Debian package on a compatible system with an X11 or XWayland display, a Vulkan driver and a desktop portal. The package installs a PDF desktop entry.

The [desktop workflow](../.github/workflows/desktop.yml) checks and packages each host. Its outputs are build artifacts. It does not publish releases.

## Reproduce the checks

Run `just check` at the repository root and again in `gui/`. The desktop suite checks every profile against the Rust API, queue races, file replacement, private exports, comparison, pagination, keyboard actions and inspection. The tests use temporary copies for changed files.

For a manual check, run the following from `gui/`. Open the second document, choose PDF/UA-1 and validate. Use F3, Tab and Space to inspect and copy a finding. Search for text that is absent and export JSON to a fresh filename. Verify that the report still contains the original failures. Try 150% interface size at a width of 560 pixels, switch themes, then toggle preview and return to the results.

```sh
just run ../crates/page_validation/tests/fixtures/canonical-pdfa-1b.pdf ../crates/page_validation/tests/fixtures/pdfua1-rule-5-1-missing.pdf ../crates/page_validation/tests/fixtures/malformed.pdf ../crates/page_validation/tests/fixtures/encrypted.pdf
```

For isolated driver sessions, point `PAGE_DRIVER_CONFIG` at a temporary directory when using the `driver` feature. The standard build uses only the per-user configuration directory.
