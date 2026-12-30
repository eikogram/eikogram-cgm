//! # conform — the CGM conformance lens
//!
//! The conformance lens for CGM runs the WebCGM 2.1 profile over a CGM
//! metafile and renders the findings as a diagnostics-v1 [`Report`]
//! (`eikogram::diagnostics`), the same model the Ruby `eikogram-cgm-conform`
//! gem returns.
//!
//! The lens is a read-only view over the document: it accepts the metafile
//! octets (binary or clear text) or a parsed [`Document`] and never
//! modifies the document.
//!
//! ## Profile
//!
//! The lens defines one profile, `webcgm-2.1` (argument name `webcgm21`,
//! the only profile, and the default). Each diagnostic carries the
//! snake-case diagnostic code as `kind` and its requirement id
//! `webcgm.<code>` (for example `missing_profile_id` /
//! `webcgm.missing_profile_id`), the code and byte offset in `context`, a
//! binary location at the offending element's byte offset, and the W3C
//! WebCGM 2.1 citation.
//!
//! ```ignore
//! let report = eikogram_cgm::conform::validate(&cgm_bytes, None)?;
//! assert_eq!(report.profile.id, "webcgm-2.1");
//! for diagnostic in report.diagnostics() {
//!     println!("{} {}: {}", diagnostic.severity, diagnostic.requirement_id, diagnostic.message);
//! }
//! ```

use std::fmt;

use eikogram::diagnostics::{
    BinaryLocation, Citation, Diagnostic, Location, Producer, Profile, Report, Severity,
};

use crate::webcgm;
use crate::Document;

/// The producer name reported by this lens.
pub const PRODUCER_NAME: &str = "eikogram-cgm";

/// The profile argument name (`webcgm21`).
pub const PROFILE_NAME: &str = "webcgm21";

/// The diagnostics-v1 profile id written in the report (`webcgm-2.1`),
/// as in the Ruby `eikogram-cgm-conform` gem.
pub const PROFILE_ID: &str = "webcgm-2.1";

/// The W3C WebCGM 2.1 Recommendation cited by the profile.
pub const WEBCGM_URI: &str = "https://www.w3.org/TR/WebCGM21/";

const WEBCGM_LABEL: &str = "WebCGM 2.1 (W3C Recommendation 17 December 2008)";

/// Why the lens could not produce a report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The bytes could not be parsed as a CGM metafile (binary or clear
    /// text).
    Decode(String),
    /// The named profile is not defined by this lens.
    UnknownProfile { name: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Decode(detail) => write!(f, "cannot parse CGM input: {detail}"),
            Error::UnknownProfile { name } => {
                write!(
                    f,
                    "unknown profile `{name}` for cgm: known profiles: {PROFILE_NAME}"
                )
            }
        }
    }
}

impl std::error::Error for Error {}

/// The WebCGM 2.1 profile's specification citation.
#[must_use]
pub fn profile_citations() -> Vec<Citation> {
    vec![Citation::new(WEBCGM_URI).with_label(WEBCGM_LABEL)]
}

/// Whether `profile` names the WebCGM 2.1 profile: `None` (the default),
/// the argument name `webcgm21`, or the report id `webcgm-2.1`.
fn accepts(profile: Option<&str>) -> Result<(), Error> {
    match profile {
        None | Some(PROFILE_NAME) | Some(PROFILE_ID) => Ok(()),
        Some(name) => Err(Error::UnknownProfile {
            name: name.to_string(),
        }),
    }
}

/// Validate CGM `bytes` (binary encoding ISO/IEC 8632-3 or clear-text
/// encoding ISO/IEC 8632-4) against the WebCGM 2.1 profile.
///
/// `profile` is `None` (the default), `webcgm21`, or `webcgm-2.1`.
///
/// # Errors
///
/// Returns [`Error::Decode`] when `bytes` are not a parseable CGM metafile
/// and [`Error::UnknownProfile`] for a profile the lens does not define.
pub fn validate(bytes: &[u8], profile: Option<&str>) -> Result<Report, Error> {
    accepts(profile)?;
    let document = if looks_like_clear_text(bytes) {
        Document::parse_cleartext(bytes).map_err(|error| Error::Decode(error.to_string()))?
    } else {
        Document::parse(bytes).map_err(|error| Error::Decode(error.to_string()))?
    };
    Ok(validate_document(&document))
}

/// Validate a parsed `document` against the WebCGM 2.1 profile.
///
/// The report's producers and diagnostics mirror the Ruby
/// `eikogram-cgm-conform` lens: `non_binary_encoding` for a clear-text
/// metafile, `webcgm.<code>` requirement ids, binary locations at the
/// offending element's byte offset.
#[must_use]
pub fn validate_document(document: &Document) -> Report {
    let citations = profile_citations();
    let validation = webcgm::validate(document);
    let diagnostics = validation
        .diagnostics()
        .iter()
        .map(|finding| {
            let code = code_name(finding.code);
            let offset = finding.offset as u64;
            Diagnostic::new(
                severity(finding.severity),
                code.clone(),
                format!("webcgm.{code}"),
                finding.message.clone(),
            )
            .with_citations(&citations)
            .with_context("code", code)
            .with_context("offset", offset)
            .with_location(Location::Binary(BinaryLocation::new().byte_offset(offset)))
        })
        .collect();
    Report::new(
        Producer::new(PRODUCER_NAME, env!("CARGO_PKG_VERSION")),
        Profile::new(PROFILE_ID, citations),
        diagnostics,
    )
}

fn severity(severity: webcgm::Severity) -> Severity {
    match severity {
        webcgm::Severity::Error => Severity::Error,
        webcgm::Severity::Warning => Severity::Warning,
    }
}

/// The snake-case wire code of a WebCGM diagnostic code, matching the Ruby
/// lens (`NonBinaryEncoding` -> `non_binary_encoding`).
fn code_name(code: webcgm::DiagnosticCode) -> String {
    let debug = format!("{code:?}");
    let mut name = String::with_capacity(debug.len() + 4);
    for (index, character) in debug.char_indices() {
        if character.is_ascii_uppercase() {
            if index > 0 {
                name.push('_');
            }
            name.push(character.to_ascii_lowercase());
        } else {
            name.push(character);
        }
    }
    name
}

/// Whether `bytes` start with a clear-text `BEGMF` element, after any
/// whitespace or `% ... %` comments (the Ruby lens's CLEAR_TEXT_START).
fn looks_like_clear_text(bytes: &[u8]) -> bool {
    let mut rest = bytes;
    loop {
        while let Some((first, tail)) = rest.split_first() {
            if first.is_ascii_whitespace() {
                rest = tail;
            } else {
                break;
            }
        }
        if let Some(after) = rest.strip_prefix(b"%") {
            if let Some(end) = after.iter().position(|&byte| byte == b'%') {
                rest = &after[end + 1..];
                continue;
            }
            return false;
        }
        break;
    }
    // `BEGMF` followed by a non-word character (the Ruby `\b`).
    rest.len() >= 5
        && rest[..5].eq_ignore_ascii_case(b"BEGMF")
        && !rest
            .get(5)
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_codes_map_to_the_ruby_snake_case_names() {
        assert_eq!(
            code_name(webcgm::DiagnosticCode::NonBinaryEncoding),
            "non_binary_encoding"
        );
        assert_eq!(
            code_name(webcgm::DiagnosticCode::MissingProfileId),
            "missing_profile_id"
        );
        assert_eq!(
            code_name(webcgm::DiagnosticCode::InvalidVdcExtent),
            "invalid_vdc_extent"
        );
        assert_eq!(
            code_name(webcgm::DiagnosticCode::MissingCharacterSetList),
            "missing_character_set_list"
        );
    }

    #[test]
    fn clear_text_detection_skips_whitespace_and_comments() {
        assert!(looks_like_clear_text(b"BEGMF 'p'; ENDMF;"));
        assert!(looks_like_clear_text(b"  \n\tBEGMF 'p';"));
        assert!(looks_like_clear_text(b"% a comment %\nBEGMF 'p';"));
        assert!(looks_like_clear_text(b"begmf 'p';"));
        assert!(!looks_like_clear_text(b"\x00\x2b"));
        assert!(!looks_like_clear_text(b"% unclosed comment"));
        assert!(!looks_like_clear_text(b"BEGMFX"));
    }
}
