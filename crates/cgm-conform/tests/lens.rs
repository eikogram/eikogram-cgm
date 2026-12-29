//! The CGM conformance lens: diagnostics-v1 reports over the WebCGM 2.1
//! profile of the eikogram-cgm model.

use eikogram_cgm::Document;
use eikogram_cgm_conform::{validate, validate_document, Error, PROFILE_ID};
use lens_core::{Location, Report, Severity};

fn short(class: u8, id: u8, params: &[u8]) -> Vec<u8> {
    if params.len() > 30 {
        let header = ((u16::from(class)) << 12) | ((u16::from(id) & 0x7F) << 5) | 31u16;
        let mut out = header.to_be_bytes().to_vec();
        let chunks: Vec<&[u8]> = params.chunks(0x7FFF).collect();
        for (index, chunk) in chunks.iter().enumerate() {
            let mut word = chunk.len() as u16 & 0x7FFF;
            if index + 1 < chunks.len() {
                word |= 0x8000;
            }
            out.extend_from_slice(&word.to_be_bytes());
            out.extend_from_slice(chunk);
            if chunk.len() % 2 == 1 {
                out.push(0);
            }
        }
        return out;
    }
    let header = ((u16::from(class)) << 12) | ((u16::from(id) & 0x7F) << 5) | params.len() as u16;
    let mut out = header.to_be_bytes().to_vec();
    out.extend_from_slice(params);
    if params.len() % 2 == 1 {
        out.push(0);
    }
    out
}

fn cat(parts: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for part in parts {
        out.extend_from_slice(part);
    }
    out
}

fn i16s(values: &[i64]) -> Vec<u8> {
    let mut out = Vec::new();
    for value in values {
        out.extend_from_slice(&(*value as i16).to_be_bytes());
    }
    out
}

fn string(value: &str) -> Vec<u8> {
    let mut out = vec![value.len() as u8];
    out.extend_from_slice(value.as_bytes());
    out
}

fn fixed16_16(value: f64) -> Vec<u8> {
    ((value * 65536.0).round() as i32).to_be_bytes().to_vec()
}

fn webcgm_prefix(description: &str) -> Vec<u8> {
    cat(&[
        short(0, 1, &string("webcgm")),
        short(1, 1, &i16s(&[1])),
        short(1, 2, &string(description)),
        short(1, 15, &string("DRAWINGPLUS")),
        short(1, 12, &i16s(&[1])),
        short(0, 3, &string("P")),
        short(2, 1, &cat(&[i16s(&[1]), fixed16_16(1.0)])),
        short(2, 6, &i16s(&[0, 0, 100, 100])),
        short(0, 4, &[]),
    ])
}

fn webcgm_suffix() -> Vec<u8> {
    cat(&[short(0, 5, &[]), short(0, 2, &[])])
}

fn valid_webcgm() -> Vec<u8> {
    cat(&[
        webcgm_prefix("ProfileId:WebCGM ProfileEd:2.1 ColourClass:colour"),
        short(2, 2, &i16s(&[1])),
        short(5, 4, &[255, 0, 0]),
        short(4, 1, &i16s(&[1, 1, 10, 10])),
        webcgm_suffix(),
    ])
}

fn webcgm_missing_profile_id() -> Vec<u8> {
    cat(&[
        webcgm_prefix("ProfileEd:2.1 ColourClass:colour"),
        short(2, 2, &i16s(&[1])),
        short(5, 4, &[255, 0, 0]),
        short(4, 1, &i16s(&[1, 1, 10, 10])),
        webcgm_suffix(),
    ])
}

const CLEAR_TEXT_CGM: &str = r#"
% a hand-written clear-text metafile %
begmf 'sample';
mfversion 1;
mfdesc 'ProfileId:WebCGM ProfileEd:2.1 ColourClass:colour';
colourprecision 8;
vdctype INTEGER;
integerprecision 16;
indexprecision 16;
realprec FIXED 16 16;
begpic "P";
colrmode DIRECT;
vdcext (0,0) (200,100);
linewidthmode ABSOLUTE;
edgewidthmode ABSOLUTE;
begpicbody;
linecolour 255,0,0;
linewidth 3;
linetype 1;
line (10,10) (50,10) (50,40);
endpic;
endmf;
"#;

#[test]
fn conformant_webcgm_produces_a_valid_diagnostics_v1_report() {
    let report = validate(&valid_webcgm(), None).expect("lens runs");
    assert!(report.is_valid(), "{report:?}");
    assert!(report.diagnostics().is_empty(), "{report:?}");
    assert_eq!(report.producer.name, "eikogram-cgm-conform");
    assert_eq!(report.producer.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(report.profile.id, PROFILE_ID);
    assert_eq!(report.profile.id, "webcgm-2.1");
    assert_eq!(
        report.profile.citations[0].uri,
        "https://www.w3.org/TR/WebCGM21/"
    );
    assert_eq!(
        report.profile.citations[0].label.as_deref(),
        Some("WebCGM 2.1 (W3C Recommendation 17 December 2008)")
    );
    assert_eq!(report.summary.errors, 0);
    assert_eq!(report.summary.warnings, 0);
    assert_eq!(report.summary.infos, 0);
}

#[test]
fn missing_profile_id_is_reported_with_the_ruby_lens_diagnostic() {
    let report = validate(&webcgm_missing_profile_id(), None).expect("lens runs");
    assert!(!report.is_valid());
    assert_eq!(report.profile.id, "webcgm-2.1");
    let diagnostic = report
        .diagnostics()
        .iter()
        .find(|diagnostic| diagnostic.code == "missing_profile_id")
        .expect("missing_profile_id diagnostic");
    assert_eq!(diagnostic.severity, Severity::Error);
    assert_eq!(diagnostic.requirement_id, "webcgm.missing_profile_id");
    assert_eq!(
        diagnostic.message,
        "METAFILE DESCRIPTION lacks the ProfileId:WebCGM keyword"
    );
    assert_eq!(
        diagnostic.context.get("code"),
        Some(&serde_json::json!("missing_profile_id"))
    );
    let Some(Location::Binary(location)) = &diagnostic.location else {
        panic!("missing binary location: {diagnostic:?}");
    };
    let offset = location.byte_offset.expect("byte offset");
    assert!(offset > 0, "the METAFILE DESCRIPTION is not at byte 0");
    assert_eq!(
        diagnostic.context.get("offset"),
        Some(&serde_json::json!(offset))
    );
    assert_eq!(
        diagnostic.citations[0].uri,
        "https://www.w3.org/TR/WebCGM21/"
    );
    assert_eq!(report.summary.errors, report.diagnostics().len());
}

#[test]
fn report_json_has_the_diagnostics_v1_shape_and_round_trips() {
    let report = validate(&webcgm_missing_profile_id(), None).expect("lens runs");
    let json = report.to_json();
    assert!(json.ends_with("}\n"), "{json}");
    let value: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
    assert_eq!(value["schema_version"], 1);
    assert_eq!(value["producer"]["name"], "eikogram-cgm-conform");
    assert_eq!(value["profile"]["id"], "webcgm-2.1");
    assert_eq!(value["valid"], false);
    assert_eq!(value["summary"]["warnings"], 0);
    let first = &value["diagnostics"][0];
    assert_eq!(first["severity"], "error");
    assert!(first["kind"].is_string(), "{first}");
    assert!(first["requirement_id"]
        .as_str()
        .unwrap()
        .starts_with("webcgm."));
    assert_eq!(first["location"]["type"], "binary");
    assert!(first["location"]["byte_offset"].is_u64(), "{first}");
    assert_eq!(first["citations"].as_array().unwrap().len(), 1);

    let parsed = Report::from_json(&json).expect("report parses as diagnostics v1");
    assert_eq!(parsed, report);
}

#[test]
fn clear_text_metafiles_are_parsed_and_reported_as_non_binary_encoding() {
    let report = validate(CLEAR_TEXT_CGM.as_bytes(), None).expect("lens runs");
    assert!(!report.is_valid());
    assert!(
        report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "non_binary_encoding"
                && diagnostic.requirement_id == "webcgm.non_binary_encoding"),
        "{:?}",
        report.diagnostics()
    );
    assert!(report
        .diagnostics()
        .iter()
        .all(|diagnostic| matches!(diagnostic.location, Some(Location::Binary(_)))));
}

#[test]
fn profile_names_default_to_webcgm21() {
    let bytes = valid_webcgm();
    let default = validate(&bytes, None).expect("default runs");
    let by_name = validate(&bytes, Some("webcgm21")).expect("name runs");
    let by_id = validate(&bytes, Some("webcgm-2.1")).expect("id runs");
    assert_eq!(default, by_name);
    assert_eq!(default, by_id);
}

#[test]
fn an_unknown_profile_is_an_error_naming_the_known_profile() {
    let error = validate(&valid_webcgm(), Some("webcgm20")).expect_err("webcgm20 is not defined");
    assert_eq!(
        error,
        Error::UnknownProfile {
            name: "webcgm20".to_string()
        }
    );
    let message = error.to_string();
    assert!(
        message.contains("unknown profile `webcgm20` for cgm"),
        "{message}"
    );
    assert!(message.contains("webcgm21"), "{message}");
}

#[test]
fn malformed_cgm_bytes_are_a_decode_error() {
    let error = validate(b"BEGMF", None).expect_err("truncated metafile cannot be validated");
    assert!(matches!(error, Error::Decode(_)), "{error}");
}

#[test]
fn validate_document_agrees_with_validate() {
    let bytes = webcgm_missing_profile_id();
    let document = Document::parse(&bytes).expect("binary metafile parses");
    let from_bytes = validate(&bytes, None).expect("lens runs");
    let from_document = validate_document(&document);
    assert_eq!(from_bytes, from_document);
}
