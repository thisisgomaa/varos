use super::*;
use vectorcraft_geom::{Affine, Point};

fn board() -> Session {
    let mut s = Session::new();
    s.execute("file.newBoard", &json!({})).unwrap();
    s
}
fn art(s: &mut Session) {
    s.execute("shape.rectangle", &json!({"x":-240,"y":-130,"width":80,"height":50})).unwrap();
}
fn bytes(value: &Value) -> Vec<u8> {
    vectorcraft_format::base64_decode(value["dataBase64"].as_str().unwrap()).unwrap()
}

#[test]
fn boardless_renders_hit_tests_and_roundtrips_without_a_page() {
    let mut s = board();
    assert!(s.active().unwrap().doc.artboards.is_empty());
    art(&mut s);
    let doc = &s.active().unwrap().doc;
    let hit = vectorcraft_doc::hit::hit_test(doc, Point::new(-200.0, -100.0), Default::default());
    assert!(hit.is_some());
    let opts = vectorcraft_render::RenderOptions { artboards: false, trim: true, ..Default::default() };
    let image = vectorcraft_render::Renderer::new().render(doc, 160, 100, Affine::translate((260.0, 150.0)), &opts);
    assert!(image.pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 0));
    let data = vectorcraft_format::save(doc, false);
    let restored = vectorcraft_format::load(&data).unwrap();
    assert_eq!(restored.artboards.len(), 0);
    assert_eq!(restored.art_bounds(), doc.art_bounds());
    assert!(vectorcraft_doc::hit::hit_test(&restored, Point::new(-200.0, -100.0), Default::default()).is_some());
    // Existing Artboard tool commits this same engine command.
    s.execute("artboard.new", &json!({"x":-250,"y":-150,"width":200,"height":150})).unwrap();
    assert_eq!(s.active().unwrap().doc.artboards.len(), 1);
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(s.active().unwrap().doc.artboards.is_empty());
}

#[test]
fn boardless_default_png_pdf_and_print_use_art_bounds() {
    let mut s = board();
    art(&mut s);
    let bounds = vectorcraft_render::encode::art_bounds(&s.active().unwrap().doc).unwrap();
    let png = s.execute("document.export", &json!({"format":"png"})).unwrap();
    let image = image::load_from_memory(&bytes(&png)).unwrap();
    assert_eq!(image.width(), bounds.width().ceil() as u32);
    assert_eq!(image.height(), bounds.height().ceil() as u32);
    for (command, params) in [
        ("document.exportPdf", json!({})),
        ("document.export", json!({"format":"pdf"})),
        ("document.export", json!({"format":"pdf","useArtboards":false})),
        ("document.exportPdf", json!({"thumbnails":true,"compatibility":"1.3"})),
    ] {
        let value = s.execute(command, &params).unwrap();
        let pdf = bytes(&value);
        let native = vectorcraft_pdf::editing(&pdf).unwrap();
        assert!(vectorcraft_format::load(&native.data).unwrap().artboards.is_empty(), "{command} {params}");
        let pages = vectorcraft_pdf::info(&pdf, None).unwrap();
        assert_eq!(pages.pages.len(), 1);
        assert!((pages.pages[0].width - bounds.width()).abs() < 0.02);
        assert!((pages.pages[0].height - bounds.height()).abs() < 0.02);
    }
    let pdf = bytes(&s.execute("document.exportPdf", &json!({})).unwrap());
    let native = vectorcraft_pdf::editing(&pdf).unwrap();
    assert!(vectorcraft_format::load(&native.data).unwrap().artboards.is_empty());
    let printed = s.execute("file.print", &json!({})).unwrap();
    assert!(bytes(&printed).starts_with(b"%PDF-"));
    let preview = s.execute("print.preview", &json!({})).unwrap();
    assert!(!preview["sheets"].as_array().unwrap().is_empty(), "{preview}");
    assert!(s.active().unwrap().doc.artboards.is_empty(), "outputs never manufacture a saved board");
    assert!(s.execute("document.export", &json!({"format":"png","artboard":0})).is_err());
    assert!(s.execute("document.exportPdf", &json!({"artboard":0})).is_err());
}

#[test]
fn empty_board_export_reports_an_error_and_old_documents_keep_their_pages() {
    let mut s = board();
    for (command, p) in [("document.export", json!({"format":"png"})), ("document.exportPdf", json!({})), ("print.preview", json!({}))] {
        assert!(s.execute(command, &p).is_err());
    }
    assert!(s.execute("file.newBoard", &json!({"artboards":1})).is_err());
    s.execute("file.new", &json!({"width":123,"height":456,"artboards":2})).unwrap();
    let old = &s.active().unwrap().doc;
    let restored = vectorcraft_format::load(&vectorcraft_format::save(old, false)).unwrap();
    assert_eq!(restored.artboards.iter().map(|a| a.rect).collect::<Vec<_>>(), old.artboards.iter().map(|a| a.rect).collect::<Vec<_>>());
    assert_eq!(restored.artboards.len(), 2);
}

#[test]
fn boardless_pdf_bounds_skip_hidden_art_and_keep_shadow_reach() {
    let mut s = board();
    let visible = s.execute("shape.rectangle", &json!({"x":-200,"y":-100,"width":80,"height":50})).unwrap()["id"].as_u64().unwrap();
    let hidden = s.execute("shape.rectangle", &json!({"x":10000,"y":10000,"width":500,"height":500})).unwrap()["id"].as_u64().unwrap();
    let doc = std::sync::Arc::make_mut(&mut s.active_mut().unwrap().doc);
    doc.node_mut(vectorcraft_doc::NodeId(hidden)).unwrap().visible = false;
    doc.node_mut(vectorcraft_doc::NodeId(visible)).unwrap().appearance.effects.push(vectorcraft_doc::Effect {
        id: "stylize.dropShadow".into(),
        params: json!({"x":20,"y":15,"blur":2,"opacity":100}),
        visible: true,
    });
    let bounds = vectorcraft_render::encode::art_bounds(doc).unwrap();
    assert!(bounds.width() > 80.0 && bounds.width() < 200.0);
    let value = s.execute("document.exportPdf", &json!({})).unwrap();
    let pages = vectorcraft_pdf::info(&bytes(&value), None).unwrap();
    assert!((pages.pages[0].width - bounds.width()).abs() < 0.02);
    assert!((pages.pages[0].height - bounds.height()).abs() < 0.02);
}

#[test]
fn boardless_ai_save_and_pdf_compatible_native_keep_original_editing_data() {
    let mut s = board();
    art(&mut s);
    let original = s.active().unwrap().doc.clone();
    let bounds = vectorcraft_render::encode::art_bounds(&original).unwrap();
    for (format, options) in
        [("ai", json!({})), ("ai", json!({"range":"all"})), ("ai", json!({"pdfCompatible":false})), ("vectorcraft", json!({"pdfCompatible":true}))]
    {
        let saved = s.execute("file.saveAs", &json!({"format":format,"options":options})).unwrap();
        let data = bytes(&saved);
        let (pdf, native) = if format == "ai" {
            let editing = vectorcraft_pdf::editing(&data).unwrap();
            (data, vectorcraft_format::load(&editing.data).unwrap())
        } else {
            (vectorcraft_format::pdf_content(&data).unwrap(), vectorcraft_format::load(&data).unwrap())
        };
        assert!(native.artboards.is_empty(), "{format}");
        assert_eq!(native.art_bounds(), original.art_bounds());
        assert_eq!(native, *original);
        let pages = vectorcraft_pdf::info(&pdf, None).unwrap();
        assert_eq!(pages.pages.len(), 1);
        assert!((pages.pages[0].width - bounds.width()).abs() < 0.02);
        assert!((pages.pages[0].height - bounds.height()).abs() < 0.02);
    }
    assert!(s.active().unwrap().doc.artboards.is_empty());
    assert!(s.execute("document.exportPdf", &json!({"range":"2"})).is_err());
    let mut empty = board();
    for format in ["ai", "vectorcraft"] {
        let error = empty.execute("file.saveAs", &json!({"format":format,"pdfCompatible":true})).unwrap_err().to_string();
        assert!(error.contains("file.saveAs"), "{error}");
    }
}

#[test]
fn new_board_uses_new_document_defaults_and_journals_creation_date() {
    let mut s = Session::new();
    s.execute("prefs.set", &json!({"key":"unitsGeneral","value":"millimeters"})).unwrap();
    s.execute("file.new", &json!({"created":1234})).unwrap();
    let reference = s.active().unwrap().doc.clone();
    s.execute("file.newBoard", &json!({"created":1234})).unwrap();
    let doc = &s.active().unwrap().doc;
    assert!(doc.artboards.is_empty());
    assert_eq!(doc.units, reference.units);
    assert_eq!(doc.color_mode, reference.color_mode);
    assert_eq!(doc.raster_effects_ppi, reference.raster_effects_ppi);
    assert_eq!(doc.setup.background, reference.setup.background);
    assert_eq!(doc.metadata.created, Some(1234));
    s.execute("file.newBoard", &json!({})).unwrap();
    let (command, params) = s.journal.iter().last().unwrap();
    assert_eq!(command, "file.newBoard");
    assert_eq!(params["created"], json!(s.active().unwrap().doc.metadata.created));
    let mut replay = Session::new();
    replay.execute(command, params).unwrap();
    assert_eq!(replay.active().unwrap().doc.metadata.created, s.active().unwrap().doc.metadata.created);
    s.execute("file.newBoard", &json!({"created":null})).unwrap();
    assert_eq!(s.active().unwrap().doc.metadata.created, None);
    assert!(s.execute("file.newBoard", &json!({"created":"bad"})).is_err());
}

#[test]
fn every_command_runs_on_a_document_whose_artboards_were_deleted() {
    let mut failures = vec![];
    for spec in command_specs() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 300, "artboards": 2})).unwrap();
        art(&mut s);
        s.execute("artboard.delete", &json!({"indices": [0, 1]})).unwrap();
        assert!(s.active().unwrap().doc.artboards.is_empty());
        if let Err(EngineError::Internal { cmd, msg }) = s.execute(spec.id, &json!({})) {
            failures.push(format!("{cmd}: {msg}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn deleting_or_cutting_every_artboard_is_one_step_and_saves() {
    for command in ["artboard.delete", "artboard.cut"] {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 400, "height": 300, "artboards": 2})).unwrap();
        s.execute("guide.add", &json!({"vertical": true, "pos": 100, "artboard": 0})).unwrap();
        let before = s.active().unwrap().doc.clone();
        s.execute(command, &json!({"indices": [0, 1]})).unwrap();
        let doc = &s.active().unwrap().doc;
        assert!(doc.artboards.is_empty() && doc.guides.is_empty(), "{command}");
        assert!(vectorcraft_format::load(&vectorcraft_format::save(doc, false)).unwrap().artboards.is_empty());
        // A new one lies at the origin.
        s.execute("artboard.new", &json!({})).unwrap();
        assert_eq!(s.active().unwrap().doc.artboards[0].rect.origin(), Point::ZERO);
        s.execute("edit.undo", &json!({})).unwrap();
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.active().unwrap().doc, before, "{command}");
    }
}
