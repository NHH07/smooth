//! Small things that move on top of painted content. The compositor runs all of them; once
//! started they cost the program nothing. Sizes are physical pixels.
use crate::gfx::{Gfx, Layer};
use crate::glass::{fade, go, put, span, ui_color};
use crate::painter::TextStyle;
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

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

/// Bars that dance to the music.
pub struct Wave {
    pub visual: ShapeVisual,
    props: CompositionPropertySet,
    shapes: Vec<CompositionSpriteShape>,
}
const BAR: [&HSTRING; 5] = [h!("a"), h!("b"), h!("c"), h!("d"), h!("e")];

impl Wave {
    pub fn new(gfx: &Gfx, r: Rect, col: Color) -> Result<Wave> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        let props = c.CreatePropertySet()?;
        let step = r.w / BAR.len() as f32;
        let w = (step * 0.62).round().max(2.0);
        let mut shapes = vec![];
        for (i, n) in BAR.iter().enumerate() {
            props.InsertScalar(n, 0.0)?;
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.SetCornerRadius(v2(w / 2.0, w / 2.0))?;
            let x = (i as f32 * step + (step - w) / 2.0).round();
            let tall = format!("({w} + ({} - {w}) * p.{n})", r.h);
            for (name, e) in [(h!("Size"), format!("Vector2({w}, {tall})")), (h!("Offset"), format!("Vector2({x}, ({} - {tall}) / 2)", r.h))] {
                let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
                e.SetReferenceParameter(h!("p"), &props)?;
                geo.StartAnimation(name, &e)?;
            }
            let s = c.CreateSpriteShapeWithGeometry(&geo)?;
            visual.Shapes()?.Append(&s)?;
            shapes.push(s);
        }
        let w = Wave { visual, props, shapes };
        w.color(gfx, col)?;
        Ok(w)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        self.shapes.iter().try_for_each(|s| s.SetFillBrush(&b))
    }
    /// Loudness of each bar, 0–1; it is reached in `time`.
    pub fn set(&self, levels: &[f32; 5], time: Duration) -> Result<()> {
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

/// How near the pointer is to an icon that rests in the middle of `h`: 1 right under it, 0 out of reach.
const BELL: &str = "(0.5 * (1 + Cos(3.14159265 * Clamp(((h.Offset.X + h.Size.X * 0.5) - i.x) / i.r, -1, 1))))";
/// How far something that rests there makes way. The sum of all the growth between it and the pointer.
const SHIFT: &str =
    "(i.k * i.m * i.push * (Clamp(((h.Offset.X + h.Size.X * 0.5) - i.x) / i.r, -1, 1) + Sin(3.14159265 * Clamp(((h.Offset.X + h.Size.X * 0.5) - i.x) / i.r, -1, 1)) / 3.14159265) - d.mid)";

/// Apple-style macOS Dock fisheye magnification: cosine-bell scaling with exact integral
/// horizontal push-apart and synchronized dock glass widening, all driven on the GPU compositor.
pub struct Lens {
    pub input: CompositionPropertySet,
    pub derived: CompositionPropertySet,
}
impl Lens {
    pub fn new(gfx: &Gfx) -> Result<Lens> {
        let c = &gfx.compositor;
        let input = c.CreatePropertySet()?;
        for (k, v) in [(h!("x"), 0.0f32), (h!("k"), 0.0), (h!("min_c"), 0.0), (h!("max_c"), 0.0), (h!("r"), 140.0), (h!("m"), 0.5), (h!("push"), 40.0), (h!("lift"), -4.0)] {
            input.InsertScalar(k, v)?;
        }
        let derived = c.CreatePropertySet()?;
        derived.InsertScalar(h!("ew"), 0.0)?;
        derived.InsertScalar(h!("mid"), 0.0)?;

        let u_min = "Clamp((i.min_c - i.x) / i.r, -1, 1)";
        let u_max = "Clamp((i.max_c - i.x) / i.r, -1, 1)";
        let int_min = format!("({u_min} + Sin(3.14159265 * {u_min}) / 3.14159265)");
        let int_max = format!("({u_max} + Sin(3.14159265 * {u_max}) / 3.14159265)");

        let ew = c.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("i.k * i.m * i.push * ({int_max} - {int_min})")))?;
        ew.SetReferenceParameter(h!("i"), &input)?;
        derived.StartAnimation(h!("ew"), &ew)?;

        let mid = c.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("0.5 * i.k * i.m * i.push * ({int_max} + {int_min})")))?;
        mid.SetReferenceParameter(h!("i"), &input)?;
        derived.StartAnimation(h!("mid"), &mid)?;

        Ok(Lens { input, derived })
    }

    /// Update wave geometry in physical pixels (instant, zero repaint).
    pub fn configure(&self, min_c: f32, max_c: f32, reach: f32, extra: f32, push: f32, lift: f32) -> Result<()> {
        self.input.InsertScalar(h!("min_c"), min_c)?;
        self.input.InsertScalar(h!("max_c"), max_c)?;
        self.input.InsertScalar(h!("r"), reach.max(1.0))?;
        self.input.InsertScalar(h!("m"), extra.max(0.0))?;
        self.input.InsertScalar(h!("push"), push.max(0.0))?;
        self.input.InsertScalar(h!("lift"), lift)
    }

    /// Let `mag` grow, rise and make way. It hangs in `holder`, whose place is where the icon rests.
    pub fn attach_icon(&self, holder: &Visual, mag: &Visual) -> Result<()> {
        let s = format!("(1 + i.k * i.m * {BELL})");
        let scale = self.expr(&format!("Vector3({s}, {s}, 1)"), holder)?;
        mag.StartAnimation(h!("Scale"), &scale)?;
        let place = self.expr(&format!("Vector3({SHIFT}, i.k * i.m * i.lift * {BELL}, 0)"), holder)?;
        mag.StartAnimation(h!("Offset"), &place)
    }
    /// Let something keep its size, but make way like an icon that rests where `holder` is.
    pub fn attach_beside(&self, holder: &Visual, v: &Visual) -> Result<()> {
        v.StartAnimation(h!("Offset.X"), &self.expr(SHIFT, holder)?)
    }
    /// The same for something in the middle of `c`, in pixels of the page.
    pub fn attach_at(&self, v: &Visual, c: f32) -> Result<()> {
        let e = v.Compositor()?.CreateExpressionAnimationWithExpression(&HSTRING::from(SHIFT.replace("(h.Offset.X + h.Size.X * 0.5)", "c")))?;
        e.SetReferenceParameter(h!("i"), &self.input)?;
        e.SetReferenceParameter(h!("d"), &self.derived)?;
        e.SetScalarParameter(h!("c"), c)?;
        v.StartAnimation(h!("Offset.X"), &e)
    }
    fn expr(&self, text: &str, holder: &Visual) -> Result<ExpressionAnimation> {
        let e = holder.Compositor()?.CreateExpressionAnimationWithExpression(&HSTRING::from(text))?;
        e.SetReferenceParameter(h!("i"), &self.input)?;
        if text.contains("d.") {
            e.SetReferenceParameter(h!("d"), &self.derived)?;
        }
        e.SetReferenceParameter(h!("h"), holder)?;
        Ok(e)
    }

    /// Let glass follow the icons: wider by as much as they need, if `grow`, and moved by `by` halves of that.
    pub fn attach_glass(&self, props: &CompositionPropertySet, grow: bool, by: f32) -> Result<()> {
        let c = props.Compositor()?;
        for (name, k) in [(h!("ew"), if grow { 1.0 } else { 0.0 }), (h!("ex"), by * 0.5)] {
            if k == 0.0 {
                let _ = props.StopAnimation(name);
                props.InsertScalar(name, 0.0)?;
                continue;
            }
            let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("d.ew * ({k})")))?;
            e.SetReferenceParameter(h!("d"), &self.derived)?;
            props.StartAnimation(name, &e)?;
        }
        Ok(())
    }
    /// Glass that keeps its place again.
    pub fn detach_glass(props: &CompositionPropertySet) -> Result<()> {
        for name in [h!("ew"), h!("ex")] {
            let _ = props.StopAnimation(name);
            props.InsertScalar(name, 0.0)?;
        }
        Ok(())
    }

    pub fn follow(&self, x: f32) -> Result<()> {
        self.input.InsertScalar(h!("x"), x)
    }

    /// 1 while the pointer is over the bar, 0 otherwise — smooth Apple ease-out curve.
    pub fn strength(&self, k: f32, time: Duration) -> Result<()> {
        let c = self.input.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        let ease = c.CreateCubicBezierEasingFunction(v2(0.22, 1.0), v2(0.36, 1.0))?;
        a.InsertKeyFrameWithEasingFunction(1.0, k, &ease)?;
        a.SetDuration(span(time.max(Duration::from_millis(1))))?;
        self.input.StartAnimation(h!("k"), &a)
    }
}
