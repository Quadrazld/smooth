//! Looks at a screen now and then, for lights that go with it. Only the colour of the whole leaves this file; the picture is made tiny on
//! the graphics card and is never kept.
use smooth_core::ambient::{shade, Follow, Shade};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use windows::core::{Interface, Result};
use windows::Win32::Foundation::{E_FAIL, HMODULE};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::*;

/// Nothing is looked at once it is gone.
pub struct Eye(Arc<AtomicBool>);
impl Drop for Eye {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Says a colour whenever it is another one, at most once in `every`; `None` if this screen cannot be looked at, and then nothing more.
/// `main`: the main screen, or else the first of the others, if there is one.
pub fn open(main: bool, every: Duration, post: impl Fn(Option<Shade>) + Send + 'static) -> Eye {
    let over = Arc::new(AtomicBool::new(false));
    let eye = Eye(over.clone());
    std::thread::spawn(move || {
        let gone = || over.load(Ordering::Relaxed);
        let (mut follow, mut goal, mut seen, mut failed) = (Follow::default(), None, false, 0);
        while !gone() {
            let Ok(mut screen) = Screen::open(main) else {
                failed += 1;
                // While Windows is locked or asks for a password nobody may look. That passes.
                if !seen && failed > 3 {
                    return post(None);
                }
                std::thread::sleep(Duration::from_secs(2));
                continue;
            };
            while !gone() {
                // Windows wakes us when something has changed, so a screen that stands still costs nothing.
                match screen.look(if follow.rests(goal) { 500 } else { 0 }) {
                    Ok(Some(dots)) => (goal, seen) = (shade(&dots), true),
                    Ok(None) => {}
                    Err(_) => break,
                }
                if let Some(s) = goal.and_then(|g| follow.step(g)) {
                    post(Some(s));
                }
                std::thread::sleep(every);
            }
        }
    });
    eye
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
        let eye = open(true, Duration::from_millis(150), move |s| _ = tx.send(s));
        let first = rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        println!("{first:?} {:?}", first.bytes());
        let until = std::time::Instant::now() + Duration::from_secs(12);
        let mut last = first;
        let told = std::iter::from_fn(|| rx.recv_timeout(until.saturating_duration_since(std::time::Instant::now())).ok()).flatten().inspect(|s| last = *s).count();
        println!("{told} more in 12 s, the last {last:?}");
        drop(eye);
        while rx.recv_timeout(Duration::from_secs(2)).is_ok() {}
    }
}
