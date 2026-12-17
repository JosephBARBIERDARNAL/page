//! Index the actual identifiers used by the local engine, without shipping
//! validator source or inferring the catalogue from sample reports.
use regex::Regex;
use std::{collections::BTreeSet, env, fs, path::PathBuf};
fn main() {
    let path = "../crates/page_validation/src/validation.rs";
    println!("cargo:rerun-if-changed={path}");
    let source = fs::read_to_string(path).unwrap();
    let (production, _) = source.split_once("#[cfg(test)]").unwrap();
    let ua = Regex::new(r#""(ISO 14289-1:2014:[0-9.:]+)""#).unwrap();
    let mut ids = BTreeSet::new();
    for caps in ua.captures_iter(production) {
        ids.insert(format!("ua1\t{}", &caps[1]));
    }
    let pdfa = Regex::new(
        r#"iso_pdfa_rule_id!\(\s*profile,\s*"([^"]*)",\s*"([^"]*)",\s*"([^"]*)"\s*,?\s*\)"#,
    )
    .unwrap();
    assert_eq!(
        pdfa.captures_iter(production).count(),
        production.matches("iso_pdfa_rule_id!(").count(),
        "Review new PDF/A identifier syntax"
    );
    for caps in pdfa.captures_iter(production) {
        for (part, year) in [(1, 2005), (2, 2011), (3, 2012)] {
            let code = &caps[part];
            if code.is_empty() {
                continue;
            }
            // The tagged-document and Unicode blocks are gated by conformance
            // level in collect_validation_failures. Other IDs apply to the part.
            let levels = match (part, code) {
                (
                    1,
                    "6.3.8:1" | "6.8.2.2:1" | "6.8.3.3:1" | "6.8.3.4:1" | "6.8.3.4:2" | "6.8.4:1",
                ) => "a",
                (1, _) => "ab",
                (
                    _,
                    "6.7.2.2:1" | "6.7.3.3:1" | "6.7.3.4:1" | "6.7.3.4:2" | "6.7.3.4:3" | "6.7.4:1"
                    | "6.2.11.7.3:1",
                ) => "a",
                (_, "6.2.11.7.2:1" | "6.2.11.7.2:2") => "au",
                _ => "abu",
            };
            for level in levels.chars() {
                ids.insert(format!("{part}{level}\tISO 19005-{part}:{year}:{code}"));
            }
        }
    }
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("rules.tsv"),
        ids.into_iter().collect::<Vec<_>>().join("\n"),
    )
    .unwrap();
}
