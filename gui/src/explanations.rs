//! Reviewed descriptions of individual engine tests. The original observation
//! and all locations remain available alongside this copy.
pub fn explanation(id: &str) -> Option<(&'static str, &'static str)> {
    Some(match id {
        "ISO 14289-1:2014:5:1" => (
            "PDF/UA identification is missing",
            "PDF/UA requires an identification schema in XMP metadata. Without it, readers cannot identify the accessibility standard the document declares.",
        ),
        "ISO 14289-1:2014:5:2" => (
            "Unexpected PDF/UA part",
            "PDF/UA-1 requires a part value of 1. Readers rely on this value to interpret the declaration.",
        ),
        "ISO 14289-1:2014:7.1:8" => (
            "Document metadata is missing or invalid",
            "The catalog must reference an XML metadata stream. Readers use this stream to locate information about the document.",
        ),
        "ISO 14289-1:2014:7.1:9" => (
            "Document title unavailable",
            "PDF/UA requires a title in the catalog’s XMP metadata. A descriptive title helps people distinguish open documents.",
        ),
        "ISO 14289-1:2014:7.1:11" => (
            "Logical structure root is missing",
            "The catalog must identify the root of the structure tree. Assistive technology uses that tree to navigate the document.",
        ),
        "ISO 14289-1:2014:7.1:5" => (
            "Custom tag has no standard role",
            "A custom structure type must map to a standard type so readers can determine its meaning.",
        ),
        "ISO 14289-1:2014:7.1:6" => (
            "Circular role mapping",
            "Mappings between structure types must terminate. A cycle prevents readers from resolving a tag’s role.",
        ),
        "ISO 14289-1:2014:7.2:10" => (
            "Table row contains an unexpected element",
            "A table row must contain header or data cells. Other children can disrupt how a screen reader relates cells to their headers.",
        ),
        "ISO 14289-1:2014:7.18.1:2" => (
            "Annotation has no accessible description",
            "The annotation needs a text description in its contents or enclosing structure. Without it a reader may have no text to announce.",
        ),
        "ISO 19005-1:2005:6.1.3:1" | "ISO 19005-2:2011:6.1.3:1" | "ISO 19005-3:2012:6.1.3:1" => (
            "File identifier missing",
            "PDF/A requires a file identifier in the applicable trailer. Archives use identifiers to distinguish documents and revisions.",
        ),
        "ISO 19005-1:2005:6.7.11:1" | "ISO 19005-2:2011:6.6.4:1" | "ISO 19005-3:2012:6.6.4:1" => (
            "PDF/A identification unavailable",
            "PDF/A requires an identification schema in XMP. Without a readable declaration an archive cannot identify the claimed profile.",
        ),
        _ => return None,
    })
}
