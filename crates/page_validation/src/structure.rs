//! Provides a bounded, read-only view of the PDF logical structure and normalized metadata.
//! The structure walk follows only the catalog's structure root and child entries, records shared references once and never interprets actions or content streams.

use std::{collections::BTreeSet, path::Path};

use lopdf::{Document, Object};

use crate::{
    PageError, PdfDocument, PdfError, SafetyLimits,
    catalog::resolve_catalog,
    model::{enforce_object_limit, load_document},
    object_resolution::resolve_optional,
    validation::read_file,
};

/// An entry in a depth-first traversal of the logical structure.
#[derive(Debug)]
#[non_exhaustive]
pub struct StructureEntry {
    pub depth: usize,
    pub object: Option<(u32, u16)>,
    pub role: String,
    pub marked_content_id: Option<i64>,
    pub repeated: bool,
}

/// A finite prefix of the structure in reading order. An absent root yields no entries.
#[derive(Debug, Default)]
#[non_exhaustive]
pub struct StructureTree {
    pub entries: Vec<StructureEntry>,
    pub truncated: bool,
}

/// Inspects at most 10,000 structure entries with names capped at 256 bytes.
/// Reference chains and tree depth respect the supplied reference-depth limit.
pub fn inspect_structure(
    path: impl AsRef<Path>,
    limits: &SafetyLimits,
) -> Result<StructureTree, PageError> {
    let bytes = read_file(path.as_ref(), limits)?;
    let scan = crate::syntax::scan_raw_index(&bytes, limits)?;
    let document = load_document(&bytes, limits, &scan)?;
    enforce_object_limit(&document, limits)?;
    let catalog = resolve_catalog(&document, limits)?.ok_or(PdfError::InvalidCatalog)?;
    let Ok(root) = catalog.dictionary.get(b"StructTreeRoot") else {
        return Ok(StructureTree::default());
    };
    Ok(walk(&document, root, limits)?)
}

fn walk(doc: &Document, root: &Object, limits: &SafetyLimits) -> Result<StructureTree, PdfError> {
    const MAX: usize = 10_000;
    let mut tree = StructureTree::default();
    let mut stack = vec![(std::slice::from_ref(root).iter(), 0usize)];
    let mut visited = BTreeSet::new();
    let mut work = 0;
    while let Some((siblings, depth)) = stack.last_mut() {
        let Some(raw) = siblings.next() else {
            stack.pop();
            continue;
        };
        let depth = *depth;
        if work >= MAX {
            tree.truncated = true;
            break;
        }
        work += 1;
        if depth > limits.max_reference_depth {
            return Err(PdfError::ReferenceDepth(limits.max_reference_depth));
        }
        let object = raw.as_reference().ok();
        let repeated = object.is_some_and(|id| !visited.insert(id));
        let value = resolve_optional(doc, raw, limits.max_reference_depth)?;
        let mut role = String::new();
        let mut marked_content_id = None;
        match value {
            Some(Object::Array(items)) if !repeated => {
                stack.push((items.iter(), depth));
                continue;
            }
            Some(Object::Dictionary(dict)) => {
                if let Ok(name) = dict.get(b"S").or_else(|_| dict.get(b"Type"))
                    && let Some(Object::Name(bytes)) =
                        resolve_optional(doc, name, limits.max_reference_depth)?
                {
                    tree.truncated |= bytes.len() > 256;
                    role = String::from_utf8_lossy(bytes.get(..256).unwrap_or(bytes)).into_owned();
                }
                marked_content_id = dict.get(b"MCID").ok().and_then(|v| v.as_i64().ok());
                if !repeated && let Ok(k) = dict.get(b"K") {
                    stack.push((std::slice::from_ref(k).iter(), depth + 1));
                }
            }
            Some(Object::Integer(id)) => marked_content_id = Some(*id),
            _ => {}
        }
        tree.entries.push(StructureEntry {
            depth,
            object,
            role,
            marked_content_id,
            repeated,
        });
    }
    Ok(tree)
}

impl PdfDocument {
    /// Iterates document information entries and normalized XMP fields retained by validation.
    pub fn metadata_fields(&self) -> impl Iterator<Item = (&str, &str)> {
        let info = self
            .info
            .values
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()));
        let xmp = self
            .xmp
            .iter()
            .flat_map(|x| {
                [
                    ("dc:title", &x.title_x_default),
                    ("dc:creator", &x.creators),
                    ("dc:description", &x.description_x_default),
                    ("pdf:Keywords", &x.keywords),
                    ("pdf:Producer", &x.producers),
                    ("xmp:CreatorTool", &x.creator_tools),
                    ("xmp:CreateDate", &x.create_dates),
                    ("xmp:ModifyDate", &x.modify_dates),
                    ("pdfaid:part", &x.pdfa_parts),
                    ("pdfaid:conformance", &x.pdfa_conformances),
                    ("pdfuaid:part", &x.pdfua_parts),
                ]
            })
            .flat_map(|(key, values)| values.iter().map(move |value| (key, value.as_str())));
        info.chain(xmp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::dictionary;
    #[test]
    fn terminates_cycles_and_limits_fanout() {
        let mut document = Document::new();
        let id = document.new_object_id();
        document.objects.insert(
            id,
            Object::Dictionary(dictionary! {"S"=>"P","K"=>Object::Reference(id)}),
        );
        let root = Object::Reference(id);
        let tree = walk(&document, &root, &SafetyLimits::default()).unwrap();
        assert_eq!(tree.entries.len(), 2);
        assert!(tree.entries.last().unwrap().repeated);
        let wide = Object::Array(vec![Object::Integer(1); 20_000]);
        let tree = walk(&document, &wide, &SafetyLimits::default()).unwrap();
        assert!(tree.truncated);
        assert!(tree.entries.len() <= 10_000);
    }

    #[test]
    fn inspects_real_structure_and_rejects_excess_input() {
        let pdf = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/pdfua1-rule-7-2-10-invalid.pdf");
        let tree = inspect_structure(&pdf, &SafetyLimits::default()).unwrap();
        assert!(tree.entries.iter().any(|entry| entry.role == "TR"));
        assert!(matches!(
            inspect_structure(pdf, &SafetyLimits::default().with_max_input_size(10)),
            Err(PageError::Pdf(PdfError::InputTooLarge { .. }))
        ));
        let report = crate::validate_pdf_bytes(
            include_bytes!("../tests/fixtures/canonical-pdfa-1b.pdf"),
            &crate::ValidationOptions::default(),
        )
        .unwrap();
        assert!(
            report
                .document
                .metadata_fields()
                .any(|(key, value)| key == "pdfaid:part" && value == "1")
        );
    }
}
