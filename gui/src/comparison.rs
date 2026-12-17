//! Compare failed rule identifiers for two completed runs of the same coverage.
use crate::session::Run;
use std::collections::BTreeSet;

pub fn summary(old: &Run, new: &Run) -> Option<Vec<String>> {
    if old.path != new.path || old.profile() != new.profile() {
        return None;
    }
    let (a, b) = (old.result.as_ref().ok()?, new.result.as_ref().ok()?);
    if old.engine != new.engine || a.rules.total != b.rules.total {
        return Some(vec![format!(
            "Coverage changed from page {} ({} rules) to page {} ({} rules). Comparison unavailable.",
            old.engine, a.rules.total, new.engine, b.rules.total
        )]);
    }
    let before = a
        .failures
        .iter()
        .map(|f| f.rule_id.as_str())
        .collect::<BTreeSet<_>>();
    let after = b
        .failures
        .iter()
        .map(|f| f.rule_id.as_str())
        .collect::<BTreeSet<_>>();
    let mut lines = vec![format!(
        "Previous check · {} · page {}",
        old.date.format("%Y-%m-%d %H:%M UTC"),
        old.engine
    )];
    if old.limits != new.limits {
        lines.push("Safety limits changed between runs.".into());
    }
    if old.requested != new.requested {
        lines.push("The profile selection method changed.".into());
    }
    for (label, ids) in [
        (
            "Newly failing",
            after.difference(&before).copied().collect::<Vec<_>>(),
        ),
        (
            "Still failing",
            before.intersection(&after).copied().collect(),
        ),
        ("Resolved", before.difference(&after).copied().collect()),
    ] {
        lines.push(format!(
            "{label} · {}",
            if ids.is_empty() {
                "None".into()
            } else {
                ids.join(", ")
            }
        ));
    }
    Some(lines)
}
