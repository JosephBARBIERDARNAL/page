//! Poll path identities as well as modification times. An atomic replacement
//! during validation invalidates the run even if a watcher missed the save.
use crate::session::{Id, Session, Status};
use std::{
    path::Path,
    time::{Duration, Instant, SystemTime},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub len: u64,
    modified: Option<SystemTime>,
    created: Option<SystemTime>,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
}

pub fn stamp(path: &Path) -> Option<Stamp> {
    let m = path.metadata().ok()?;
    Some(Stamp {
        len: m.len(),
        modified: m.modified().ok(),
        created: m.created().ok(),
        #[cfg(unix)]
        identity: {
            use std::os::unix::fs::MetadataExt;
            (m.dev(), m.ino(), m.ctime(), m.ctime_nsec())
        },
    })
}

impl Session {
    pub fn observe(&mut self, observations: Vec<(Id, Option<Stamp>)>, now: Instant) -> bool {
        let mut changed = false;
        for (ticket, value) in observations {
            let Some(d) = self.docs.iter_mut().find(|d| d.ticket == ticket) else {
                continue;
            };
            if d.run.is_none() && d.status != Status::Stale {
                continue;
            }
            if d.stamp != value {
                d.stamp = value;
                d.changed_at = Some(now);
                d.status = Status::Stale;
                d.previous = d.run.take().or(d.previous.take());
                changed = true;
            } else if self.prefs.watch
                && value.is_some()
                && d.changed_at.is_some_and(|at| {
                    now.saturating_duration_since(at) >= Duration::from_millis(800)
                })
            {
                let (id, profile) = (d.id, d.profile);
                self.request(id, profile, true);
                changed = true;
            }
        }
        changed
    }
}
