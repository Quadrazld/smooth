//! Many small things that drift behind painted content, each on a loop of its own. The compositor runs all of them; once started they cost the
//! program nothing.
use crate::glass::{span, ui_color};
use crate::play::light;
use crate::Gfx;
use smooth_shapes::color::Color;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// How long a loop takes, and what the value is at which part of it. One alone stays as it is.
pub type Loop<'a> = (Duration, &'a [(f32, f32)]);
/// One of them. `x` and `y` are its middle; everything is in units of the interface.
pub struct Grain<'a> {
    /// Round and soft towards its rim, or a plain bar.
    pub soft: bool,
    pub color: Color,
    pub size: (f32, f32),
    /// In degrees.
    pub lean: Loop<'a>,
    pub x: Loop<'a>,
    pub y: Loop<'a>,
    pub light: Loop<'a>,
}

/// `k`: pixels to a unit.
pub fn air<'a>(gfx: &Gfx, k: f32, grains: impl Iterator<Item = Grain<'a>>) -> Result<ContainerVisual> {
    let c = &gfx.compositor;
    let root = c.CreateContainerVisual()?;
    let (kids, linear) = (root.Children()?, c.CreateLinearEasingFunction()?);
    // Those that look alike share what they are painted with.
    let mut brushes: Vec<(bool, Color, CompositionBrush)> = vec![];
    for g in grains {
        let brush = match brushes.iter().find(|b| b.0 == g.soft && b.1 == g.color) {
            Some(b) => b.2.clone(),
            None => {
                let b: CompositionBrush = if g.soft { light(c, g.color)?.cast()? } else { c.CreateColorBrushWithColor(ui_color(g.color))?.cast()? };
                brushes.push((g.soft, g.color, b.clone()));
                b
            }
        };
        let v = c.CreateSpriteVisual()?;
        let (w, h) = (g.size.0 * k, g.size.1 * k);
        v.SetSize(Vector2 { X: w, Y: h })?;
        v.SetBrush(&brush)?;
        v.SetCenterPoint(Vector3 { X: w / 2.0, Y: h / 2.0, Z: 0.0 })?;
        v.SetRotationAngleInDegrees(g.lean.1.first().map_or(0.0, |f| f.1))?;
        let at = |l: &Loop, by: f32| l.1.first().map_or(0.0, |f| f.1 * k - by);
        v.SetOffset(Vector3 { X: at(&g.x, w / 2.0), Y: at(&g.y, h / 2.0), Z: 0.0 })?;
        v.SetOpacity(g.light.1.first().map_or(1.0, |f| f.1))?;
        for (name, (time, keys), k, by) in [(h!("Offset.X"), g.x, k, w / 2.0), (h!("Offset.Y"), g.y, k, h / 2.0), (h!("Opacity"), g.light, 1.0, 0.0), (h!("RotationAngleInDegrees"), g.lean, 1.0, 0.0)]
        {
            if keys.len() > 1 {
                let a = c.CreateScalarKeyFrameAnimation()?;
                keys.iter().try_for_each(|(t, x)| a.InsertKeyFrameWithEasingFunction(*t, x * k - by, &linear))?;
                a.SetDuration(span(time))?;
                a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
                v.StartAnimation(name, &a)?;
            }
        }
        kids.InsertAtTop(&v)?;
    }
    Ok(root)
}
