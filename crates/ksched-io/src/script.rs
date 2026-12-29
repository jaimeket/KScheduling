//! Importing a script file: `.fdx` (Final Draft) and `.sex` (a Final Draft tagging export).
//!
//! Scenes and speaking characters are imported from both (a `.sex` file is Final Draft XML). The
//! **tags** a `.sex` file carries are not read yet: their structure is not documented and no
//! sample file was available when this was written. When tag data is present the import says so
//! instead of pretending it was used. Anything that is not Final Draft XML is refused clearly.

use ksched_core::History;
use thiserror::Error;

use crate::fdx::{self, FdxError, ImportSummary};

#[derive(Debug, Error)]
pub enum ScriptError {
    #[error("not a script this version can read ({0})")]
    Unrecognized(String),
    #[error(transparent)]
    Fdx(#[from] FdxError),
}

/// Something worth telling the user about an import.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptNote {
    /// The file has tag data (elements tagged in the script) that was not imported.
    TagsNotImported,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ScriptImport {
    pub summary: ImportSummary,
    pub notes: Vec<ScriptNote>,
}

/// File extensions the importer offers.
pub const EXTENSIONS: [&str; 2] = ["fdx", "sex"];

/// Whether the XML carries tagging data: elements Final Draft names `Tag...`.
fn has_tag_data(xml: &str) -> bool {
    roxmltree::Document::parse(xml)
        .map(|doc| {
            doc.descendants()
                .any(|n| n.is_element() && n.tag_name().name().starts_with("Tag"))
        })
        .unwrap_or(false)
}

/// Imports a script. `extension` is the file's extension without the dot, in any case.
pub fn import_script(
    extension: &str,
    bytes: &[u8],
    history: &mut History,
) -> Result<ScriptImport, ScriptError> {
    let ext = extension.to_ascii_lowercase();
    if !EXTENSIONS.contains(&ext.as_str()) {
        return Err(ScriptError::Unrecognized(format!(".{ext}")));
    }
    // Final Draft writes UTF-8 (with or without a byte order mark).
    let text = std::str::from_utf8(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes))
        .map_err(|_| ScriptError::Unrecognized(format!(".{ext}: the text is not UTF-8")))?;
    if !text.trim_start().starts_with('<') {
        return Err(ScriptError::Unrecognized(format!(
            ".{ext}: not an XML file"
        )));
    }
    let tags = ext == "sex" && has_tag_data(text);
    let summary = fdx::import(text, history)?;
    Ok(ScriptImport {
        summary,
        notes: if tags {
            vec![ScriptNote::TagsNotImported]
        } else {
            Vec::new()
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksched_core::Schedule;

    const FDX: &str = r#"<?xml version="1.0"?><FinalDraft><Content>
<Paragraph Type="Scene Heading"><Text>INT. KITCHEN - DAY</Text></Paragraph>
<Paragraph Type="Character"><Text>ANA</Text></Paragraph></Content></FinalDraft>"#;

    fn history() -> History {
        History::new(Schedule::with_builtin_categories("T"))
    }

    #[test]
    fn fdx_imports_scenes_and_cast_with_no_notes() {
        let mut h = history();
        let r = import_script("FDX", FDX.as_bytes(), &mut h).unwrap();
        assert_eq!(r.summary.scenes, 1);
        assert!(r.notes.is_empty());
    }

    #[test]
    fn a_sex_file_imports_scenes_and_cast_and_says_when_it_has_tags_it_did_not_read() {
        let tagged = FDX.replace(
            "</FinalDraft>",
            "<TagData><TagCategories/></TagData></FinalDraft>",
        );
        let mut h = history();
        let r = import_script("sex", tagged.as_bytes(), &mut h).unwrap();
        assert_eq!(
            (r.summary.scenes, r.notes.as_slice()),
            (1, &[ScriptNote::TagsNotImported][..])
        );
        assert_eq!(h.schedule().panel_elements().count(), 1);
        // An untagged .sex says nothing about tags.
        let mut h = history();
        assert!(
            import_script("sex", FDX.as_bytes(), &mut h)
                .unwrap()
                .notes
                .is_empty()
        );
    }

    #[test]
    fn anything_else_is_refused_without_touching_the_schedule() {
        let mut h = history();
        let before = h.schedule().clone();
        for (ext, bytes) in [
            ("sex", &b"\x00\x01binary"[..]),
            ("sex", &b"plain text"[..]),
            ("pdf", &b"%PDF"[..]),
            ("fdx", &[0xFF, 0xFE, b'<', 0][..]),
        ] {
            assert!(
                matches!(
                    import_script(ext, bytes, &mut h),
                    Err(ScriptError::Unrecognized(_))
                ),
                "{ext}"
            );
        }
        assert!(matches!(
            import_script("sex", b"<html/>", &mut h),
            Err(ScriptError::Fdx(FdxError::NotFdx))
        ));
        assert_eq!(h.schedule(), &before);
        // A byte order mark in front is fine.
        let mut with_bom = b"\xEF\xBB\xBF".to_vec();
        with_bom.extend_from_slice(FDX.as_bytes());
        assert!(import_script("fdx", &with_bom, &mut h).is_ok());
    }
}
