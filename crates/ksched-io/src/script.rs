//! Reading a script file: `.fdx` (Final Draft) and `.sex` (a Scheduling Export).
//!
//! A `.sex` file is read as records (`ssi.rs`), labelled text or Final Draft XML, whichever it is.
//! Anything else is refused clearly.

use ksched_core::History;
use ksched_core::command::CommandError;
use thiserror::Error;

use crate::fdx::{self, FdxError};
use crate::scene::{ImportSummary, ScriptScene, add_scenes};
use crate::{sex, ssi};

#[derive(Debug, Error)]
pub enum ScriptError {
    #[error("not a script this version can read ({0})")]
    Unrecognized(String),
    /// Movie Magic Scheduling's own file.
    #[error(
        "Movie Magic's own files are encrypted; turn it into a .sex file first, for example with Filmustage"
    )]
    MovieMagic,
    #[error(transparent)]
    Fdx(#[from] FdxError),
    #[error(transparent)]
    Command(#[from] CommandError),
}

/// What a script file says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Script {
    pub scenes: Vec<ScriptScene>,
    /// The name of the revision it is in.
    pub revision: Option<String>,
    /// It has tags, and none of them could be matched to the text.
    pub unread_tags: bool,
    /// How many scenes were left out because the file has its whole list more than once.
    pub repeated: usize,
}

/// Something worth telling the user about an import.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptNote {
    /// The file has tags that could not be read.
    TagsNotImported,
    /// The file has all its scenes more than once. So many were left out.
    Repeated(usize),
}

#[derive(Debug, PartialEq, Eq)]
pub struct ScriptImport {
    pub summary: ImportSummary,
    pub notes: Vec<ScriptNote>,
}

/// File extensions the importer offers. `.mmsx` is there so that choosing one says what to do instead.
pub const EXTENSIONS: [&str; 3] = ["fdx", "sex", "mmsx"];

/// How a file of Movie Magic Scheduling 10 begins. The rest is encrypted.
const MOVIE_MAGIC: &[u8; 4] = b"MMS2";

/// Reads a script. `extension` is the file's extension without the dot, in any case.
pub fn read_script(extension: &str, bytes: &[u8]) -> Result<Script, ScriptError> {
    let ext = extension.to_ascii_lowercase();
    let refuse = |why: &str| Err(ScriptError::Unrecognized(format!(".{ext}{why}")));
    if bytes.starts_with(MOVIE_MAGIC) {
        return Err(ScriptError::MovieMagic);
    }
    if ext == "sex" && bytes.starts_with(ssi::MAGIC) {
        return match ssi::read(bytes) {
            Some(script) => Ok(script),
            None => refuse(": damaged, or without scenes"),
        };
    }
    if !EXTENSIONS.contains(&ext.as_str()) || bytes.contains(&0) {
        return refuse("");
    }
    let text = match std::str::from_utf8(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes)) {
        Ok(text) => text.to_string(),
        Err(_) if ext == "sex" => sex::decode(bytes),
        // Final Draft writes UTF-8.
        Err(_) => return refuse(": the text is not UTF-8"),
    };
    if text.trim_start().starts_with('<') {
        return Ok(fdx::read(&text)?);
    }
    match sex::read(&text).filter(|_| ext == "sex") {
        Some(script) => Ok(script),
        None if ext == "sex" => refuse(": no scenes found"),
        None => refuse(": not an XML file"),
    }
}

/// Imports a script as one undoable step.
pub fn import_script(
    extension: &str,
    bytes: &[u8],
    history: &mut History,
) -> Result<ScriptImport, ScriptError> {
    let script = read_script(extension, bytes)?;
    let summary = add_scenes(&script.scenes, history)?;
    let tags = script.unread_tags.then_some(ScriptNote::TagsNotImported);
    let repeated = (script.repeated > 0).then_some(ScriptNote::Repeated(script.repeated));
    Ok(ScriptImport {
        summary,
        notes: tags.into_iter().chain(repeated).collect(),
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
            "<TagData><Tags><Tag Number=\"1\"/></Tags></TagData></FinalDraft>",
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
            import_script("mmsx", b"MMS2\x00\xFF", &mut h),
            Err(ScriptError::MovieMagic)
        ));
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
