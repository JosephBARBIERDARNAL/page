use crate::{
    export,
    preferences::{Format, Preferences},
    session::{Session, Status},
    workspace::{self, Workspace},
};
use gpui_kit::{AppContext, TestAppContext, WindowOptions, test::TestWindowExt};
use page_validation::{ValidationOptions, ValidationProfile as Profile, validate_pdf};
use std::path::PathBuf;

fn fixture(file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../crates/page_validation/tests/fixtures")
        .join(format!("{file}.pdf"))
}

fn complete(session: &mut Session) {
    while let Some(check) = session.dispatch() {
        session.finish(check.ticket, check.validate());
    }
}

#[test]
fn matches_engine_reports_for_every_profile() {
    for file in [
        "canonical-pdfa-1b",
        "pdfua1-rule-5-1-missing",
        "pdfua1-rule-7-2-10-invalid",
        "encrypted",
        "malformed",
    ] {
        let path = fixture(file);
        for profile in std::iter::once(None).chain(Profile::all().iter().copied().map(Some)) {
            let mut s = Session::default();
            s.prefs.profile = profile;
            s.open(vec![path.clone()]);
            complete(&mut s);
            let run = s.current().unwrap().run.as_ref().unwrap();
            let expected = validate_pdf(&path, &ValidationOptions::default().profile(profile));
            let json = match expected {
                Ok(report) => report.json_report(),
                Err(error) => {
                    assert!(run.json().rules.is_none());
                    page_validation::JsonValidationReport::from_validation_error(
                        Some(path.display().to_string()),
                        profile,
                        error,
                    )
                }
            };
            assert_eq!(json, run.json());
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(
                    &export::render(&[run], Format::Json, false).unwrap()
                )
                .unwrap(),
                serde_json::to_value(json).unwrap()
            );
        }
    }
}

#[test]
fn queued_cancellation_and_superseded_work_preserve_capacity() {
    let mut s = Session::default();
    s.prefs.concurrency = 1;
    s.open(vec![fixture("canonical-pdfa-1b"), fixture("malformed")]);
    let first = s.dispatch().unwrap();
    let id = s.selected.unwrap();
    s.request(id, Some(Profile::PdfUa1), true);
    assert!(s.dispatch().is_none());
    assert_eq!(s.finish(first.ticket, first.validate()), None);
    let second = s.dispatch().unwrap();
    s.cancel();
    assert_eq!(s.current().unwrap().status, Status::Cancelled);
    s.close(true);
    assert_eq!(s.finish(second.ticket, second.validate()), None);
    assert!(s.docs.is_empty());
}

#[test]
fn errors_do_not_block_retry_or_rest_of_batch() {
    let mut s = Session::default();
    s.open(
        [
            "pdfua1-rule-5-1-missing",
            "malformed",
            "does-not-exist",
            "canonical-pdfa-1b",
        ]
        .map(fixture)
        .into(),
    );
    complete(&mut s);
    assert_eq!(
        s.docs.iter().map(|d| d.status).collect::<Vec<_>>(),
        [
            Status::NeedsProfile,
            Status::Error,
            Status::Error,
            Status::Passed
        ]
    );
    let id = s.selected.unwrap();
    s.request(id, Some(Profile::PdfUa1), true);
    complete(&mut s);
    assert_eq!(s.current().unwrap().status, Status::Failed);
    s.prefs.limits[0] = "10".into();
    s.request(id, None, true);
    complete(&mut s);
    let json = s.current().unwrap().run.as_ref().unwrap().json();
    assert_eq!(json.error.unwrap().rule_id, "RESOURCE-LIMIT-001");
    assert_eq!(json.rules, None);
}

#[test]
fn export_never_replaces_files_and_redaction_leaves_original_intact() {
    let dir = tempfile::tempdir().unwrap();
    let pdf = dir.path().join("a file.pdf");
    std::fs::copy(fixture("pdfua1-rule-7-2-10-invalid"), &pdf).unwrap();
    let original = std::fs::read(&pdf).unwrap();
    let mut s = Session::default();
    s.open(vec![pdf.clone()]);
    let mut run = s.dispatch().unwrap().validate();
    run.result.as_mut().unwrap().failures[0].message =
        format!("Input {} and C:\\Users\\Anna\\file.pdf", pdf.display());
    for format in [Format::Json, Format::Text] {
        let data = export::render(&[&run], format, true).unwrap();
        assert!(
            !data.contains("Anna")
                && !data.contains("source")
                && !data.contains(&dir.path().display().to_string())
        );
        assert!(export::save(&pdf, &data).is_err());
        let target = dir.path().join(format.extension());
        std::fs::hard_link(&pdf, &target).unwrap();
        assert!(export::save(&target, &data).is_err());
    }
    assert!(run.json().failures[0].message.contains("Anna"));
    assert_eq!(std::fs::read(pdf).unwrap(), original);
}

#[gpui_kit::test]
async fn keyboard_session(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        workspace::commands(cx);
    });
    let (handle, _view) = cx
        .update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |w, c| {
                c.new(|c| Workspace::new(Preferences::default(), w, c))
            })
        })
        .await
        .unwrap();
    cx.update_window(handle, |_, w, c| {
        w.render_frame(c);
        assert!(w.find("open").visible());
        w.press("secondary-o", c);
    })
    .unwrap();
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| Some(vec![fixture("pdfua1-rule-7-2-10-invalid")]));
    cx.run_until_parked();
    cx.update_window(handle, |_, w, c| {
        w.render_frame(c);
        assert!(w.find("export").visible());
        w.press("secondary-f", c);
        assert_eq!(w.find("search").focused(), Some(true));
        w.input("not present", c);
        w.press("secondary-e", c);
    })
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("report.txt");
    cx.simulate_new_path_selection(|_| Some(dest.clone()));
    cx.run_until_parked();
    assert!(
        std::fs::read_to_string(dest)
            .unwrap()
            .contains("ISO 14289-1:2014:7.2:10")
    );
    cx.update_window(handle, |_, w, c| {
        w.press("secondary-r", c);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, w, c| {
        w.render_frame(c);
        assert_eq!(w.find("rule-counts").role(), Some(gpui_kit::Role::Label));
        w.press("f3", c);
        let message = w.find("diagnostic");
        assert_eq!(message.role(), Some(gpui_kit::Role::Label));
        assert_eq!(
            message.value(),
            Some("a TR structure element contains a child other than TH or TD")
        );
        w.press("secondary-w", c);
        assert!(w.try_find("export").is_none());
    })
    .unwrap();
}

#[test]
fn replacing_and_removing_a_file_never_leaves_a_current_result() {
    use crate::changes::stamp;
    use std::{
        fs,
        time::{Duration, Instant},
    };
    let dir = tempfile::tempdir().unwrap();
    let pdf = dir.path().join("input.pdf");
    let new = dir.path().join("replacement.pdf");
    fs::copy(fixture("canonical-pdfa-1b"), &pdf).unwrap();
    let mut s = Session::default();
    s.open(vec![pdf.clone()]);
    complete(&mut s);
    let ticket = s.current().unwrap().ticket;
    fs::copy(fixture("pdfua1-rule-7-2-10-invalid"), &new).unwrap();
    fs::rename(new, &pdf).unwrap();
    let now = Instant::now();
    assert!(s.observe(vec![(ticket, stamp(&pdf))], now));
    assert_eq!(s.current().unwrap().status, Status::Stale);
    assert!(s.current().unwrap().run.is_none());
    s.prefs.watch = true;
    assert!(!s.observe(
        vec![(ticket, stamp(&pdf))],
        now + Duration::from_millis(300)
    ));
    assert!(s.observe(vec![(ticket, stamp(&pdf))], now + Duration::from_secs(1)));
    complete(&mut s);
    assert_eq!(s.current().unwrap().status, Status::Failed);
    fs::remove_file(&pdf).unwrap();
    let ticket = s.current().unwrap().ticket;
    assert!(s.observe(vec![(ticket, stamp(&pdf))], now));
    assert!(!s.observe(vec![(ticket, None)], now + Duration::from_secs(2)));
    assert_eq!(s.current().unwrap().status, Status::Stale);
}

#[test]
fn html_escapes_untrusted_names_and_messages_and_includes_errors() {
    let mut s = Session::default();
    s.open(vec![
        fixture("pdfua1-rule-7-2-10-invalid"),
        fixture("malformed"),
    ]);
    let mut run = s.dispatch().unwrap().validate();
    run.path = PathBuf::from("a&b<test>.pdf");
    run.result.as_mut().unwrap().failures[0].message = "<script>alert(1)</script>".into();
    let error = s.dispatch().unwrap().validate();
    let html = export::render(&[&run, &error], Format::Html, true).unwrap();
    for token in [
        "a&amp;b&lt;test&gt;.pdf",
        "&lt;script&gt;",
        "<nav",
        "<details",
        "object 41 0 R",
        "PDF-PARSE-001",
        "Table row contains an unexpected element",
    ] {
        assert!(html.contains(token), "{token}");
    }
    assert!(!html.contains("<script"));
}

#[gpui_kit::test]
async fn batch_inspection_and_preview_toggle(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        workspace::commands(cx);
    });
    let (handle, _view) = cx
        .update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, |w, c| {
                c.new(|c| Workspace::new(Preferences::default(), w, c))
            })
        })
        .await
        .unwrap();
    cx.update_window(handle, |_, w, c| {
        w.render_frame(c);
        w.click("open", c);
    })
    .unwrap();
    cx.simulate_path_prompt_response(|_| {
        Some(vec![fixture("canonical-pdfa-1b"), fixture("malformed")])
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, w, c| {
        w.render_frame(c);
        w.click("batch", c);
        w.click("check-visible", c);
        assert!(w.find("run-selected").visible());
        w.click(("inspect", 1u64), c);
        w.click("preview", c);
        assert!(w.find("fit-width").visible());
        w.click("preview", c);
        assert!(w.try_find("fit-width").is_none());
    })
    .unwrap();
}

#[test]
fn conflicting_and_invalid_declarations_can_be_overridden_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let source = std::fs::read(fixture("canonical-pdfa-1b")).unwrap();
    let cases = [
        (
            "<pdfaid:part>1</pdfaid:part>",
            "<pdfaid:part>x</pdfaid:part>",
            "pdfaid:part",
        ),
        (
            "<xmpMM:InstanceID>9Nn9PHg0BHW/5iaOlt4U6w==</xmpMM:InstanceID><xmpMM:DocumentID>FLSTiOLxf5Z4LY9h46xxDA==</xmpMM:DocumentID>",
            r#"<pdfuaid:part xmlns:pdfuaid="http://www.aiim.org/pdfua/ns/id/">1</pdfuaid:part>"#,
            "both PDF/A and PDF/UA",
        ),
    ];
    for (old, new, expected) in cases {
        let path = dir.path().join("test.pdf");
        let mut bytes = source.clone();
        let start = bytes
            .windows(old.len())
            .position(|v| v == old.as_bytes())
            .unwrap();
        bytes[start..start + old.len()].fill(b' ');
        bytes[start..start + new.len()].copy_from_slice(new.as_bytes());
        std::fs::write(&path, bytes).unwrap();
        let mut s = Session::default();
        s.open(vec![path]);
        complete(&mut s);
        let doc = s.current().unwrap();
        assert_eq!(doc.status, Status::NeedsProfile);
        let message = doc.run.as_ref().unwrap().json().error.unwrap().message;
        assert!(message.contains(expected), "{message}");
        s.request(doc.id, Some(Profile::PdfA1b), true);
        complete(&mut s);
        assert!(s.current().unwrap().run.as_ref().unwrap().result.is_ok());
    }
}

#[test]
fn independent_checks_and_csv_preserve_profiles_and_neutralize_formulas() {
    let mut s = Session::default();
    s.prefs.concurrency = 1;
    s.prefs.profile = Some(Profile::PdfA1b);
    s.open(vec![fixture("canonical-pdfa-1b")]);
    let first = s.dispatch().unwrap();
    s.add_profile(Profile::PdfUa1);
    s.add_profile(Profile::PdfUa1);
    assert!(s.dispatch().is_none());
    assert_eq!(s.docs.len(), 2);
    s.finish(first.ticket, first.validate());
    complete(&mut s);
    let mut runs = s
        .docs
        .iter_mut()
        .map(|d| d.run.take().unwrap())
        .collect::<Vec<_>>();
    for r in &mut runs {
        std::sync::Arc::get_mut(r).unwrap().path =
            PathBuf::from("private").join("  =1,\"quoted\".pdf");
    }
    let csv = export::render(&[&runs[0], &runs[1]], Format::Csv, true).unwrap();
    assert_eq!(csv.lines().count(), 3);
    assert!(csv.contains("PDF/A-1b") && csv.contains("PDF/UA-1"));
    assert!(!csv.contains("private"));
    assert_eq!(csv.matches("\"'  =1,\"\"quoted\"\".pdf\"").count(), 2);
    assert!(crate::comparison::summary(&runs[0], &runs[1]).is_none());
}

#[test]
fn compares_only_completed_runs_with_matching_coverage() {
    let mut s = Session::default();
    s.open(vec![fixture("pdfua1-rule-7-2-10-invalid")]);
    complete(&mut s);
    s.prefs.limits[0] = "200000".into();
    s.request(s.selected.unwrap(), None, true);
    let mut later = s.dispatch().unwrap().validate();
    let prior = s.current().unwrap().previous.as_ref().unwrap();
    let id = &prior.result.as_ref().unwrap().failures[0].rule_id;
    let summary =
        |new: &crate::session::Run| crate::comparison::summary(prior, new).unwrap().join("\n");
    assert!(summary(&later).contains(&format!("Still failing · {id}")));
    assert!(summary(&later).contains("Safety limits changed"));
    later.result.as_mut().unwrap().failures[0].rule_id = "another rule".into();
    assert!(summary(&later).contains(&format!("Resolved · {id}")));
    assert!(summary(&later).contains("Newly failing · another rule"));
    later.engine = "other";
    assert!(summary(&later).contains("Comparison unavailable"));
}

#[test]
fn all_locations_survive_pagination_and_private_exports() {
    let mut s = Session::default();
    s.open(vec![fixture("pdfua1-rule-7-2-10-invalid")]);
    let mut result = s.dispatch().unwrap().validate();
    let report = result.result.as_mut().unwrap();
    let f = &mut report.failures[0];
    let mut shared = f.locations[0].clone();
    shared.page_numbers = (1..=90).collect();
    f.locations = (1..=5000)
        .map(|object_number| {
            let mut loc = shared.clone();
            loc.object_number = object_number;
            if object_number != 5000 {
                loc.page_numbers.clear();
            }
            loc
        })
        .collect();
    let json = export::json(&result, true);
    assert_eq!(json.rules.unwrap().failed, 1);
    assert_eq!(json.failures[0].locations.len(), 5000);
    for kind in [Format::Text, Format::Html] {
        let text = export::render(&[&result], kind, true).unwrap();
        assert!(text.contains("object 5000 0 R"));
        assert!(text.contains("89, 90"));
    }
}

#[gpui_kit::test]
async fn keyboard_override_and_copy_report(cx: &mut TestAppContext) {
    cx.update(|c| {
        gpui_kit::init(c);
        workspace::commands(c);
    });
    let (handle, _view) = cx
        .update(|c| {
            gpui_kit::open_window(WindowOptions::default(), c, |w, c| {
                c.new(|c| Workspace::new(Preferences::default(), w, c))
            })
        })
        .await
        .unwrap();
    cx.update_window(handle, |_, w, c| {
        w.render_frame(c);
        w.press("secondary-o", c);
    })
    .unwrap();
    cx.simulate_path_prompt_response(|_| Some(vec![fixture("not-compliant-1")]));
    cx.run_until_parked();
    cx.update_window(handle, |_, w, c| {
        w.render_frame(c);
        assert!(w.find("retry").visible());
        assert_eq!(
            w.find("validation-error").role(),
            Some(gpui_kit::Role::Label)
        );
        assert!(w.try_find("rule-counts").is_none());
    })
    .unwrap();
    for key in ["tab", "tab", "tab", "space", "down", "enter", "secondary-r"] {
        cx.update_window(handle, |_, w, c| {
            w.render_frame(c);
            w.press(key, c);
        })
        .unwrap();
        cx.run_until_parked();
    }
    cx.run_until_parked();
    cx.update_window(handle, |_, w, c| {
        w.render_frame(c);
        assert!(w.find("search").visible());
        for _ in 0..20 {
            if w.find("copy").focused() == Some(true) {
                break;
            }
            w.press("tab", c);
        }
        assert_eq!(w.find("copy").focused(), Some(true));
        w.press("space", c);
        let text = c.read_from_clipboard().unwrap().text().unwrap();
        assert!(text.contains("PDF/A-1b") && text.contains("ISO 19005-1"));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn french_interface_browses_the_catalogue_and_inspects_real_documents(
    cx: &mut TestAppContext,
) {
    cx.update(|c| {
        gpui_kit::init(c);
        workspace::commands(c);
    });
    let (handle, _view) = cx
        .update(|c| {
            gpui_kit::open_window(WindowOptions::default(), c, |w, c| {
                let prefs = Preferences {
                    language: crate::i18n::Language::French,
                    ..Default::default()
                };
                c.new(|c| Workspace::new(prefs, w, c))
            })
        })
        .await
        .unwrap();
    cx.update_window(handle, |_, w, c| {
        w.render_frame(c);
        assert_eq!(w.find("open").label(), Some("Ouvrir des PDF…"));
        w.click("rules", c);
        w.click("2u", c);
        w.click("after", c);
        assert!(w.find("before").visible());
        w.press("escape", c);
        w.press("secondary-o", c);
    })
    .unwrap();
    cx.simulate_path_prompt_response(|_| Some(vec![fixture("pdfua1-rule-7-2-10-invalid")]));
    cx.run_until_parked();
    cx.update_window(handle, |_, w, c| {
        w.render_frame(c);
        w.click("properties", c);
        w.click("metadata", c);
        assert!(w.find("back-inspector").visible());
        w.press("escape", c);
        w.click("structure", c);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, w, c| {
        w.render_frame(c);
        assert!(w.find("after").visible());
        w.click(("branch", 0usize), c);
        assert!(w.try_find("after").is_none());
        w.press("escape", c);
        assert!(w.find("structure").visible());
    })
    .unwrap();
}
