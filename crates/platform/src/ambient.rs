//! Looks at a screen now and then, for lights that go with it. Only the colour of the whole leaves this file; the picture is made tiny on
//! the graphics card and is never kept.
use crate::hue::{NoStream, Stream};
use smooth_core::ambient::{shade, Follow, Shade};
use smooth_core::config::Pace;
use smooth_core::govee::ROWS;
use smooth_core::hue::{Lan, Secret};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::core::{Interface, Result};
use windows::Win32::Foundation::{E_FAIL, HMODULE};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::*;

/// Nothing is looked at once it is gone.
pub struct Eye {
    over: Arc<AtomicBool>,
    tops: Tops,
    thread: Option<JoinHandle<()>>,
}
/// How bright each light may become, by its id.
type Tops = Arc<Mutex<HashMap<String, f32>>>;
impl Eye {
    pub fn top(&self, light: &str, v: f32) {
        if let Some(t) = self.tops.lock().unwrap().get_mut(light) {
            *t = v;
        }
    }
    /// Until the lights have been let go.
    pub fn finish(mut self) {
        self.over.store(true, Ordering::Relaxed);
        let _ = self.thread.take().map(JoinHandle::join);
    }
}
impl Drop for Eye {
    fn drop(&mut self) {
        self.over.store(true, Ordering::Relaxed);
    }
}
/// The colours of a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Shades {
    pub whole: Shade,
    /// Left and right, and each of them from top to bottom.
    pub sides: [Shade; 2],
    pub rows: [[Shade; ROWS]; 2],
}
#[derive(Clone, Debug, PartialEq)]
pub enum Seen {
    /// For lights that somebody else tells.
    Shade(Box<Shades>),
    /// These lights of Hue are told from here, or why none is.
    Quick(std::result::Result<Vec<String>, NoStream>),
    /// This screen cannot be looked at.
    Blind,
    /// The lights belong to nobody any more. Always the last.
    Over,
}
/// Lights of Hue that would go the quick way.
pub struct Quick {
    pub at: Lan,
    pub secret: Secret,
    pub lights: HashMap<String, f32>,
}

/// The bridge gives its lights 25 colours a second, and wants to be told twice as often, as packets get lost. The others are told ten
/// times, and take from that what they can.
const QUICK: Duration = Duration::from_millis(20);
const OTHERS: Duration = Duration::from_millis(100);
/// Lights of Govee that take many colours in one packet, if somebody wants it quick.
const CLOSE: Duration = Duration::from_millis(40);

/// `main`: the main screen, or else the first of the others, if there is one. `close`: some of the others can take more than most.
pub fn open(main: bool, pace: Pace, close: bool, quick: Option<Quick>, post: impl Fn(Seen) + Send + 'static) -> Eye {
    let over = Arc::new(AtomicBool::new(false));
    let tops: Tops = Arc::new(Mutex::new(quick.as_ref().map(|q| q.lights.clone()).unwrap_or_default()));
    let (o, t) = (over.clone(), tops.clone());
    let thread = std::thread::spawn(move || {
        let mut stream = quick.and_then(|q| {
            let wanted: Vec<String> = q.lights.keys().cloned().collect();
            let s = Stream::open(q.at, &q.secret, &wanted);
            let there = |s: &Stream| wanted.iter().filter(|w| s.area.channels.iter().any(|c| c.lights.contains(w))).cloned().collect();
            post(Seen::Quick(s.as_ref().map(there).map_err(|e| *e)));
            s.ok()
        });
        watch((main, pace, close && pace == Pace::Quick), &o, &t, stream.as_mut(), &post);
        drop(stream);
        post(Seen::Over);
    });
    Eye { over, tops, thread: Some(thread) }
}
fn watch((main, pace, close): (bool, Pace, bool), over: &AtomicBool, tops: &Tops, mut stream: Option<&mut Stream>, post: &impl Fn(Seen)) {
    let gone = || over.load(Ordering::Relaxed);
    let places: Vec<(u8, f32, Vec<String>)> = stream.iter().flat_map(|s| &s.area.channels).map(|c| (c.id, c.x, c.lights.clone())).collect();
    let others = if close { CLOSE } else { OTHERS };
    let every = if stream.is_some() { QUICK } else { others };
    let mut turn = Instant::now();
    // In the order of `Shades`, then each place.
    type Part = (Option<f32>, Option<(f32, f32)>);
    let row = |n: usize| (n as f32 / ROWS as f32, (n + 1) as f32 / ROWS as f32);
    let rows = [-1.0, 1.0].into_iter().flat_map(|x| (0..ROWS).map(move |n| (Some(x), Some(row(n)))));
    let parts = [(None, None), (Some(-1.0), None), (Some(1.0), None)].into_iter().chain(rows).chain(places.iter().map(|p| (Some(p.1), None)));
    let mut all: Vec<(Part, Follow, Option<Shade>)> = parts.map(|p| (p, Follow::new(pace), None)).collect();
    const SHADES: usize = 3 + 2 * ROWS;
    let (mut seen, mut failed, mut told, mut last) = (false, 0, Instant::now(), Instant::now());
    while !gone() {
        let Ok(mut screen) = Screen::open(main) else {
            failed += 1;
            // While Windows is locked or asks for a password nobody may look. That passes.
            if !seen && failed > 3 {
                return post(Seen::Blind);
            }
            std::thread::sleep(Duration::from_secs(1));
            continue;
        };
        while !gone() {
            // Windows wakes us when something has changed, so a screen that stands still costs next to nothing.
            let rests = all.iter().all(|(_, f, goal)| f.rests(*goal));
            match screen.look(if rests { 250 } else { 0 }) {
                Ok(Some(dots)) => {
                    seen = true;
                    all.iter_mut().for_each(|((x, rows), _, goal)| *goal = shade(&dots, screen.width, *x, *rows));
                }
                Ok(None) => {}
                Err(_) => break,
            }
            let now = Instant::now();
            // What is new after a rest is no older than one turn.
            let after = now.duration_since(std::mem::replace(&mut last, now)).min(Duration::from_millis(120));
            for (_, f, goal) in all.iter_mut().skip(SHADES) {
                goal.and_then(|g| f.step(g, after));
            }
            if let Some(s) = &mut stream {
                let tops = tops.lock().unwrap();
                let top = |lights: &[String]| lights.iter().find_map(|l| tops.get(l)).copied();
                let colours: Vec<_> = places.iter().zip(&all[SHADES..]).filter_map(|(p, a)| Some((p.0, a.1.now()?.dimmed(top(&p.2)?)))).collect();
                drop(tops);
                if !colours.is_empty() {
                    s.show(&colours);
                }
            }
            if now.duration_since(told) + every / 2 >= others {
                let after = now.duration_since(told).min(Duration::from_millis(200));
                let new = all[..SHADES].iter_mut().filter_map(|(_, f, goal)| f.step((*goal)?, after)).count() > 0;
                // All of them come out of one picture, so there is none or all.
                if let Some(first) = all[0].1.now().filter(|_| new) {
                    let of = |n: usize| all[n].1.now().unwrap_or(first);
                    let rows = [3, 3 + ROWS].map(|from| std::array::from_fn(|n| of(from + n)));
                    post(Seen::Shade(Box::new(Shades { whole: first, sides: [of(1), of(2)], rows })));
                }
                told = now;
            }
            // What the work has taken is no part of the pause.
            turn = (turn + every).max(Instant::now());
            std::thread::sleep(turn.saturating_duration_since(Instant::now()));
        }
    }
}

struct Screen {
    context: ID3D11DeviceContext,
    copy: IDXGIOutputDuplication,
    /// The picture in all its sizes, each half of the one before, and which of them is small enough.
    sizes: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    small: u32,
    /// That one, where the processor can read it.
    out: ID3D11Texture2D,
    width: usize,
    height: usize,
}
impl Screen {
    fn open(main: bool) -> Result<Screen> {
        unsafe {
            let f: IDXGIFactory1 = CreateDXGIFactory1()?;
            let cards = (0..).map_while(|n| f.EnumAdapters1(n).ok());
            let all: Vec<(IDXGIAdapter1, IDXGIOutput, bool)> = cards
                .flat_map(|a| (0..).map_while(move |n| Some((a.clone(), a.EnumOutputs(n).ok()?))))
                .filter_map(|(a, o)| {
                    let d = o.GetDesc().ok()?;
                    let r = d.DesktopCoordinates;
                    d.AttachedToDesktop.as_bool().then_some((a, o, r.left == 0 && r.top == 0))
                })
                .collect();
            let (card, screen, _) = all.iter().find(|s| s.2 == main).or(all.first()).ok_or(E_FAIL)?;
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(card, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context))?;
            let (device, context): (ID3D11Device, ID3D11DeviceContext) = (device.ok_or(E_FAIL)?, context.ok_or(E_FAIL)?);
            let copy = screen.cast::<IDXGIOutput1>()?.DuplicateOutput(&device)?;
            let how = copy.GetDesc().ModeDesc;
            // A screen that stands on its side is copied lying.
            let (w, h) = (how.Width.max(1), how.Height.max(1));
            let texture = |w, h, levels, format: DXGI_FORMAT, usage, bind: u32, cpu: u32, misc: u32| -> Result<ID3D11Texture2D> {
                let d = D3D11_TEXTURE2D_DESC {
                    Width: w,
                    Height: h,
                    MipLevels: levels,
                    ArraySize: 1,
                    Format: format,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: usage,
                    BindFlags: bind,
                    CPUAccessFlags: cpu,
                    MiscFlags: misc,
                };
                let mut t = None;
                device.CreateTexture2D(&d, None, Some(&mut t))?;
                t.ok_or(E_FAIL.into())
            };
            let bind = (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32;
            // Always four bytes a dot, also on a screen with HDR.
            let sizes = texture(w, h, 0, how.Format, D3D11_USAGE_DEFAULT, bind, 0, D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32)?;
            let mut view = None;
            device.CreateShaderResourceView(&sizes, None, Some(&mut view))?;
            let small = (0..).find(|n| w.max(h) >> n <= 64).unwrap_or(0);
            let (width, height) = ((w >> small).max(1), (h >> small).max(1));
            let out = texture(width, height, 1, how.Format, D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32, 0)?;
            Ok(Screen { context, copy, sizes, view: view.ok_or(E_FAIL)?, small, out, width: width as usize, height: height as usize })
        }
    }
    /// `None` if nothing has changed for so many milliseconds.
    fn look(&mut self, wait: u32) -> Result<Option<Vec<u8>>> {
        unsafe {
            let (mut about, mut frame) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
            match self.copy.AcquireNextFrame(wait, &mut about, &mut frame) {
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(None),
                done => done?,
            }
            // Often it is only the pointer that has moved, and what comes first of all can be empty.
            let new = about.LastPresentTime != 0;
            if let (true, Some(f)) = (new, frame) {
                let whole: ID3D11Texture2D = f.cast()?;
                self.context.CopySubresourceRegion(&self.sizes, 0, 0, 0, 0, &whole, 0, None);
            }
            self.copy.ReleaseFrame()?;
            if !new {
                return Ok(None);
            }
            self.context.GenerateMips(&self.view);
            self.context.CopySubresourceRegion(&self.out, 0, 0, 0, 0, &self.sizes, self.small, None);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.context.Map(&self.out, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let mut dots = Vec::with_capacity(self.width * self.height * 4);
            for y in 0..self.height {
                // SAFETY: it is mapped with `height` rows, `RowPitch` apart, of `width` dots of four bytes.
                dots.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), self.width * 4));
            }
            self.context.Unmap(&self.out, 0);
            Ok(Some(dots))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Needs a screen that nobody has locked.
    #[test]
    #[ignore]
    fn the_screen_has_a_colour() {
        let (tx, rx) = std::sync::mpsc::channel();
        let eye = open(true, Pace::Quick, true, None, move |s| _ = tx.send(s));
        println!("{:?}", rx.recv_timeout(Duration::from_secs(5)).unwrap());
        let until = Instant::now() + Duration::from_secs(12);
        let told = std::iter::from_fn(|| rx.recv_timeout(until.saturating_duration_since(Instant::now())).ok())
            .inspect(|s| {
                let Seen::Shade(s) = s else { panic!("{s:?}") };
                println!("{} {:?}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis(), s.whole.bytes());
            })
            .count();
        println!("{told} more in 12 s");
        eye.finish();
        assert_eq!(rx.iter().last(), Some(Seen::Over));
    }
}
