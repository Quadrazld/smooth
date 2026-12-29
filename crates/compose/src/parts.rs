//! Small things that move on top of painted content. The compositor runs all of them; once
//! started they cost the program nothing. Sizes are physical pixels.
use crate::gfx::{Gfx, Layer};
use crate::glass::{fade, go, put, span, ui_color};
use crate::painter::{Painter, TextStyle};
use smooth_motion::{Motion, Spring, Style};
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Matrix4x4, Vector2, Vector3};

fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn v3(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}

/// Move a visual to a place, on a spring or at once.
pub fn glide(v: &impl Interface, x: f32, y: f32, on: Option<Spring>) -> Result<()> {
    let v: Visual = v.cast()?;
    match on {
        Some(s) => {
            go(&v, h!("Offset.X"), None, x, Some(s), Duration::ZERO)?;
            go(&v, h!("Offset.Y"), None, y, Some(s), Duration::ZERO)
        }
        None => {
            v.SetOffset(v3(x, y))?;
            put(&v, h!("Offset.X"), x)?;
            put(&v, h!("Offset.Y"), y)
        }
    }
}

/// A rounded outline or highlight that glides from place to place.
pub struct Frame {
    pub visual: ShapeVisual,
    geo: CompositionRoundedRectangleGeometry,
    shape: CompositionSpriteShape,
    line: f32,
    at: Cell<Option<Rect>>,
}

impl Frame {
    /// `line`: thickness of the outline; 0 for a filled highlight.
    pub fn new(gfx: &Gfx, area: (f32, f32), line: f32, col: Color) -> Result<Frame> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(area.0, area.1))?;
        visual.SetOpacity(0.0)?;
        let geo = c.CreateRoundedRectangleGeometry()?;
        let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
        if line > 0.0 {
            shape.SetStrokeThickness(line)?;
        }
        visual.Shapes()?.Append(&shape)?;
        let f = Frame { visual, geo, shape, line, at: Cell::new(None) };
        f.color(gfx, col)?;
        Ok(f)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        if self.line > 0.0 {
            self.shape.SetStrokeBrush(&b)
        } else {
            self.shape.SetFillBrush(&b)
        }
    }
    pub fn at(&self) -> Option<Rect> {
        self.at.get()
    }
    /// Glides when it is already showing, otherwise appears in place.
    pub fn go(&self, r: Rect, radius: f32, on: Option<Spring>, time: Duration) -> Result<()> {
        let was = self.at.replace(Some(r));
        if was == Some(r) {
            return Ok(());
        }
        let i = self.line / 2.0;
        let a = r.inset(i, i);
        let q = (radius - i).max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        self.geo.SetCornerRadius(v2(q, q))?;
        match on.filter(|_| was.is_some()) {
            Some(k) => self.shape_to(a, k)?,
            None => {
                self.geo.SetOffset(v2(a.x, a.y))?;
                self.geo.SetSize(v2(a.w, a.h))?;
                Self::parts(a).into_iter().try_for_each(|(n, v)| put(&self.geo, n, v))?;
            }
        }
        if was.is_none() {
            fade(&self.visual, None, 1.0, time, Duration::ZERO)?;
        }
        Ok(())
    }
    fn shape_to(&self, a: Rect, on: Spring) -> Result<()> {
        Self::parts(a).into_iter().try_for_each(|(n, v)| go(&self.geo, n, None, v, Some(on), Duration::ZERO))
    }
    fn parts(a: Rect) -> [(&'static HSTRING, f32); 4] {
        [(h!("Offset.X"), a.x), (h!("Offset.Y"), a.y), (h!("Size.X"), a.w), (h!("Size.Y"), a.h)]
    }
    /// Draw in by `by` under a finger, and out again with 0.
    pub fn squeeze(&self, by: f32, on: Option<Spring>) -> Result<()> {
        let i = self.line / 2.0 + by;
        match (self.at.get(), on) {
            (Some(r), Some(s)) => self.shape_to(r.inset(i, i), s),
            _ => Ok(()),
        }
    }
    pub fn hide(&self, time: Duration) -> Result<()> {
        if self.at.take().is_some() {
            fade(&self.visual, None, 0.0, time, Duration::ZERO)?;
        }
        Ok(())
    }
}

/// Bars that dance to the music. With several colours they pass from bar to bar, one step at a time and only while something is heard.
pub struct Wave {
    pub visual: ShapeVisual,
    props: CompositionPropertySet,
    brushes: Vec<CompositionColorBrush>,
    colors: Vec<Color>,
    /// How many steps the colours have gone, and when the last one was.
    gone: Cell<(usize, Instant)>,
}
/// How many bars there are.
pub const BARS: usize = 7;
const BAR: [&HSTRING; BARS] = [h!("a"), h!("b"), h!("c"), h!("d"), h!("e"), h!("f"), h!("g")];

/// The colours stay for so long before they go on.
const PASS: Duration = Duration::from_millis(1100);
/// The colour of a bar when they have gone so many steps to the right.
fn worn(colors: &[Color], bar: usize, gone: usize) -> Color {
    let n = colors.len().max(1);
    colors.get((bar + n - gone % n) % n).copied().unwrap_or(Color::WHITE)
}

impl Wave {
    pub fn new(gfx: &Gfx, r: Rect, colors: Vec<Color>) -> Result<Wave> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        let props = c.CreatePropertySet()?;
        // Whole pixels, or the gaps between them would differ.
        let w = (r.w / BARS as f32 * 0.6).round().max(2.0);
        let step = ((r.w - w) / (BARS - 1) as f32).floor();
        let left = ((r.w - w - step * (BARS - 1) as f32) / 2.0).floor();
        let mut brushes = vec![];
        for (i, n) in BAR.iter().enumerate() {
            props.InsertScalar(n, 0.0)?;
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.SetCornerRadius(v2(w / 2.0, w / 2.0))?;
            let x = left + i as f32 * step;
            let tall = format!("({w} + ({} - {w}) * p.{n})", r.h);
            for (name, e) in [(h!("Size"), format!("Vector2({w}, {tall})")), (h!("Offset"), format!("Vector2({x}, ({} - {tall}) / 2)", r.h))] {
                let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
                e.SetReferenceParameter(h!("p"), &props)?;
                geo.StartAnimation(name, &e)?;
            }
            let s = c.CreateSpriteShapeWithGeometry(&geo)?;
            let b = c.CreateColorBrushWithColor(ui_color(worn(&colors, i, 0)))?;
            s.SetFillBrush(&b)?;
            visual.Shapes()?.Append(&s)?;
            brushes.push(b);
        }
        Ok(Wave { visual, props, brushes, colors, gone: Cell::new((0, Instant::now())) })
    }
    pub fn color(&mut self, colors: Vec<Color>) -> Result<()> {
        self.colors = colors;
        self.wear(Duration::from_millis(400), Duration::ZERO)
    }
    fn wear(&self, time: Duration, later: Duration) -> Result<()> {
        let c = self.props.Compositor()?;
        for (i, b) in self.brushes.iter().enumerate() {
            let a = c.CreateColorKeyFrameAnimation()?;
            // Straight from one to the other: around the wheel there would be colours the cover does not have.
            a.SetInterpolationColorSpace(CompositionColorSpace::Rgb)?;
            a.InsertKeyFrame(1.0, ui_color(worn(&self.colors, i, self.gone.get().0)))?;
            a.SetDuration(span(time))?;
            a.SetDelayTime(span(later * i as u32))?;
            b.StartAnimation(h!("Color"), &a)?;
        }
        Ok(())
    }
    /// Loudness of each bar, 0–1; it is reached in `time`. `still`: the colours stay where they are.
    pub fn set(&self, levels: &[f32; BARS], time: Duration, still: bool) -> Result<()> {
        let (n, at) = self.gone.get();
        if !still && self.colors.len() > 1 && at.elapsed() >= PASS && levels.iter().any(|l| *l > 0.02) {
            self.gone.set(((n + 1) % self.colors.len(), Instant::now()));
            self.wear(Duration::from_millis(550), Duration::from_millis(70))?;
        }
        let c = self.props.Compositor()?;
        for (n, v) in BAR.iter().zip(levels) {
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrameWithEasingFunction(1.0, v.clamp(0.0, 1.0), &c.CreateLinearEasingFunction()?)?;
            a.SetDuration(span(time))?;
            self.props.StartAnimation(n, &a)?;
        }
        Ok(())
    }
}

/// A line of text too long for its place, passing by with soft edges.
pub struct Marquee {
    pub visual: SpriteVisual,
    _text: Layer,
    _mask: Layer,
}
impl Marquee {
    pub fn new(gfx: &Rc<Gfx>, r: Rect, scale: f32, text: &str, style: TextStyle) -> Result<Marquee> {
        let c = &gfx.compositor;
        // The edge on the left lies before the text, so its first letter is whole at rest.
        const SOFT: f32 = 8.0;
        let r = rect(r.x - SOFT * scale, r.y, r.w + SOFT * scale, r.h);
        let one = gfx.shared.measure(text, style.size, style.weight, None).0.ceil() + 36.0;
        let (w, h) = (r.w / scale, r.h / scale);
        let line = gfx.layer()?;
        line.paint(one + w, h, scale, |p| {
            p.text(text, rect(SOFT, 0.0, one, h), style);
            p.text(text, rect(SOFT + one, 0.0, one, h), style);
        })?;
        let mask = gfx.layer()?;
        mask.paint(w, h, scale, |p| {
            let white = Color::WHITE;
            p.fill_gradient(p.area(), 0.0, &[(0.0, white.alpha(0.0)), (SOFT / w, white), (0.9, white), (1.0, white.alpha(0.0))], true)
        })?;
        let b = c.CreateMaskBrush()?;
        b.SetSource(line.brush())?;
        b.SetMask(mask.brush())?;
        let visual = c.CreateSpriteVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        visual.SetBrush(&b)?;
        // Rest, pass by, rest again.
        let a = c.CreateScalarKeyFrameAnimation()?;
        let linear = c.CreateLinearEasingFunction()?;
        let (rest, go) = (3.0, one / 32.0);
        a.InsertKeyFrame(0.0, 0.0)?;
        a.InsertKeyFrame(rest / (rest + go), 0.0)?;
        a.InsertKeyFrameWithEasingFunction(1.0, -(one * scale).round(), &linear)?;
        a.SetDuration(span(Duration::from_secs_f32(rest + go)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        line.brush().StartAnimation(h!("Offset.X"), &a)?;
        Ok(Marquee { visual, _text: line, _mask: mask })
    }
}

/// Where to cut a row into letters, in whole pixels, or the pieces would not fit together again. `ends`: how far the text goes with each
/// letter. Those without a width of their own, such as accents, stay with the one before. Gives the letter each piece begins with.
fn cuts(ends: impl Iterator<Item = f32>, scale: f32, w: f32) -> Vec<(usize, f32, f32)> {
    let mut v = vec![];
    let (mut from, mut first) = (0.0, 0);
    for (i, e) in ends.map(|e| (e * scale).round().min(w)).enumerate() {
        if e - from >= 1.0 {
            v.push((first, from, e));
            (from, first) = (e, i + 1);
        } else if e == from {
            first = i + 1;
        }
    }
    // What hangs over the end of the last one.
    if let Some(l) = v.last_mut() {
        l.2 = w;
    }
    v
}

/// What a letter does, in seconds from now: light up, and rise and come down again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rise {
    pub lit: f32,
    pub lights: f32,
    pub up: f32,
    pub floats: f32,
}
/// How bright a letter is before it is sung, how high it goes in units of the interface, and when in its flight it is at the top.
const DIM: f32 = 0.35;
const HIGH: f32 = 2.2;
const CREST: f32 = 0.4;
/// The light around a letter that is sung: how strong, how wide, how many seconds.
const GLOW: (f32, f32, f32) = (0.55, 5.0, 1.2);

/// Lines of text whose letters light up when they are sung, like a wave.
pub struct Verse {
    pub visual: ContainerVisual,
    _text: Vec<Layer>,
}
impl Verse {
    /// `letters`: what each does, spaces not counted. If it does not go on (`runs`), they stay as they are now.
    pub fn new(gfx: &Rc<Gfx>, scale: f32, (rows, style): (&[(Rect, String)], TextStyle), letters: &[Rise], runs: bool, glow: Option<Color>, motion: &Motion) -> Result<Verse> {
        let c = &gfx.compositor;
        let visual = c.CreateContainerVisual()?;
        let linear = c.CreateLinearEasingFunction()?;
        let up = c.CreateCubicBezierEasingFunction(v2(0.42, 0.0), v2(0.58, 1.0))?;
        let down = c.CreateCubicBezierEasingFunction(v2(0.0, 0.0), v2(0.58, 1.0))?;
        // What `keys` say, `after` a while.
        let run = |o: &CompositionObject, name: &HSTRING, keys: &[(f32, f32, &CompositionEasingFunction)], time: f32, after: f32| -> Result<()> {
            let a = c.CreateScalarKeyFrameAnimation()?;
            for (t, x, e) in keys {
                a.InsertKeyFrameWithEasingFunction(*t, *x, *e)?;
            }
            a.SetDuration(span(Duration::from_secs_f32(time.max(0.001))))?;
            if after > 0.0 {
                a.SetDelayTime(span(Duration::from_secs_f32(after)))?;
                a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
            }
            o.StartAnimation(name, &a)
        };
        let (linear, up, down): (CompositionEasingFunction, CompositionEasingFunction, CompositionEasingFunction) = (linear.cast()?, up.cast()?, down.cast()?);
        let (mut text, mut before) = (vec![], 0);
        for (r, s) in rows {
            let l = gfx.layer()?;
            l.paint(r.w, r.h, scale, |p| p.text(s, p.area(), style))?;
            let (x, y) = ((r.x * scale).round(), (r.y * scale).round());
            let ends = s.char_indices().map(|(i, ch)| gfx.shared.measure(&s[..i + ch.len_utf8()], style.size, style.weight, None).0);
            for (first, a, b) in cuts(ends, scale, (r.w * scale).ceil()) {
                let mut chars = s.chars().skip(first);
                if chars.next().is_none_or(char::is_whitespace) {
                    continue;
                }
                let n = before + s.chars().take(first).filter(|c| !c.is_whitespace()).count();
                // All of them look at the same picture, each at its own part.
                let brush = c.CreateSurfaceBrushWithSurface(&l.brush().Surface()?)?;
                brush.SetStretch(CompositionStretch::None)?;
                brush.SetHorizontalAlignmentRatio(0.0)?;
                brush.SetVerticalAlignmentRatio(0.0)?;
                brush.SetOffset(v2(-a, 0.0))?;
                let v = c.CreateSpriteVisual()?;
                v.SetSize(v2(b - a, (r.h * scale).ceil()))?;
                v.SetBrush(&brush)?;
                v.SetOffset(v3(x + a, y))?;
                visual.Children()?.InsertAtTop(&v)?;
                let Some(m) = letters.get(n).filter(|_| !motion.reduced) else { continue };
                let light = |t: f32| DIM + (1.0 - DIM) * ((t - m.lit) / m.lights.max(0.001)).clamp(0.0, 1.0);
                v.SetOpacity(light(0.0))?;
                if !runs {
                    continue;
                }
                if m.lit + m.lights > 0.0 {
                    run(&v.cast()?, h!("Opacity"), &[(0.0, light(0.0), &linear), (1.0, 1.0, &linear)], m.lights + m.lit.min(0.0), m.lit)?;
                }
                // One that is in the air already when this begins stays down.
                if m.up > -0.05 && motion.style != Style::Calm {
                    run(&v.cast()?, h!("Offset.Y"), &[(0.0, y, &linear), (CREST, y - HIGH * scale, &up), (1.0, y, &down)], m.floats, m.up)?;
                }
                if let Some(col) = glow.filter(|_| m.lit > -0.05) {
                    let shadow = c.CreateDropShadow()?;
                    shadow.SetMask(&brush)?;
                    shadow.SetColor(ui_color(col))?;
                    shadow.SetBlurRadius(GLOW.1 * scale)?;
                    shadow.SetOpacity(0.0)?;
                    v.SetShadow(&shadow)?;
                    run(&shadow.cast()?, h!("Opacity"), &[(0.0, 0.0, &linear), (0.12, GLOW.0, &linear), (1.0, 0.0, &down)], GLOW.2, m.lit)?;
                }
            }
            before += s.chars().filter(|c| !c.is_whitespace()).count();
            text.push(l);
        }
        Ok(Verse { visual, _text: text })
    }
    /// Up from below, where the one before was.
    pub fn enter(&self, scale: f32, motion: &Motion) -> Result<()> {
        let time = motion.turn();
        if time.is_zero() {
            return Ok(());
        }
        go(&self.visual, h!("Offset.Y"), Some(9.0 * scale), 0.0, motion.retreat(), Duration::ZERO)?;
        fade(&self.visual, Some(0.0), 1.0, time, time / 5)
    }
    /// Up and away, for the next one.
    pub fn leave(&self, scale: f32, motion: &Motion) -> Result<Duration> {
        let out = motion.turn() / 2;
        go(&self.visual, h!("Offset.Y"), None, -9.0 * scale, motion.retreat(), Duration::ZERO)?;
        fade(&self.visual, None, 0.0, out, Duration::ZERO)?;
        Ok(out)
    }
}

/// Let a strip of scrolled content fade out at the edges of its view instead of being cut off.
/// `scroller` moves the strips, `y` is the strip's place on it, `view` and `total` are heights.
pub fn soft_edges(gfx: &Gfx, strip: &Layer, scroller: &Visual, y: f32, view: f32, total: f32, soft: f32) -> Result<()> {
    let c = &gfx.compositor;
    let g = c.CreateLinearGradientBrush()?;
    g.SetMappingMode(CompositionMappingMode::Absolute)?;
    g.SetStartPoint(v2(0.0, 0.0))?;
    g.SetEndPoint(v2(0.0, view))?;
    let expr = |e: String| -> Result<ExpressionAnimation> {
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
        e.SetReferenceParameter(h!("s"), scroller)?;
        Ok(e)
    };
    // Nothing fades at an end that has been reached.
    let top = format!("Clamp(-s.Offset.Y, 0, {soft}) / {view}");
    let bottom = format!("1 - Clamp({total} - {view} + s.Offset.Y, 0, {soft}) / {view}");
    for (a, at) in [(0.0, None), (1.0, Some(top)), (1.0, Some(bottom)), (0.0, None)] {
        let last = g.ColorStops()?.Size()? == 3;
        let s = c.CreateColorGradientStopWithOffsetAndColor(last as u8 as f32, ui_color(Color::WHITE.alpha(a)))?;
        if let Some(e) = at {
            s.StartAnimation(h!("Offset"), &expr(e)?)?;
        }
        g.ColorStops()?.Append(&s)?;
    }
    g.StartAnimation(h!("Offset"), &expr(format!("Vector2(0, -s.Offset.Y - {y})"))?)?;
    let b = c.CreateMaskBrush()?;
    b.SetSource(strip.brush())?;
    b.SetMask(&g)?;
    strip.visual.SetBrush(&b)
}

/// A leaf of a book that turns around its left edge, towards whoever looks at it.
pub struct Turn {
    pub visual: ContainerVisual,
    _faces: [Layer; 2],
}
impl Turn {
    /// `r`: where it lies when it is on the right, in pixels. How far it is open at first and at last, in degrees: at 180 it lies on the left.
    pub fn new(gfx: &Rc<Gfx>, r: Rect, scale: f32, (from, to): (f32, f32), time: Duration, front: impl FnOnce(&mut Painter), back: impl FnOnce(&mut Painter)) -> Result<Turn> {
        let c = &gfx.compositor;
        let up = Vector3 { X: 0.0, Y: 1.0, Z: 0.0 };
        let (visual, leaf) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        visual.SetSize(v2(r.w * 2.0, r.h))?;
        visual.SetOffset(Vector3 { X: r.x - r.w, Y: r.y, Z: 0.0 })?;
        // What is nearer looks larger, seen from above the middle of the book.
        let (x, y, near) = (r.w, r.h / 2.0, -1.0 / (r.w * 5.0));
        visual.SetTransformMatrix(Matrix4x4 { M11: 1.0, M22: 1.0, M33: 1.0, M31: x * near, M32: y * near, M34: near, M44: 1.0, ..Default::default() })?;
        leaf.SetSize(v2(r.w, r.h))?;
        leaf.SetOffset(Vector3 { X: r.w, Y: 0.0, Z: 0.0 })?;
        leaf.SetRotationAxis(up)?;
        let faces = [gfx.layer()?, gfx.layer()?];
        faces[0].paint(r.w / scale, r.h / scale, scale, front)?;
        faces[1].paint(r.w / scale, r.h / scale, scale, back)?;
        for f in &faces {
            f.visual.SetBackfaceVisibility(CompositionBackfaceVisibility::Hidden)?;
            leaf.Children()?.InsertAtTop(&f.visual)?;
        }
        // Its other side is seen from behind.
        faces[1].visual.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: 0.0, Z: 0.0 })?;
        faces[1].visual.SetRotationAxis(up)?;
        faces[1].visual.SetRotationAngleInDegrees(180.0)?;
        visual.Children()?.InsertAtTop(&leaf)?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        let ease = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.45, Y: 0.05 }, Vector2 { X: 0.25, Y: 1.0 })?;
        a.InsertKeyFrame(0.0, -from)?;
        a.InsertKeyFrameWithEasingFunction(1.0, -to, &ease)?;
        a.SetDuration(span(time))?;
        leaf.StartAnimation(h!("RotationAngleInDegrees"), &a)?;
        Ok(Turn { visual, _faces: faces })
    }
}

/// The blinking line in a text field.
pub struct Caret {
    pub visual: SpriteVisual,
}
impl Caret {
    pub fn new(gfx: &Gfx, col: Color) -> Result<Caret> {
        let visual = gfx.compositor.CreateSpriteVisual()?;
        visual.SetBrush(&gfx.compositor.CreateColorBrushWithColor(ui_color(col))?)?;
        Ok(Caret { visual })
    }
    /// Every move starts the blink over, so it is always visible while typing.
    pub fn place(&self, r: Rect) -> Result<()> {
        self.visual.SetOffset(v3(r.x.round(), r.y.round()))?;
        self.visual.SetSize(v2(r.w.max(1.0).round(), r.h.round()))?;
        let c = self.visual.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        let step = c.CreateStepEasingFunctionWithStepCount(1)?;
        a.InsertKeyFrame(0.0, 1.0)?;
        a.InsertKeyFrameWithEasingFunction(0.5, 0.0, &step)?;
        a.InsertKeyFrameWithEasingFunction(1.0, 1.0, &step)?;
        a.SetDuration(span(Duration::from_millis(1060)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        self.visual.StartAnimation(h!("Opacity"), &a)
    }
}

/// How far the pointer reaches: icons near it grow. One per bar.
pub struct Lens {
    pub props: CompositionPropertySet,
}
impl Lens {
    pub fn new(gfx: &Gfx) -> Result<Lens> {
        let props = gfx.compositor.CreatePropertySet()?;
        props.InsertScalar(h!("x"), 0.0)?;
        props.InsertScalar(h!("k"), 0.0)?;
        Ok(Lens { props })
    }
    /// Let a visual centred at `x` (in the lens' coordinates) grow up to `max` times.
    pub fn attach(&self, v: &Visual, reach: f32, max: f32) -> Result<()> {
        let c = v.Compositor()?;
        let near = "Max(0, 1 - Abs(this.Target.Offset.X + this.Target.Size.X / 2 - l.x) / r)";
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(1 + l.k * m * {near} * {near} * (3 - 2 * {near}), 1 + l.k * m * {near} * {near} * (3 - 2 * {near}), 1)")))?;
        e.SetReferenceParameter(h!("l"), &self.props)?;
        e.SetScalarParameter(h!("r"), reach)?;
        e.SetScalarParameter(h!("m"), max - 1.0)?;
        v.StartAnimation(h!("Scale"), &e)
    }
    pub fn follow(&self, x: f32) -> Result<()> {
        self.props.InsertScalar(h!("x"), x)
    }
    /// 1 while the pointer is over the bar, 0 otherwise.
    pub fn strength(&self, k: f32, time: Duration) -> Result<()> {
        let c = self.props.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(1.0, k)?;
        a.SetDuration(span(time.max(Duration::from_millis(1))))?;
        self.props.StartAnimation(h!("k"), &a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn letters_fit_together_again() {
        // The third has no width of its own, the last hangs over.
        let v = cuts([6.3, 12.9, 12.9, 20.2].into_iter(), 1.5, 100.0);
        assert_eq!(v, [(0, 0.0, 9.0), (1, 9.0, 19.0), (3, 19.0, 100.0)]);
        assert!(v.windows(2).all(|w| w[0].2 == w[1].1));
        assert_eq!(cuts([50.0, 90.0, 140.0].into_iter(), 1.0, 100.0), [(0, 0.0, 50.0), (1, 50.0, 90.0), (2, 90.0, 100.0)], "never beyond its place");
        assert!(cuts([].into_iter(), 1.0, 100.0).is_empty());
    }
}
