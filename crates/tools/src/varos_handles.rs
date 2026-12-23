//! Varos Lite's screen-point dimensions shared by the canvas and tool hit tests.

use crate::ToolContext;

#[derive(Clone, Copy, Debug)]
pub struct LiteHandles {
    pub anchor: f32,
    pub dot_radius: f32,
    pub box_side: f32,
    pub corner_radius: f32,
}

impl LiteHandles {
    pub fn new(size: u32) -> Self {
        let step = (size.clamp(1, 7) as f32 - 3.0) * 1.5;
        Self { anchor: 7.0 + step, dot_radius: 4.0 + step / 2.0, box_side: 9.0 + step, corner_radius: 4.5 + step / 2.0 }
    }
}

impl ToolContext<'_> {
    pub(crate) fn box_handle_tol(&self) -> f64 {
        self.tol(self.lite_handles.map_or(5.0, |h| f64::from(h.box_side) / 2.0 + 2.0))
    }

    pub(crate) fn corner_widget_tol(&self) -> f64 {
        self.tol(self.lite_handles.map_or(5.0, |h| f64::from(h.corner_radius) + 2.0))
    }
}
