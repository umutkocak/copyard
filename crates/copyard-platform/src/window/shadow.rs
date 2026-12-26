//! What the shadow of a pane of glass looks like, wherever the system draws it.

pub struct Shadow {
    /// How far the shadow fades out. That is three standard deviations of the blur.
    pub blur: f32,
    /// How far it lies below the pane.
    pub drop: f32,
    pub opacity: f32,
}

/// A tight shadow that draws the edge and a wide one that lifts the pane, which has this height.
pub fn shadows(height: f32, dark: bool, scale: f32) -> [Shadow; 2] {
    let large = height > 120.0 * scale;
    let strength = if dark { 1.7 } else { 1.0 };
    let wide = if large {
        Shadow { blur: 38.0, drop: 12.0, opacity: 0.16 * strength }
    } else {
        Shadow { blur: 20.0, drop: 5.0, opacity: 0.12 * strength }
    };
    let tight = Shadow { blur: 4.0, drop: 1.0, opacity: 0.10 * strength };
    [wide, tight].map(|shadow| Shadow { blur: shadow.blur * scale, drop: shadow.drop * scale, ..shadow })
}
