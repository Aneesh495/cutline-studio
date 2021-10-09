//! Node-based color and effect DAG evaluator (serial, parallel, and layer-mixer nodes).

use crate::blur::apply_gaussian_blur;
use crate::stylize::apply_clarity_highpass;
use cs_color::{blend_pixel, AscCdl, BlendMode, CubeLut, ThreeWayWheels};
use cs_core::Result;
use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum GradeNodeOp {
    Wheels(ThreeWayWheels),
    Cdl(AscCdl),
    Lut(CubeLut),
    GaussianBlur { sigma: f32 },
    Clarity { amount: f32, sigma: f32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GradeNode {
    pub id: String,
    pub enabled: bool,
    pub mix: f32,
    pub op: GradeNodeOp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GradeNodeGraph {
    pub nodes: Vec<GradeNode>,
    pub layer_blend: BlendMode,
}

impl GradeNodeGraph {
    /// Evaluates the ordered node chain on `src` with per-node wet/dry mix.
    pub fn evaluate(&self, src: &PhotoBuffer) -> Result<PhotoBuffer> {
        let mut cur = src.clone();
        for node in &self.nodes {
            if !node.enabled || node.mix <= 1e-4 {
                continue;
            }
            let next = match &node.op {
                GradeNodeOp::Wheels(w) => map_pixels(&cur, |rgb| w.apply(rgb)),
                GradeNodeOp::Cdl(c) => map_pixels(&cur, |rgb| c.apply(rgb)),
                GradeNodeOp::Lut(l) => map_pixels(&cur, |rgb| l.apply(rgb)),
                GradeNodeOp::GaussianBlur { sigma } => apply_gaussian_blur(&cur, *sigma)?,
                GradeNodeOp::Clarity { amount, sigma } => {
                    apply_clarity_highpass(&cur, *amount, *sigma)?
                }
            };
            let mix = node.mix.clamp(0.0, 1.0);
            if (mix - 1.0).abs() < 1e-4 {
                cur = next;
            } else {
                for y in 0..cur.height {
                    for x in 0..cur.width {
                        let a = cur.get_pixel(x, y);
                        let b = next.get_pixel(x, y);
                        let blended = blend_pixel(a, b, self.layer_blend, mix);
                        cur.set_pixel(x, y, blended);
                    }
                }
            }
        }
        Ok(cur)
    }
}

fn map_pixels<F: Fn([f32; 3]) -> [f32; 3]>(buf: &PhotoBuffer, f: F) -> PhotoBuffer {
    let mut out = buf.clone();
    for px in out.data.chunks_exact_mut(4) {
        let mapped = f([px[0], px[1], px[2]]);
        px[0] = mapped[0].clamp(0.0, 1.0);
        px[1] = mapped[1].clamp(0.0, 1.0);
        px[2] = mapped[2].clamp(0.0, 1.0);
    }
    out
}
