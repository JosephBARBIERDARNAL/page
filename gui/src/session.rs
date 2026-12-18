use crate::changes::{Stamp, stamp};
use crate::preferences::{self, Preferences};
use chrono::{DateTime, Utc};
use page_validation::{
    JsonValidationReport, ValidationErrorKind, ValidationOptions, ValidationProfile as Profile,
    ValidationReport, validate_pdf,
};
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

pub type Id = u64;

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Status {
    Ready,
    Pending,
    Validating,
    Passed,
    Failed,
    NeedsProfile,
    Error,
    Stale,
    Cancelled,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ready => "Ready",
            Self::Pending => "Pending",
            Self::Validating => "Validating",
            Self::Passed => "Passed",
            Self::Failed => "Failed",
            Self::NeedsProfile => "Needs profile",
            Self::Error => "Unable to validate",
            Self::Stale => "Out of date",
            Self::Cancelled => "Cancelled",
        }
    }
}

pub struct Run {
    pub engine: &'static str,
    pub limits: Vec<String>,
    pub requested: Option<Profile>,
    pub path: PathBuf,
    pub date: DateTime<Utc>,
    pub elapsed: Duration,
    pub bytes: Option<u64>,
    pub stamp: Option<Stamp>,
    changed: bool,
    pub result: Result<ValidationReport, (ValidationErrorKind, JsonValidationReport)>,
}

impl Run {
    pub fn status(&self) -> Status {
        match &self.result {
            Ok(r) if r.is_compliant => Status::Passed,
            Ok(_) => Status::Failed,
            Err((ValidationErrorKind::Profile, _)) => Status::NeedsProfile,
            Err(_) => Status::Error,
        }
    }

    pub fn profile(&self) -> Option<Profile> {
        self.result
            .as_ref()
            .map(|r| r.profile)
            .ok()
            .or(self.requested)
    }

    pub fn json(&self) -> JsonValidationReport {
        match &self.result {
            Ok(report) => report.json_report(),
            Err((_, json)) => json.clone(),
        }
    }
}

pub struct Check {
    settings: Vec<String>,
    pub ticket: Id,
    pub path: PathBuf,
    pub profile: Option<Profile>,
    pub limits: page_validation::SafetyLimits,
}

impl Check {
    pub fn validate(self) -> Run {
        let options = ValidationOptions::default()
            .profile(self.profile)
            .limits(self.limits);
        let before = stamp(&self.path);
        let bytes = before.map(|s| s.len);
        let start = Instant::now();
        let result = validate_pdf(&self.path, &options).map_err(|error| {
            (
                error.kind(),
                JsonValidationReport::from_validation_error(
                    Some(self.path.display().to_string()),
                    self.profile,
                    error,
                ),
            )
        });
        let after = stamp(&self.path);
        Run {
            engine: crate::export::VERSION,
            limits: self.settings,
            stamp: after,
            changed: before != after,
            requested: self.profile,
            path: self.path,
            date: Utc::now(),
            elapsed: start.elapsed(),
            bytes,
            result,
        }
    }
}

pub struct Document {
    pub id: Id,
    pub path: PathBuf,
    pub profile: Option<Profile>,
    pub status: Status,
    pub run: Option<Arc<Run>>,
    pub previous: Option<Arc<Run>>,
    pub stamp: Option<Stamp>,
    pub changed_at: Option<Instant>,
    pub ticket: Id,
}

impl Document {
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
}

#[derive(Default)]
pub struct Session {
    pub docs: Vec<Document>,
    pub selected: Option<Id>,
    pub prefs: Preferences,
    pub sidebar: bool,
    serial: Id,
    active: usize,
}

impl Session {
    pub fn current(&self) -> Option<&Document> {
        self.docs.iter().find(|doc| Some(doc.id) == self.selected)
    }

    pub fn open(&mut self, paths: Vec<PathBuf>) {
        let mut first = None;
        let mut known = self
            .docs
            .iter()
            .rev()
            .map(|d| (d.path.clone(), d.id))
            .collect::<std::collections::HashMap<_, _>>();
        for path in paths {
            if let Some(&id) = known.get(&path) {
                first.get_or_insert(id);
                continue;
            }
            if self.prefs.remember {
                self.prefs.recent.retain(|p| *p != path);
                self.prefs.recent.insert(0, path.clone());
                self.prefs.recent.truncate(10);
            }
            self.serial += 1;
            let id = self.serial;
            known.insert(path.clone(), id);
            self.docs.push(Document {
                id,
                path,
                profile: self.prefs.profile,
                status: if self.prefs.automatic {
                    Status::Pending
                } else {
                    Status::Ready
                },
                run: None,
                previous: None,
                stamp: None,
                changed_at: None,
                ticket: id,
            });
            first.get_or_insert(id);
        }
        self.selected = first.or(self.selected);
        self.sidebar = self.docs.len() > 1;
    }

    pub fn add_profile(&mut self, profile: Profile) {
        let Some(doc) = self.current() else { return };
        let path = doc.path.clone();
        if let Some(existing) = self
            .docs
            .iter()
            .find(|d| d.path == path && d.profile == Some(profile))
        {
            self.selected = Some(existing.id);
            return;
        }
        self.serial += 1;
        let id = self.serial;
        self.docs.push(Document {
            id,
            path,
            profile: Some(profile),
            ticket: id,
            run: None,
            previous: None,
            stamp: None,
            changed_at: None,
            status: Status::Pending,
        });
        self.selected = Some(id);
        self.sidebar = true;
    }

    pub fn close(&mut self, all: bool) {
        self.docs.retain(|d| !all && Some(d.id) != self.selected);
        self.selected = self.docs.first().map(|d| d.id);
        self.sidebar &= self.docs.len() > 1;
    }

    pub fn request(&mut self, id: Id, profile: Option<Profile>, enqueue: bool) {
        if let Some(doc) = self.docs.iter_mut().find(|d| d.id == id) {
            self.serial += 1;
            doc.ticket = self.serial;
            doc.profile = profile;
            doc.changed_at = None;
            if let Some(run) = doc.run.take() {
                doc.previous = Some(run);
            }
            doc.status = if enqueue {
                Status::Pending
            } else {
                Status::Ready
            };
        }
    }

    pub fn cancel(&mut self) {
        if let Some(doc) = self
            .docs
            .iter_mut()
            .find(|d| Some(d.id) == self.selected && d.status == Status::Pending)
        {
            doc.status = Status::Cancelled;
        }
    }

    // Only dispatched calls count against concurrency, even when their row disappears.
    pub fn dispatch(&mut self) -> Option<Check> {
        if self.active >= self.prefs.concurrency {
            return None;
        }
        let doc = self
            .docs
            .iter_mut()
            .filter(|d| d.status == Status::Pending)
            .min_by_key(|d| d.ticket)?;
        let limits = preferences::parse(&self.prefs.limits).ok()?;
        doc.status = Status::Validating;
        self.active += 1;
        Some(Check {
            settings: self.prefs.limits.clone(),
            ticket: doc.ticket,
            path: doc.path.clone(),
            profile: doc.profile,
            limits,
        })
    }

    pub fn finish(&mut self, ticket: Id, run: Run) -> Option<Id> {
        self.active -= 1;
        let doc = self.docs.iter_mut().find(|d| d.ticket == ticket)?;
        doc.stamp = run.stamp;
        if run.changed {
            doc.status = Status::Stale;
            doc.changed_at = Some(Instant::now());
            return Some(doc.id);
        }
        doc.status = run.status();
        doc.run = Some(Arc::new(run));
        Some(doc.id)
    }
}
