# Changelog

All notable changes to this project are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- The eikogram projection carries rotated and skewed `CELL ARRAY` rasters as
  PNG-backed images on the unit square wrapped in an `Item::GroupOpen`
  transform (the parallelogram's origin, column and row vectors, in the
  Eikogram row-vector matrix convention); degenerate parallelograms are
  reported as `cgm-cell-array` losses.
- `COLOUR TABLE` decoding resolves indexed colours to RGB through the table in
  force when each primitive, `CELL ARRAY` or `PATTERN TABLE` fill is drawn,
  including clear-text `COLRTABLE`. Undefined indices still report
  `cgm-indexed-colour`; `GENERALIZED DRAWING PRIMITIVE` remains a reported
  loss.

## [0.1.2]

### Added

- **`conform` module**: the WebCGM 2.1 conformance lens (formerly the
  standalone `eikogram-cgm-conform` crate) is folded into `eikogram-cgm`.
  `conform::validate` and `conform::validate_document` render the findings
  as a diagnostics-v1 report from `eikogram::diagnostics`
  (`eikogram` 0.1.3), with producer name `eikogram-cgm` and the crate's own
  version. The standalone `eikogram-cgm-conform` crate is retired.

### Changed

- The gradient/alpha paint vocabulary (`eikogram/gradients`) is now opt-in
  behind the crate's `gradients` feature (off by default), as in
  `eikogram-svg` 0.2.2, so consumers that also pin the published
  `eikogram-svg` / `eikogram-emf` crates keep compiling.
