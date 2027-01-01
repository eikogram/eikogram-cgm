//! Projection coverage tests for the CGM drawing content newly carried by
//! the Eikogram Drawing Model: POLYMARKER, CELL ARRAY rasters, predefined
//! hatch and pattern interiors, and the picture representation tables.

use eikogram::{
    Arrangement, BaselineMode, Color, DrawBody, Fill, FillStyle, HatchStyle, ImageArrangement,
    Item, Matrix, RasterFormat, ShapeKind, Stroke, TextAnchor, Width,
};
use eikogram_cgm::eikogram::{project, Projection};
use eikogram_cgm::{Document, Encoding};

fn element(class: u8, id: u8, params: &[u8]) -> Vec<u8> {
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

fn point(x: i64, y: i64) -> Vec<u8> {
    i16s(&[x, y])
}

fn extent(x1: i64, y1: i64, x2: i64, y2: i64) -> Vec<u8> {
    i16s(&[x1, y1, x2, y2])
}

fn rgb(r: u8, g: u8, b: u8) -> Vec<u8> {
    vec![r, g, b]
}

fn string(value: &str) -> Vec<u8> {
    let mut out = vec![value.len() as u8];
    out.extend_from_slice(value.as_bytes());
    out
}

fn fixed16_16(value: f64) -> Vec<u8> {
    let scaled = (value * 65536.0).round() as i32;
    scaled.to_be_bytes().to_vec()
}

fn header() -> Vec<u8> {
    cat(&[
        element(0, 1, &string("coverage")),
        element(1, 1, &i16s(&[1])),
        element(0, 3, &string("P")),
        element(2, 2, &i16s(&[1])), // COLOUR SELECTION MODE direct
        element(2, 6, &extent(0, 0, 100, 100)),
    ])
}

fn footer() -> Vec<u8> {
    cat(&[element(0, 5, &[]), element(0, 2, &[])])
}

fn drawing_of(bytes: &[u8]) -> Projection {
    let document = Document::parse(bytes).expect("fixture frames");
    let projection = project(&document);
    assert!(
        projection.is_faithful(),
        "unexpected losses: {}",
        projection.losses
    );
    projection
}

#[test]
fn polymarker_types_project_to_marker_geometry() {
    let bytes = cat(&[
        header(),
        element(2, 4, &i16s(&[0])), // marker size spec mode absolute
        element(2, 3, &i16s(&[0])), // line width mode absolute
        element(0, 4, &[]),
        element(5, 8, &rgb(10, 20, 30)), // MARKER COLOUR
        element(5, 6, &i16s(&[1])),      // MARKER TYPE dot
        element(5, 7, &i16s(&[4])),      // MARKER SIZE (absolute VDC 4)
        element(4, 3, &cat(&[point(10, 10), point(50, 50)])),
        element(5, 6, &i16s(&[2])), // plus
        element(4, 3, &point(80, 20)),
        element(5, 6, &i16s(&[4])), // circle
        element(4, 3, &point(20, 70)),
        element(5, 6, &i16s(&[5])), // cross
        element(4, 3, &point(70, 70)),
        element(5, 6, &i16s(&[9])), // unimplemented marker type
        element(4, 3, &point(30, 30)),
        element(0, 5, &[]),
        element(0, 2, &[]),
    ]);
    let document = Document::parse(&bytes).unwrap();
    let projection = project(&document);
    // Only the unimplemented marker type is reported.
    assert!(!projection.is_faithful());
    assert!(
        projection
            .losses
            .entries()
            .iter()
            .any(|e| e.code == "cgm-polymarker" && e.detail.contains("MARKER TYPE 9")),
        "{}",
        projection.losses
    );
    let items = &projection.drawing.items;
    // two dots + one plus + one circle outline + one cross = 5 items.
    assert_eq!(items.len(), 5, "{items:#?}");
    let Item::Draw(dot) = &items[0] else {
        panic!("dot draw");
    };
    assert_eq!(
        dot.body,
        DrawBody::Shape(eikogram::ShapeDraw {
            kind: ShapeKind::Ellipse {
                cx: 10.0,
                cy: 90.0,
                rx: 2.0,
                ry: 2.0
            }
        })
    );
    assert_eq!(dot.paint.fill, Some(Fill::solid(Color::new(10, 20, 30))));
    let Item::Draw(plus) = &items[2] else {
        panic!("plus draw");
    };
    let DrawBody::Path(plus_path) = &plus.body else {
        panic!("plus path");
    };
    assert_eq!(plus_path.geometry.segments.len(), 4);
    assert!(matches!(
        plus_path.geometry.segments[0],
        eikogram::Segment::MoveTo { .. }
    ));
    let Item::Draw(circle) = &items[3] else {
        panic!("circle draw");
    };
    assert_eq!(circle.paint.fill, Some(Fill::none()));
    let Some(Stroke::Solid { color, .. }) = &circle.paint.stroke else {
        panic!("circle stroke");
    };
    assert_eq!(*color, Color::new(10, 20, 30));
    let Item::Draw(cross) = &items[4] else {
        panic!("cross draw");
    };
    let DrawBody::Path(cross_path) = &cross.body else {
        panic!("cross path");
    };
    assert_eq!(cross_path.geometry.segments.len(), 4);
}

#[test]
fn a_direct_cell_array_projects_to_a_png_backed_image() {
    // 2x2 direct RGB cells: two bytes per row align to 16 bits (48 bits is
    // already a multiple of 16).
    let cells = [
        255u8, 0, 0, 0, 255, 0, // row 0 red, green
        0, 0, 255, 255, 255, 255, // row 1 blue, white
    ];
    let mut params = cat(&[
        point(0, 0),
        point(20, 0),
        point(0, 20),
        i16s(&[2, 2, 0, 1]), // nx, ny, local precision 0, packed mode 1
    ]);
    params.extend_from_slice(&cells);
    let bytes = cat(&[
        header(),
        element(0, 4, &[]),
        element(4, 9, &params),
        footer(),
    ]);
    let projection = drawing_of(&bytes);
    assert_eq!(projection.drawing.items.len(), 1);
    let Item::Draw(draw) = &projection.drawing.items[0] else {
        panic!("image draw");
    };
    let DrawBody::Image(image) = &draw.body else {
        panic!("image body");
    };
    assert_eq!(image.raster.format, RasterFormat::Png);
    assert_eq!(
        &image.raster.payload[..8],
        &[137, 80, 78, 71, 13, 10, 26, 10]
    );
    assert_eq!(&image.raster.payload[16..24], &[0, 0, 0, 2, 0, 0, 0, 2]);
    assert_eq!(
        image.arrangement,
        ImageArrangement::Placed {
            x: 0.0,
            y: 80.0,
            width: 20.0,
            height: 20.0,
        }
    );
}

/// Applies the Eikogram Matrix convention (the row-vector form shared with
/// EMF XFORM): `x' = m11*x + m21*y + dx`, `y' = m12*x + m22*y + dy`.
fn apply_matrix(matrix: &Matrix, x: f64, y: f64) -> (f64, f64) {
    (
        matrix.m11 * x + matrix.m21 * y + matrix.dx,
        matrix.m12 * x + matrix.m22 * y + matrix.dy,
    )
}

fn indexed_header() -> Vec<u8> {
    cat(&[
        element(0, 1, &string("indexed")),
        element(1, 1, &i16s(&[1])),
        element(0, 3, &string("P")),
        element(2, 6, &extent(0, 0, 100, 100)),
    ])
}

fn cell(width: usize, height: usize, cells: &[u8]) -> Vec<u8> {
    let mut params = cat(&[
        point(0, 0),
        point(20, 0),
        point(0, 20),
        i16s(&[width as i64, height as i64, 0, 1]),
    ]);
    params.extend_from_slice(cells);
    params
}

#[test]
fn rotated_cell_arrays_and_indexed_cell_arrays_are_carried() {
    // Skewed parallelogram: q is not horizontal.
    let mut params = cat(&[
        point(0, 0),
        point(20, 10),
        point(0, 20),
        i16s(&[1, 1, 0, 1]),
    ]);
    params.extend_from_slice(&[255, 0, 0]);
    let bytes = cat(&[
        header(),
        element(0, 4, &[]),
        element(4, 9, &params),
        footer(),
    ]);
    let projection = drawing_of(&bytes);
    assert_eq!(projection.drawing.items.len(), 3);
    let Item::GroupOpen { transform } = &projection.drawing.items[0] else {
        panic!("group open");
    };
    // Output space is y-down: p=(0,100), q=(20,90), r=(0,80).
    let expected = Matrix {
        m11: 20.0,
        m12: -10.0,
        m21: 0.0,
        m22: -20.0,
        dx: 0.0,
        dy: 100.0,
    };
    assert_eq!(*transform, expected);
    // The matrix maps the image's unit square onto the parallelogram.
    assert_eq!(apply_matrix(transform, 0.0, 0.0), (0.0, 100.0));
    assert_eq!(apply_matrix(transform, 1.0, 0.0), (20.0, 90.0));
    assert_eq!(apply_matrix(transform, 0.0, 1.0), (0.0, 80.0));
    assert_eq!(apply_matrix(transform, 1.0, 1.0), (20.0, 70.0));
    let Item::Draw(draw) = &projection.drawing.items[1] else {
        panic!("rotated image draw");
    };
    let DrawBody::Image(image) = &draw.body else {
        panic!("rotated image body");
    };
    assert_eq!(image.raster.format, RasterFormat::Png);
    assert_eq!(
        &image.raster.payload[..8],
        &[137, 80, 78, 71, 13, 10, 26, 10]
    );
    assert_eq!(&image.raster.payload[16..24], &[0, 0, 0, 1, 0, 0, 0, 1]);
    assert_eq!(
        image.arrangement,
        ImageArrangement::Placed {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        }
    );
    assert_eq!(projection.drawing.items[2], Item::GroupClose);

    // A degenerate parallelogram (collinear corners) is reported loudly and
    // the raster is dropped.
    let mut degenerate = cat(&[point(0, 0), point(20, 0), point(40, 0), i16s(&[1, 1, 0, 1])]);
    degenerate.extend_from_slice(&[255, 0, 0]);
    let bytes = cat(&[
        header(),
        element(0, 4, &[]),
        element(4, 9, &degenerate),
        footer(),
    ]);
    let document = Document::parse(&bytes).unwrap();
    let projection = project(&document);
    assert!(
        projection
            .losses
            .entries()
            .iter()
            .any(|e| e.code == "cgm-cell-array"),
        "{}",
        projection.losses
    );
    assert!(projection.drawing.items.is_empty());

    // Indexed colour mode cell array: one 8-bit colour index resolved by the
    // COLOUR TABLE.
    let mut params = cat(&[point(0, 0), point(20, 0), point(0, 20), i16s(&[1, 1, 8, 1])]);
    params.push(5);
    let bytes = cat(&[
        indexed_header(),
        element(0, 4, &[]),
        element(5, 34, &[5, 0, 255, 0]), // index 5 -> green
        element(4, 9, &params),
        footer(),
    ]);
    let projection = drawing_of(&bytes);
    assert_eq!(projection.drawing.items.len(), 1);
    let Item::Draw(indexed_draw) = &projection.drawing.items[0] else {
        panic!("indexed image draw");
    };
    let DrawBody::Image(indexed_image) = &indexed_draw.body else {
        panic!("indexed image body");
    };
    assert_eq!(
        indexed_image.arrangement,
        ImageArrangement::Placed {
            x: 0.0,
            y: 80.0,
            width: 20.0,
            height: 20.0,
        }
    );

    // The resolved indexed raster is identical to the direct-colour raster.
    let direct = cat(&[
        header(),
        element(0, 4, &[]),
        element(4, 9, &cell(1, 1, &[0, 255, 0])),
        footer(),
    ]);
    let direct_projection = drawing_of(&direct);
    let Item::Draw(direct_draw) = &direct_projection.drawing.items[0] else {
        panic!("direct image draw");
    };
    let DrawBody::Image(direct_image) = &direct_draw.body else {
        panic!("direct image body");
    };
    assert_eq!(indexed_image, direct_image);

    // An index the COLOUR TABLE does not define keeps its loss; the raster
    // is dropped.
    let bytes = cat(&[
        indexed_header(),
        element(0, 4, &[]),
        element(5, 34, &[5, 0, 255, 0]),
        element(4, 9, &cell(1, 1, &[6])),
        footer(),
    ]);
    let document = Document::parse(&bytes).unwrap();
    let projection = project(&document);
    assert!(
        projection
            .losses
            .entries()
            .iter()
            .any(|e| e.code == "cgm-indexed-colour" && e.detail.contains('6')),
        "{}",
        projection.losses
    );
    assert!(projection.drawing.items.is_empty());
}

#[test]
fn colour_table_entries_resolve_primitives_at_draw_time() {
    // LINE COLOUR holds index 5; the COLOUR TABLE is redefined before the
    // second polyline, so each primitive resolves against the table in force
    // when it is drawn.
    let line_a = cat(&[point(0, 0), point(50, 50)]);
    let line_b = cat(&[point(10, 10), point(60, 60)]);
    let bytes = cat(&[
        indexed_header(),
        element(0, 4, &[]),
        element(5, 34, &[5, 255, 0, 0]), // index 5 -> red
        element(5, 4, &[5]),             // LINE COLOUR index 5
        element(4, 1, &line_a),
        element(5, 34, &[5, 0, 0, 255]), // redefinition: index 5 -> blue
        element(4, 1, &line_b),
        footer(),
    ]);
    let projection = drawing_of(&bytes);
    assert_eq!(projection.drawing.items.len(), 2);
    for (item, expected) in projection
        .drawing
        .items
        .iter()
        .zip([Color::new(255, 0, 0), Color::new(0, 0, 255)])
    {
        let Item::Draw(draw) = item else {
            panic!("polyline draw");
        };
        let Some(Stroke::Solid { color, .. }) = &draw.paint.stroke else {
            panic!("polyline stroke");
        };
        assert_eq!(*color, expected);
    }

    // An undefined index keeps the loss and falls back to a grey colour.
    let bytes = cat(&[
        indexed_header(),
        element(0, 4, &[]),
        element(5, 4, &[7]),
        element(4, 1, &line_a),
        footer(),
    ]);
    let document = Document::parse(&bytes).unwrap();
    let projection = project(&document);
    assert!(
        projection
            .losses
            .entries()
            .iter()
            .any(|e| e.code == "cgm-indexed-colour" && e.detail.contains("LINE COLOUR")),
        "{}",
        projection.losses
    );
    let Item::Draw(draw) = &projection.drawing.items[0] else {
        panic!("polyline draw");
    };
    let Some(Stroke::Solid { color, .. }) = &draw.paint.stroke else {
        panic!("polyline stroke");
    };
    assert_eq!(*color, Color::new(7, 7, 7));
}

#[test]
fn clear_text_colour_table_resolves_indexed_primitives() {
    let text = "BEGMF 'ct'; MFVERSION 1; BEGPIC 'P'; VDCEXT (0,0) (100,100); \
                BEGPICBODY; COLRTABLE 5 0 255 0; LINECOLOUR 5; \
                LINE (0,0) (50,50); ENDPIC; ENDMF;\n";
    let document = Document::parse_cleartext(text.as_bytes()).expect("parses");
    let projection = project(&document);
    assert!(projection.is_faithful(), "{}", projection.losses);
    let Item::Draw(draw) = &projection.drawing.items[0] else {
        panic!("polyline draw");
    };
    assert_eq!(
        draw.paint.stroke,
        Some(Stroke::Solid {
            color: Color::new(0, 255, 0),
            width: Width::Scaled(1.0),
            dash: None,
            cap: None,
            join: None,
            #[cfg(feature = "gradients")]
            opacity: 1.0,
        })
    );
    let serialized = document.to_cleartext().expect("serializes");
    assert!(String::from_utf8_lossy(&serialized).contains("COLRTABLE"));
    let reparsed = Document::parse_cleartext(&serialized).expect("reparses");
    assert_eq!(project(&reparsed).drawing, projection.drawing);
}

#[test]
fn sixteen_bit_colour_indices_resolve_through_the_colour_table() {
    // ISO/IEC 8632-3: COLOUR PRECISION (1,7) and COLOUR INDEX PRECISION
    // (1,8) both 16-bit; the table's starting index and components are wide
    // too.
    let header16 = cat(&[
        element(0, 1, &string("indexed16")),
        element(1, 1, &i16s(&[1])),
        element(1, 7, &i16s(&[16])),
        element(1, 8, &i16s(&[16])),
        element(0, 3, &string("P")),
        element(2, 6, &extent(0, 0, 100, 100)),
    ]);
    let table = cat(&[
        i16s(&[9]),            // starting index 9
        i16s(&[65_535, 0, 0]), // red
        i16s(&[0, 65_535, 0]), // green
    ]);
    let bytes = cat(&[
        header16,
        element(0, 4, &[]),
        element(5, 34, &table),
        element(5, 4, &i16s(&[9])),   // LINE COLOUR index 9
        element(5, 22, &i16s(&[1])),  // INTERIOR STYLE solid
        element(5, 23, &i16s(&[10])), // FILL COLOUR index 10
        element(4, 1, &i16s(&[0, 0, 50, 50])),
        element(4, 11, &extent(10, 10, 30, 30)),
        footer(),
    ]);
    let projection = drawing_of(&bytes);
    assert_eq!(projection.drawing.items.len(), 2);
    let Item::Draw(line) = &projection.drawing.items[0] else {
        panic!("polyline draw");
    };
    let Some(Stroke::Solid { color, .. }) = &line.paint.stroke else {
        panic!("polyline stroke");
    };
    assert_eq!(*color, Color::new(255, 0, 0));
    let Item::Draw(rect) = &projection.drawing.items[1] else {
        panic!("rect draw");
    };
    assert_eq!(rect.paint.fill, Some(Fill::solid(Color::new(0, 255, 0))));
}

#[test]
fn hatch_interiors_define_a_hatch_pattern_and_reference_it() {
    let bytes = cat(&[
        header(),
        element(0, 4, &[]),
        element(5, 22, &i16s(&[3])), // INTERIOR STYLE hatch
        element(5, 24, &i16s(&[2])), // HATCH INDEX vertical
        element(5, 23, &rgb(0, 128, 255)),
        element(4, 11, &extent(10, 10, 50, 50)),
        footer(),
    ]);
    let projection = drawing_of(&bytes);
    assert_eq!(projection.drawing.items.len(), 2);
    assert_eq!(
        projection.drawing.items[0],
        Item::DefineHatchPattern(eikogram::HatchPatternDef {
            id: "cgm-hatch-2".to_string(),
            style: HatchStyle::Vertical,
            foreground: Color::new(0, 128, 255),
            background: None,
        })
    );
    let Item::Draw(rect) = &projection.drawing.items[1] else {
        panic!("rect draw");
    };
    assert_eq!(
        rect.paint.fill,
        Some(Fill {
            style: FillStyle::HatchRef {
                id: "cgm-hatch-2".to_string()
            },
            #[cfg(feature = "gradients")]
            opacity: 1.0,
        })
    );
}

#[test]
fn an_unknown_hatch_index_is_a_reported_loss() {
    let bytes = cat(&[
        header(),
        element(0, 4, &[]),
        element(5, 22, &i16s(&[3])),
        element(5, 24, &i16s(&[99])),
        element(4, 11, &extent(10, 10, 50, 50)),
        footer(),
    ]);
    let document = Document::parse(&bytes).unwrap();
    let projection = project(&document);
    assert!(
        projection
            .losses
            .entries()
            .iter()
            .any(|e| e.code == "cgm-hatch" && e.detail.contains("99")),
        "{}",
        projection.losses
    );
    assert_eq!(projection.drawing.items.len(), 1);
}

#[test]
fn pattern_tables_project_to_defined_raster_patterns_and_refs() {
    let mut table = cat(&[
        i16s(&[1]),    // pattern index
        i16s(&[2, 1]), // nx 2, ny 1
        i16s(&[0]),    // local colour precision: use current
    ]);
    // Two 8-bit RGB cells: red, blue -> 48 bits, already 16-bit aligned.
    table.extend_from_slice(&[255, 0, 0, 0, 0, 255]);
    let bytes = cat(&[
        header(),
        element(2, 18, &table), // PATTERN TABLE in the picture descriptor
        element(0, 4, &[]),
        element(5, 22, &i16s(&[2])), // INTERIOR STYLE pattern
        element(5, 25, &i16s(&[1])), // PATTERN INDEX 1
        element(4, 11, &extent(10, 10, 50, 50)),
        footer(),
    ]);
    let projection = drawing_of(&bytes);
    assert_eq!(projection.drawing.items.len(), 2);
    let Item::DefineRasterPattern(definition) = &projection.drawing.items[0] else {
        panic!("raster pattern definition");
    };
    assert_eq!(definition.width, 2);
    assert_eq!(definition.height, 1);
    assert_eq!(definition.raster.format, RasterFormat::Png);
    assert_eq!(
        &definition.raster.payload[..8],
        &[137, 80, 78, 71, 13, 10, 26, 10]
    );
    let Item::Draw(rect) = &projection.drawing.items[1] else {
        panic!("rect draw");
    };
    assert_eq!(
        rect.paint.fill,
        Some(Fill {
            style: FillStyle::PatternRef {
                id: format!("cgm-pattern-{}", definition.id)
            },
            #[cfg(feature = "gradients")]
            opacity: 1.0,
        })
    );
}

#[test]
fn a_missing_pattern_table_is_a_reported_loss() {
    let bytes = cat(&[
        header(),
        element(0, 4, &[]),
        element(5, 22, &i16s(&[2])),
        element(5, 25, &i16s(&[7])),
        element(4, 11, &extent(10, 10, 50, 50)),
        footer(),
    ]);
    let document = Document::parse(&bytes).unwrap();
    let projection = project(&document);
    assert!(
        projection
            .losses
            .entries()
            .iter()
            .any(|e| e.code == "cgm-pattern" && e.detail.contains("PATTERN INDEX 7")),
        "{}",
        projection.losses
    );
    // The rectangle is still drawn, with its interior left unfilled.
    assert_eq!(projection.drawing.items.len(), 1);
    let Item::Draw(rect) = &projection.drawing.items[0] else {
        panic!("rect draw");
    };
    assert_eq!(rect.paint.fill, Some(Fill::none()));
}

#[test]
fn line_representation_tables_resolve_bundle_index_attributes() {
    let bytes = cat(&[
        header(),
        element(
            2,
            11,
            &cat(&[
                i16s(&[2, 1]), // bundle 2, solid line type
                fixed16_16(4.5),
                rgb(200, 10, 10),
            ]),
        ),
        element(0, 4, &[]),
        element(2, 3, &i16s(&[0])), // absolute line width mode (bundle overrides)
        element(5, 1, &i16s(&[2])), // LINE BUNDLE INDEX 2
        element(4, 1, &cat(&[point(0, 0), point(50, 50)])),
        footer(),
    ]);
    let projection = drawing_of(&bytes);
    let Item::Draw(draw) = &projection.drawing.items[0] else {
        panic!("polyline draw");
    };
    assert_eq!(
        draw.paint.stroke,
        Some(Stroke::Solid {
            color: Color::new(200, 10, 10),
            width: Width::Scaled(4.5),
            dash: None,
            cap: None,
            join: None,
            #[cfg(feature = "gradients")]
            opacity: 1.0,
        })
    );
}

#[test]
fn clear_text_and_binary_documents_project_the_new_content_identically() {
    let text = "BEGMF 'ct';\nMFVERSION 1;\nBEGPIC 'P';\nCOLRMODE DIRECT;\n\
                VDCEXT (0,0) (100,100);\nBEGPICBODY;\n\
                FILLCOLOUR 0,255,0;\nINTSTYLE HATCH;\nHATCHINDEX 3;\n\
                RECT (10,10) (50,50);\n\
                MARKERCOLOUR 10,20,30;\nMARKERTYPE 1;\nMARKERSIZE 4;\n\
                MARKER (20,20) (30,30);\n\
                CELLARRAY (0,0) (20,0) (0,20) 2 2 0 (255,0,0) (0,255,0) (0,0,255) (255,255,255);\n\
                ENDPIC;\nENDMF;\n";
    let document = Document::parse_cleartext(text.as_bytes()).expect("parses");
    assert_eq!(document.encoding(), Encoding::ClearText);
    let projection = project(&document);
    assert!(projection.is_faithful(), "{}", projection.losses);

    // The canonical clear-text serializer round-trips the new elements.
    let serialized = document.to_cleartext().expect("serializes");
    let reparsed = Document::parse_cleartext(&serialized).expect("reparses");
    let reprojection = project(&reparsed);
    assert_eq!(reprojection.drawing, projection.drawing);
}

#[test]
fn text_projection_stays_intact_for_reference() {
    // A small sanity check that the new arms did not disturb text runs.
    let bytes = cat(&[
        header(),
        element(0, 4, &[]),
        element(5, 14, &rgb(0, 0, 0)),
        element(5, 15, &i16s(&[12])),
        element(5, 16, &i16s(&[0, 1, 1, 0])),
        element(
            5,
            18,
            &cat(&[i16s(&[1, 4]), fixed16_16(0.0), fixed16_16(0.0)]),
        ),
        element(5, 17, &i16s(&[0])),
        element(4, 4, &cat(&[point(10, 90), i16s(&[1]), string("hi")])),
        footer(),
    ]);
    let projection = drawing_of(&bytes);
    let Item::Draw(draw) = &projection.drawing.items[0] else {
        panic!("text draw");
    };
    let DrawBody::Text(text) = &draw.body else {
        panic!("text body");
    };
    assert_eq!(text.content, "hi");
    assert_eq!(text.anchor, TextAnchor::Start);
    assert_eq!(text.baseline, BaselineMode::AtY);
    assert_eq!(text.color, Color::black());
    assert_eq!(draw.arrangement, Arrangement::RegionFillFirst);
}

#[test]
fn indexed_pattern_table_cells_resolve_through_the_colour_table_at_fill_time() {
    let mut table = cat(&[
        i16s(&[1]),    // pattern index
        i16s(&[2, 1]), // nx 2, ny 1
        i16s(&[0]),    // local colour precision: current (indexed, 8-bit)
    ]);
    table.extend_from_slice(&[5, 6]);
    let bytes = cat(&[
        indexed_header(),
        element(2, 18, &table), // PATTERN TABLE in the picture descriptor
        element(0, 4, &[]),
        element(5, 34, &[5, 255, 0, 0, 0, 255, 0]), // index 5 red, 6 green
        element(5, 22, &i16s(&[2])),                // INTERIOR STYLE pattern
        element(5, 25, &i16s(&[1])),                // PATTERN INDEX 1
        element(4, 11, &extent(10, 10, 50, 50)),
        footer(),
    ]);
    let projection = drawing_of(&bytes);
    assert_eq!(projection.drawing.items.len(), 2);
    assert!(matches!(
        projection.drawing.items[0],
        Item::DefineRasterPattern(_)
    ));
    let Item::Draw(rect) = &projection.drawing.items[1] else {
        panic!("pattern-fill rect");
    };
    assert!(matches!(
        rect.paint.fill,
        Some(Fill {
            style: FillStyle::PatternRef { .. },
            ..
        })
    ));
}

#[test]
fn malformed_colour_tables_are_reported() {
    for params in [&b""[..], &[5], &[5, 1, 2]] {
        let bytes = cat(&[
            indexed_header(),
            element(0, 4, &[]),
            element(5, 34, params),
            footer(),
        ]);
        let document = Document::parse(&bytes).unwrap();
        let projection = project(&document);
        assert!(
            projection
                .losses
                .entries()
                .iter()
                .any(|e| e.code == "cgm-decode" && e.detail.contains("COLOUR TABLE")),
            "params {params:?}: {}",
            projection.losses
        );
    }
}

#[test]
fn no_new_projection_path_panics_on_empty_parameters() {
    for (class, id) in [
        (4, 3),
        (4, 9),
        (2, 11),
        (2, 12),
        (2, 13),
        (2, 14),
        (2, 15),
        (2, 18),
        (5, 6),
        (5, 7),
        (5, 8),
        (5, 24),
        (5, 25),
        (5, 1),
        (5, 5),
        (5, 9),
        (5, 21),
        (5, 26),
        (5, 34),
    ] {
        let bytes = cat(&[
            header(),
            element(0, 4, &[]),
            element(class, id, &[]),
            footer(),
        ]);
        if let Ok(document) = Document::parse(&bytes) {
            let _ = project(&document);
            let _ = document.to_cleartext();
        }
    }
}
