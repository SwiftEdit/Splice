//! What the tunnel draws, independent of the UI toolkit. Points are in the
//! 680 × 400 scene space; colours are straight RGBA, 0..1.

#[derive(Debug, Clone)]
pub enum Shape {
    Rect { min: [f32; 2], max: [f32; 2], color: [f32; 4] },
    Circle { center: [f32; 2], radius: f32, color: [f32; 4] },
    /// Soft glow: `steps` discs of `color`, radii shrinking evenly from
    /// `radius` to zero.
    Glow { center: [f32; 2], radius: f32, steps: u8, color: [f32; 4] },
    /// Straight line with round caps.
    Line { a: [f32; 2], b: [f32; 2], width: f32, color: [f32; 4] },
    /// Closed outline.
    Outline { points: Vec<[f32; 2]>, width: f32, color: [f32; 4] },
    /// Filled convex polygon.
    Polygon { points: Vec<[f32; 2]>, color: [f32; 4] },
}
