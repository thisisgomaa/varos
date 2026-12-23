//! Lite's enlarged hit areas follow the drawn controls in screen points.
use crate::VectorcraftApp;
use serde_json::json;
use vectorcraft_engine::Session;
use vectorcraft_geom::{Point, Vec2};
use vectorcraft_tools::{Cursor, Mods};

#[test]
fn picking_grows_with_the_display_size_at_each_zoom() {
    let mut app = VectorcraftApp::new(Session::new(), Default::default());
    app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
    app.run("shape.rectangle", json!({"x": 100, "y": 100, "width": 100, "height": 100})).unwrap();
    for zoom in [1.0, 2.0] {
        for size in [3, 7] {
            app.run("prefs.set", json!({"key": "anchorSize", "value": size})).unwrap();
            app.select_tool("selection");
            let mut view = app.view_info();
            view.zoom = zoom;
            let outside = Point::new(100.0 - 7.0 / zoom, 100.0);
            let corner = Point::new(100.0, 100.0) + Vec2::new(10.0, 17.0) / zoom;
            let cursor = |app: &mut VectorcraftApp, p| app.session.cursor(p, Mods::default(), view);
            assert_eq!(cursor(&mut app, outside) == Cursor::ResizeNwSe, size == 7);
            assert_eq!(cursor(&mut app, corner) == Cursor::CornerRadius, size == 7);
            app.select_tool("directSelection");
            assert_eq!(cursor(&mut app, outside) == Cursor::DirectAnchorSelected, size == 7);
        }
    }
}
