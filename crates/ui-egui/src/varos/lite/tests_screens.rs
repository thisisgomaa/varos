//! Offscreen captures of Home, New and the tool strip's edit mode (wgpu, no window). Only with
//! `LITE_SCREENS_DIR` set; `LITE_SCREENS_DOC` is the document to show.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use super::tests_frame::{NARROW, WIDE, click, escape, harness, place, set_layout, steps};
use super::{Layout, tests_fields, tests_home::Folder, tests_toolbar};
use crate::{Services, VectorcraftApp};
use egui::{Modifiers, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use serde_json::json;
use vectorcraft_engine::Session;

type App = Harness<'static, VectorcraftApp>;

fn start(folder: Option<&Folder>, doc: &[u8]) -> VectorcraftApp {
    let services =
        Services { read: Some(Box::new(|p| std::fs::read(p).map_err(|e| e.to_string()))), reveal: Some(Box::new(|_| Ok(()))), ..Default::default() };
    let mut app = VectorcraftApp::new(Session::new(), services);
    if let Some(folder) = folder {
        for name in ["Orbit.varos", "بطاقة عمل.varos", "Poster draft with a rather long name.varos", "Moved elsewhere.varos"] {
            let path = folder.file(name);
            if name.starts_with("Moved") {
                std::fs::remove_file(&path).unwrap();
            } else {
                if name.starts_with("Orbit") {
                    std::fs::write(&path, doc).unwrap();
                }
                crate::varos::home::cache_document(&path);
            }
            app.ui.recent_files.push(path);
        }
    }
    app
}

#[test]
fn capture_home_and_toolbar() {
    let Some(dir) = std::env::var_os("LITE_SCREENS_DIR").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let doc = std::fs::read(std::env::var_os("LITE_SCREENS_DOC").unwrap()).unwrap();
    let on_its_own = |run: &(dyn Fn() + Sync)| std::thread::scope(|s| s.spawn(run).join().unwrap());
    for (size, prefix) in [(WIDE, ""), (NARROW, "Narrow-")] {
        let save = |h: &mut App, n: u8, name: &str| {
            steps(h, 6);
            // The harness puts an 8-point margin around the app.
            let image = h.render().unwrap();
            let (w, tall) = (image.width() - 32, image.height() - 32);
            image::imageops::crop_imm(&image, 16, 16, w, tall).to_image().save(dir.join(format!("{n}-{prefix}{name}.png"))).unwrap();
        };
        let open = |app: VectorcraftApp| harness(app, size + vec2(16., 16.), true);
        on_its_own(&|| {
            let mut h = open(start(None, &doc));
            save(&mut h, 45, "Home-no-recents");
            let folder = Folder::new();
            let mut h = open(start(Some(&folder), &doc));
            save(&mut h, 46, "Home");
            click(&mut h, "Branding");
            save(&mut h, 55, "Home-Branding-sizes");
            click(&mut h, "Print");
            save(&mut h, 47, "Home-Print-sizes");
            click(&mut h, "File options: Orbit");
            save(&mut h, 48, "Home-file-options");
        });
        on_its_own(&|| {
            let folder = Folder::new();
            let mut h = open(start(Some(&folder), &doc));
            let at = h.get_by_role_and_label(egui::accesskit::Role::Button, "بطاقة عمل").rect().center();
            super::tests_frame::click_at(&mut h, at);
            click(&mut h, "Fit all");
            save(&mut h, 56, "Arabic-name");
        });
        on_its_own(&|| {
            let mut app = start(None, &doc);
            crate::io::open_bytes(&mut app, "Orbit.varos", &doc, None).unwrap();
            app.ui.status.clear();
            let mut h = open(app);
            click(&mut h, "Fit all");
            click(&mut h, "New canvas");
            click(&mut h, "Social");
            save(&mut h, 49, "New-with-sizes");
            escape(&mut h);
            escape(&mut h);
            let at = h.get_by_label_contains("Rectangle Tool").rect().center();
            tests_toolbar::right_click(&mut h, at);
            save(&mut h, 50, "Toolbar-right-click");
            escape(&mut h);
            tests_toolbar::edit(&mut h);
            save(&mut h, 51, "Toolbar-edit-mode");
            let to = place(&h, "canvas").left_center() + vec2(20., 0.);
            tests_toolbar::carry(&mut h, to);
            save(&mut h, 52, "Toolbar-drag-dock-left");
            h.drop_at(to);
            steps(&mut h, 3);
            escape(&mut h);
            set_layout(&mut h, Layout { free: Some([0.5, 0.12]), ..Default::default() });
            save(&mut h, 53, "Toolbar-free");
            set_layout(&mut h, Layout::default());
            let id = h.state().session.active().unwrap().doc.layers[0].children().unwrap()[20].id.0;
            h.state_mut().run("select.set", json!({"ids": [id]})).unwrap();
            steps(&mut h, 4);
            let at = tests_fields::field(&h, "Width").center();
            tests_fields::pull(&mut h, at, 60., Modifiers::NONE);
            save(&mut h, 54, "Number-scrub");
        });
    }
}
