//! Spatial clip masks (rectangle, ellipse, polygon) with feathering and inversion.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum ClipMaskShape {
    Rectangle {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    },
    Ellipse {
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
    },
    Polygon {
        vertices: Vec<[f32; 2]>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipMask {
    pub id: String,
    pub enabled: bool,
    pub inverted: bool,
    pub feather: f32,
    pub opacity: f32,
    pub shape: ClipMaskShape,
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-5)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Evaluates clip mask coverage in `[0, 1]` at normalized frame coordinates `(nx, ny)`.
pub fn evaluate_clip_mask(mask: &ClipMask, nx: f32, ny: f32) -> f32 {
    if !mask.enabled {
        return 1.0;
    }
    let f = mask.feather.clamp(0.001, 0.5);
    let raw = match &mask.shape {
        ClipMaskShape::Rectangle {
            x,
            y,
            width,
            height,
        } => {
            let cx = x + width * 0.5;
            let cy = y + height * 0.5;
            let hx = (width * 0.5).max(1e-4);
            let hy = (height * 0.5).max(1e-4);
            let dx = (nx - cx).abs() - hx;
            let dy = (ny - cy).abs() - hy;
            let signed_dist = dx.max(dy);
            1.0 - smoothstep(-f, f, signed_dist)
        }
        ClipMaskShape::Ellipse { cx, cy, rx, ry } => {
            let dx = (nx - cx) / rx.max(1e-4);
            let dy = (ny - cy) / ry.max(1e-4);
            let d = (dx * dx + dy * dy).sqrt();
            1.0 - smoothstep(1.0 - f, 1.0 + f, d)
        }
        ClipMaskShape::Polygon { vertices } => {
            if vertices.len() < 3 {
                return 0.0;
            }
            let inside = point_in_polygon(nx, ny, vertices);
            let dist = min_edge_distance(nx, ny, vertices);
            let signed = if inside { -dist } else { dist };
            1.0 - smoothstep(-f, f, signed)
        }
    };
    let oriented = if mask.inverted { 1.0 - raw } else { raw };
    (oriented * mask.opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0)
}

fn point_in_polygon(x: f32, y: f32, poly: &[[f32; 2]]) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let xi = poly[i][0];
        let yi = poly[i][1];
        let xj = poly[j][0];
        let yj = poly[j][1];
        let intersect = ((yi > y) != (yj > y))
            && (x < (xj - xi) * (y - yi) / ((yj - yi) + 1e-12) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn min_edge_distance(x: f32, y: f32, poly: &[[f32; 2]]) -> f32 {
    let mut min_d = f32::MAX;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let vx = b[0] - a[0];
        let vy = b[1] - a[1];
        let len2 = vx * vx + vy * vy;
        let t = if len2 < 1e-12 {
            0.0
        } else {
            (((x - a[0]) * vx + (y - a[1]) * vy) / len2).clamp(0.0, 1.0)
        };
        let px = a[0] + t * vx;
        let py = a[1] + t * vy;
        let d = ((x - px).powi(2) + (y - py).powi(2)).sqrt();
        if d < min_d {
            min_d = d;
        }
    }
    min_d
}
