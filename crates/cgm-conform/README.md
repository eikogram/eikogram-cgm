# eikogram-cgm-conform — the CGM conformance lens (Rust)

The standalone conformance lens for CGM (claricle/claricle#172): it runs the
WebCGM 2.1 profile over a CGM metafile and renders the findings as a
claricle/lens_core diagnostics-v1 `Report`, the same model the Ruby
`eikogram-cgm-conform` gem returns.

```rust
let report = eikogram_cgm_conform::validate(&cgm_bytes, None)?;
assert_eq!(report.profile.id, "webcgm-2.1");
for diagnostic in report.diagnostics() {
    println!("{} {}: {}", diagnostic.severity, diagnostic.requirement_id, diagnostic.message);
}
```

## Profile

The lens defines one profile, `webcgm-2.1` (argument name `webcgm21`, the
only profile and the default; `None`, `webcgm21` and `webcgm-2.1` are all
accepted). Each diagnostic carries:

- `kind`: the snake-case WebCGM diagnostic code (`missing_profile_id`), as
  in the Ruby lens;
- `requirement_id`: `webcgm.<code>` (`webcgm.missing_profile_id`);
- `context`: `code` and `offset`;
- `location`: a binary location at the offending element's byte offset;
- `citations`: the W3C WebCGM 2.1 Recommendation
  (`https://www.w3.org/TR/WebCGM21/`).

The lens is a read-only view over the document: `validate` accepts the
metafile octets in the binary (ISO/IEC 8632-3) or clear-text (ISO/IEC
8632-4) encoding, `validate_document` a parsed `eikogram_cgm::Document`;
neither modifies the document. `eikogram-cgm`'s `webcgm` module and its API
remain unchanged.

The crate builds against the published `eikogram-cgm` 0.1.1 release (the
`webcgm` module is identical): the unreleased main of this workspace enables
the eikogram `gradients` feature, which the published eikogram-svg /
eikogram-emf / eikogram-cgm / eikogram-postscript crates consumed by the
`claricle` hub cannot compile with yet.

## Development

```sh
cargo test -p eikogram-cgm-conform
cargo clippy -p eikogram-cgm-conform --all-targets -- -D warnings
```
