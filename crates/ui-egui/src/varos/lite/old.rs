//! The layout file before version 3: Properties and Layers were an inspector (one panel with two
//! tabs, or split in two), and the other panels one to a box, in ratio trees with the inspector as
//! a box among them.
use super::boxes::{Boxes, group};
use crate::varos::shell::floats::Float;
use crate::varos::shell::tree::{Node, PanelBox};
use egui::{Rect, pos2, vec2};
use serde::Deserialize;

const INSPECTOR: &str = "inspector";

#[derive(Deserialize)]
#[serde(default)]
pub(super) struct Layout {
    version: u8,
    edge: u8,
    corner: u8,
    dock: u8,
    width: f32,
    xy: [f32; 2],
    split: Option<Detached>,
    single_layers: bool,
    boxes: Placed,
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            version: 1,
            edge: 2,
            corner: 3,
            dock: 1,
            width: 297.,
            xy: [0.8, 0.3],
            split: Some(Detached { layers: true, dock: 0, width: 350., xy: [0.1, 0.3] }),
            single_layers: false,
            boxes: Placed::default(),
        }
    }
}
/// The half of the inspector that was split off. `dock`: left, right or floating at `xy`, a
/// fraction of the room there was.
#[derive(Deserialize)]
struct Detached {
    layers: bool,
    dock: u8,
    width: f32,
    xy: [f32; 2],
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Placed {
    columns: [Option<Node>; 2],
    widths: [f32; 2],
    floats: Vec<Float>,
}

impl From<Layout> for super::Layout {
    fn from(old: Layout) -> Self {
        let main = |tabs: &[&str], active| (old.dock, old.width, old.xy, group(tabs, active));
        let inspector = match &old.split {
            Some(s) => {
                let (first, second) = if s.layers { ("properties", "layers") } else { ("layers", "properties") };
                vec![main(&[first], 0), (s.dock, s.width, s.xy, group(&[second], 0))]
            }
            None => vec![main(&["properties", "layers"], usize::from(old.single_layers))],
        };
        let mut boxes = Boxes::empty([300.; 2]);
        for (side, column) in old.boxes.columns.iter().enumerate() {
            let here: Vec<_> = inspector.iter().filter(|i| usize::from(i.0) == side).collect();
            let own = old.boxes.widths.get(side).copied().filter(|w| *w > 0.);
            boxes.set_width(side, here.first().map_or(own.unwrap_or(300.), |i| i.1));
            let names: Vec<&str> = column.iter().flat_map(Node::boxes).filter_map(PanelBox::front).collect();
            // It was on top of boxes that didn't know of it.
            let names = if names.contains(&INSPECTOR) { names } else { [vec![INSPECTOR], names].concat() };
            for name in names {
                if name == INSPECTOR {
                    for i in &here {
                        boxes.dock(side, i.3.clone(), None);
                    }
                } else {
                    boxes.dock(side, group(&[name], 0), None);
                }
            }
        }
        // Placed in a usual window; the one there is keeps it inside.
        for (_, width, [x, y], tabs) in inspector.into_iter().filter(|i| i.0 > 1) {
            boxes.float(tabs, Rect::from_min_size(pos2(300. + x * 600., 100. + y * 200.), vec2(width, 560.)));
        }
        for float in old.boxes.floats {
            let rect = float.rect();
            boxes.float(float.panels, rect);
        }
        Self { version: old.version, edge: old.edge, corner: old.corner, free: None, boxes }
    }
}
