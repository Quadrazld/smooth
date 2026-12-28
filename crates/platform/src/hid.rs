//! Asking a USB device something and hearing its answer. Only devices named by the caller are opened, and only for one question.
use crate::Post;
use smooth_core::battery::{Event, *};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;
use windows::Win32::UI::Input::*;

/// A piece of a device that is there now, by its path.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    path: String,
}
/// The pieces of one product. `part` is what the path says of the interface, such as `mi_03`; nothing is opened to find out.
pub fn find(vendor: u16, product: u16, part: &str) -> Vec<Place> {
    let start = format!("vid_{vendor:04x}&pid_{product:04x}");
    all().into_iter().filter(|p| ours(p, &start, part)).map(|path| Place { path }).collect()
}
fn ours(path: &str, start: &str, part: &str) -> bool {
    // `\\?\hid#vid_1038&pid_227e&mi_03#8&33709e2c&0&0000#{…}`
    let p = path.to_lowercase();
    p.split('#').nth(1).and_then(|p| p.strip_prefix(start)).is_some_and(|rest| if part.is_empty() { rest.is_empty() } else { rest.strip_prefix('&').is_some_and(|r| r == part) })
}
fn all() -> Vec<String> {
    unsafe {
        let mut n = 0;
        if CM_Get_Device_Interface_List_SizeW(&mut n, &GUID_DEVINTERFACE_HID, None, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS || n == 0 {
            return vec![];
        }
        let mut b = vec![0u16; n as usize];
        if CM_Get_Device_Interface_ListW(&GUID_DEVINTERFACE_HID, None, &mut b, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return vec![];
        }
        b.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
    }
}

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Open for the length of a conversation.
pub struct Talk {
    device: Owned,
    event: Owned,
    /// Longest report in and out, with its number.
    pub input: usize,
    pub output: usize,
    /// Page and number of its use.
    pub usage: (u16, u16),
}
impl Talk {
    pub fn open(p: &Place) -> Result<Talk> {
        Talk::with(p, GENERIC_READ | GENERIC_WRITE)
    }
    fn with(p: &Place, access: GENERIC_ACCESS_RIGHTS) -> Result<Talk> {
        unsafe {
            let path = HSTRING::from(&p.path);
            // Others, such as the maker's own program, keep it open as well.
            let device = Owned(CreateFileW(&path, access.0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None)?);
            let event = Owned(CreateEventW(None, true, false, None)?);
            let mut data = PHIDP_PREPARSED_DATA::default();
            if !HidD_GetPreparsedData(device.0, &mut data) {
                return Err(Error::from_thread());
            }
            let mut c = HIDP_CAPS::default();
            let ok = HidP_GetCaps(data, &mut c) == HIDP_STATUS_SUCCESS;
            HidD_FreePreparsedData(data);
            if !ok {
                return Err(E_FAIL.into());
            }
            Ok(Talk { device, event, input: c.InputReportByteLength as usize, output: c.OutputReportByteLength as usize, usage: (c.UsagePage, c.Usage) })
        }
    }
    /// Finish an operation that was started, or call it off.
    unsafe fn wait(&self, o: &OVERLAPPED, until: Instant) -> Option<usize> {
        unsafe {
            let ms = until.saturating_duration_since(Instant::now()).as_millis() as u32;
            if WaitForSingleObject(self.event.0, ms) != WAIT_OBJECT_0 {
                let _ = CancelIoEx(self.device.0, Some(o));
            }
            // Whatever happened, the buffer is ours again only when this returns.
            let mut n = 0;
            GetOverlappedResult(self.device.0, o, &mut n, true).ok()?;
            Some(n as usize)
        }
    }
    fn begun(r: Result<()>) -> bool {
        r.is_ok() || r.is_err_and(|e| e.code() == ERROR_IO_PENDING.to_hresult())
    }
    /// Send a report, filled up with zeros, and wait for the one that answers it. Reports carry their number in front, also if it is 0.
    /// What others have asked is answered here too, so `mine` has to look closely.
    pub fn ask(&self, report: &[u8], mine: impl Fn(&[u8]) -> bool, patience: Duration) -> Option<Vec<u8>> {
        if report.len() > self.output || self.input == 0 {
            return None;
        }
        let until = Instant::now() + patience;
        let mut out = report.to_vec();
        out.resize(self.output, 0);
        // Windows keeps what arrives between two reads, from the moment of opening.
        unsafe {
            let mut o = OVERLAPPED { hEvent: self.event.0, ..Default::default() };
            let _ = ResetEvent(self.event.0);
            if !Self::begun(WriteFile(self.device.0, Some(&out), None, Some(&mut o))) || self.wait(&o, until)? != out.len() {
                return None;
            }
        }
        while Instant::now() < until {
            let mut b = vec![0u8; self.input];
            let n = unsafe {
                let mut o = OVERLAPPED { hEvent: self.event.0, ..Default::default() };
                let _ = ResetEvent(self.event.0);
                if !Self::begun(ReadFile(self.device.0, Some(&mut b), None, Some(&mut o))) {
                    return None;
                }
                self.wait(&o, until)?
            };
            b.truncate(n);
            if mine(&b) {
                return Some(b);
            }
        }
        None
    }
}

// Of the devices that have their own receiver, those whose language is known. They are only asked, nothing is ever set.

// One that has to wake up first takes about 0.7 s.
const SOON: Duration = Duration::from_millis(1000);

/// The piece of a SteelSeries device that takes questions. It is on the third interface in all that are known here; which one that
/// is may still differ, so its use decides, and nothing is sent to another.
fn steelseries(product: u16) -> Option<Option<Talk>> {
    let start = format!("vid_{STEELSERIES:04x}&pid_{product:04x}");
    let mut all = all_of(&start);
    all.sort_by_key(|p| !p.to_lowercase().contains("&mi_03"));
    let there = !all.is_empty();
    there.then(|| all.into_iter().filter_map(|path| Talk::open(&Place { path }).ok()).find(|t| t.usage == (0xffc0, 1)))
}
fn of_product(path: &str, start: &str) -> bool {
    path.to_lowercase().split('#').nth(1).and_then(|p| p.strip_prefix(start)).is_some_and(|rest| rest.is_empty() || rest.starts_with('&'))
}

type Read<T> = fn(&[u8]) -> Option<T>;
type Headset = (u16, &'static str, &'static str, Read<Power>, Read<bool>);
/// Number, id and name of the headsets, and how to read their battery and their microphone. That a Nova 4 says something of the latter
/// in its answer nobody has written, so of that only its button counts.
const HEADSETS: [Headset; 2] = [(NOVA_7_GEN_2, "nova-7-gen-2", "Arctis Nova 7 Gen 2", nova, nova_muted), (NOVA_4, "nova-4", "Arctis Nova 4", nova_4, |_| None)];

/// The batteries of the headsets whose receivers are there.
pub fn headsets() -> Vec<Reading> {
    let one = |(product, id, name, read, muted): Headset| {
        let answer = steelseries(product)?.map(|t| t.ask(&NOVA_ASK, nova_answers, SOON));
        let heard = match &answer {
            Some(Some(r)) => read(r).map_or(Heard::Nothing, Heard::Power),
            Some(None) => Heard::Silence,
            None => Heard::Nothing,
        };
        let muted = answer.flatten().and_then(|r| muted(&r));
        Some(Reading { id: id.into(), name: name.into(), kind: Kind::Headset, heard, muted })
    };
    HEADSETS.into_iter().filter_map(one).collect()
}

/// Hears what the receivers of the headsets say by themselves, as long as somebody holds it. It sleeps until they do; nothing is sent.
pub struct Ears {
    stop: Arc<Owned>,
    over: Arc<AtomicBool>,
}
// SAFETY: an event may be set and closed from any thread.
unsafe impl Send for Owned {}
unsafe impl Sync for Owned {}
impl Ears {
    pub fn open(post: Post<(String, Event)>) -> Option<Ears> {
        let stop = Arc::new(Owned(unsafe { CreateEventW(None, true, false, None) }.ok()?));
        let over = Arc::new(AtomicBool::new(false));
        let (s, o) = (stop.clone(), over.clone());
        crate::util::thread("headsets", move || {
            let mut all = vec![];
            for (product, id, ..) in HEADSETS {
                let start = format!("vid_{STEELSERIES:04x}&pid_{product:04x}");
                let here = all_of(&start).into_iter().filter_map(|path| Talk::with(&Place { path }, GENERIC_READ).ok());
                all.extend(here.filter(|t| t.usage == (0xff00, 1) && t.input > 0).map(|t| (id, t)));
            }
            hear(&all, &s, &post);
            o.store(true, Relaxed);
        });
        Some(Ears { stop, over })
    }
    /// There was nobody to hear, or they were unplugged.
    pub fn over(&self) -> bool {
        self.over.load(Relaxed)
    }
}
impl Drop for Ears {
    fn drop(&mut self) {
        unsafe {
            let _ = SetEvent(self.stop.0);
        }
    }
}
fn all_of(start: &str) -> Vec<String> {
    all().into_iter().filter(|p| of_product(p, start)).collect()
}
/// Until we are told to stop, or one of them is gone: then whoever is left is opened again.
fn hear(all: &[(&str, Talk)], stop: &Owned, post: &Post<(String, Event)>) {
    if all.is_empty() {
        return;
    }
    let mut reads: Vec<(Vec<u8>, OVERLAPPED)> = all.iter().map(|(_, t)| (vec![0u8; t.input], OVERLAPPED { hEvent: t.event.0, ..Default::default() })).collect();
    let events: Vec<HANDLE> = std::iter::once(stop.0).chain(all.iter().map(|t| t.1.event.0)).collect();
    unsafe {
        let begin = |t: &Talk, r: &mut (Vec<u8>, OVERLAPPED)| {
            let _ = ResetEvent(t.event.0);
            Talk::begun(ReadFile(t.device.0, Some(&mut r.0), None, Some(&mut r.1)))
        };
        // Those before the first that failed have to be waited for in the end.
        let mut begun: Vec<bool> = all.iter().zip(&mut reads).map(|(t, r)| begin(&t.1, r)).collect();
        while begun.iter().all(|b| *b) {
            let n = WaitForMultipleObjects(&events, false, INFINITE).0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
            let Some((id, t)) = n.checked_sub(1).and_then(|n| all.get(n)) else { break };
            let (n, mut len) = (n - 1, 0);
            begun[n] = false;
            if GetOverlappedResult(t.device.0, &reads[n].1, &mut len, false).is_err() {
                break;
            }
            if let Some(e) = nova_event(&reads[n].0[..(len as usize).min(t.input)]) {
                post((id.to_string(), e));
            }
            begun[n] = begin(t, &mut reads[n]);
        }
        for (((_, t), r), _) in all.iter().zip(&reads).zip(&begun).filter(|x| *x.1) {
            let _ = CancelIoEx(t.device.0, Some(&r.1));
            // The buffer is ours again only when this returns.
            let _ = GetOverlappedResult(t.device.0, &r.1, &mut 0, true);
        }
    }
}
/// The batteries of the mice whose receivers are there. A question wakes them, so with `ask` off they are left in peace and count as silent.
pub fn mice(ask: bool) -> Vec<Reading> {
    g_pro(ask).into_iter().chain(rival_3(ask)).collect()
}
fn rival_3(ask: bool) -> Option<Reading> {
    let start = format!("vid_{STEELSERIES:04x}&pid_{RIVAL_3_GEN_2:04x}");
    if !all().iter().any(|p| of_product(p, &start)) {
        return None;
    }
    let heard = match ask.then(|| steelseries(RIVAL_3_GEN_2)).flatten() {
        Some(Some(t)) => ask_rival(|| t.ask(&RIVAL_ASK, |r| rival(r).is_some(), SOON)),
        Some(None) => Heard::Nothing,
        None => Heard::Silence,
    };
    Some(Reading { id: "rival-3-gen-2".into(), name: "Rival 3 Wireless".into(), kind: Kind::Mouse, heard, muted: None })
}
/// An answer that does not name its question counts only if a second one says the same.
fn ask_rival(once: impl Fn() -> Option<Vec<u8>>) -> Heard {
    let look = || once().and_then(|r| rival(&r));
    match look() {
        None => Heard::Silence,
        Some((p, true)) => Heard::Power(p),
        Some((p, false)) => match look() {
            Some((again, _)) if again == p => Heard::Power(p),
            Some(_) => Heard::Nothing,
            None => Heard::Silence,
        },
    }
}
/// `None` without its receiver.
fn g_pro(ask: bool) -> Option<Reading> {
    const PART: &str = "mi_02&col02";
    let (cable, receiver) = (find(LOGITECH, G_PRO_CABLE, PART), find(LOGITECH, G_PRO_RECEIVER, PART));
    let place = cable.first().or(receiver.first())?;
    // The maker's program knows the percentage, also while it is charged, and the mouse can go on sleeping.
    let heard = if let Some(p) = crate::ghub::battery(&[G_PRO_AIR, G_PRO_CABLE]) {
        Heard::Power(p)
    } else if !cable.is_empty() {
        // On its cable it does not sleep.
        ask_mouse(place, ITSELF)
    } else if ask {
        ask_mouse(place, FIRST)
    } else {
        Heard::Silence
    };
    Some(Reading { id: "g-pro-wireless".into(), name: "G PRO Wireless".into(), kind: Kind::Mouse, heard, muted: None })
}
fn ask_mouse(p: &Place, device: u8) -> Heard {
    let Some(t) = Talk::open(p).ok().filter(|t| t.usage == (0xff00, 2)) else { return Heard::Nothing };
    for f in Feature::ALL {
        let ask = f.find(device);
        // The receiver drops a question that comes while another program asks, so there is a second try.
        // Silence after that means it is asleep: it would not answer the other questions either.
        let once = || t.ask(&ask, |r| hidpp_answers(&ask, r), SOON);
        let Some(r) = once().or_else(once) else { return Heard::Silence };
        if let Some(at) = hidpp_place(&ask, &r) {
            let ask = f.ask(device, at);
            return match t.ask(&ask, |r| hidpp_answers(&ask, r), SOON) {
                Some(r) => f.read(&r).map_or(Heard::Nothing, Heard::Power),
                None => Heard::Silence,
            };
        }
    }
    Heard::Nothing
}

/// Let a window of this program hear of every move of a mouse as `WM_INPUT`, or stop that. Nothing is sent to the mouse for it.
pub fn listen(window: isize, on: bool) {
    let (flags, target) = if on { (RIDEV_INPUTSINK, HWND(window as _)) } else { (RIDEV_REMOVE, HWND::default()) };
    // Page and number of all mice.
    let mice = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: flags, hwndTarget: target };
    unsafe {
        let _ = RegisterRawInputDevices(&[mice], size_of::<RAWINPUTDEVICE>() as u32);
    }
}
/// Does this `WM_INPUT` come from the mouse whose battery we know how to ask for? Then it is awake.
pub fn stirred(input: isize) -> bool {
    unsafe {
        let mut h = RAWINPUTHEADER::default();
        let head = size_of::<RAWINPUTHEADER>() as u32;
        let mut n = head;
        if GetRawInputData(HRAWINPUT(input as _), RID_HEADER, Some((&raw mut h).cast()), &mut n, head) != head || h.hDevice.is_invalid() {
            return false;
        }
        let mut name = [0u16; 300];
        let mut n = name.len() as u32;
        let got = GetRawInputDeviceInfoW(Some(h.hDevice), RIDI_DEVICENAME, Some(name.as_mut_ptr().cast()), &mut n);
        got != u32::MAX && of_mouse(&String::from_utf16_lossy(&name[..(got as usize).min(name.len())]))
    }
}
fn of_mouse(path: &str) -> bool {
    let path = path.to_lowercase();
    [(LOGITECH, G_PRO_RECEIVER), (STEELSERIES, RIVAL_3_GEN_2)].iter().any(|(v, p)| path.contains(&format!("vid_{v:04x}&pid_{p:04x}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_named_piece_is_ours() {
        let head = r"\\?\HID#VID_1038&PID_227E&MI_03#8&33709e2c&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert!(ours(head, "vid_1038&pid_227e", "mi_03"));
        assert!(!ours(head, "vid_1038&pid_227e", "mi_0") && !ours(head, "vid_1038&pid_227e", "") && !ours(head, "vid_1038&pid_227", "mi_03"));
        let mouse = r"\\?\hid#vid_046d&pid_c539&mi_02&col02#8&235dfeeb&0&0001#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert!(ours(mouse, "vid_046d&pid_c539", "mi_02&col02") && !ours(mouse, "vid_046d&pid_c539", "mi_02"));
        assert!(!ours("", "vid_046d&pid_c539", ""));
    }
    #[test]
    fn only_its_own_moves_wake_the_question() {
        assert!(of_mouse(r"\\?\HID#VID_046D&PID_C539&MI_01&Col01#8&1cda8a3&0&0000#{378de44c-56ef-11d1-bc8c-00a0c91405dd}"));
        assert!(of_mouse(r"\\?\HID#VID_1038&PID_1872&MI_00#8&1&0&0000#{378de44c-56ef-11d1-bc8c-00a0c91405dd}"));
        assert!(!of_mouse(r"\\?\HID#VID_1038&PID_1622&MI_00#8&1&0&0000#{378de44c-56ef-11d1-bc8c-00a0c91405dd}"));
        // The one the maker's program makes up, and none.
        assert!(!of_mouse(r"\\?\HID#VID_046D&PID_C232#2&1#{378de44c-56ef-11d1-bc8c-00a0c91405dd}") && !of_mouse(""));
    }
    #[test]
    fn every_piece_of_one_product_and_none_of_another() {
        let is = |p: &str| of_product(p, "vid_1038&pid_12f2");
        assert!(is(r"\\?\HID#VID_1038&PID_12F2&MI_03#8&1&0&0000#{x}") && is(r"\\?\hid#vid_1038&pid_12f2&mi_05&col02#8#{x}") && is(r"\\?\hid#vid_1038&pid_12f2#8#{x}"));
        assert!(!is(r"\\?\HID#VID_1038&PID_12F20#8#{x}") && !is(r"\\?\HID#VID_1038&PID_1622&MI_00#8&pid_12f2#{x}") && !is(""));
    }
    #[test]
    fn an_answer_that_does_not_name_its_question_is_checked() {
        let ask = |all: &[&[u8]]| {
            let left = std::cell::RefCell::new(all.iter().map(|r| r.to_vec()).collect::<std::collections::VecDeque<_>>());
            ask_rival(|| left.borrow_mut().pop_front())
        };
        let full = |percent| Heard::Power(Power { percent, exact: true, charging: false });
        assert_eq!(ask(&[&[0, 0xaa, 80, 0, 0]]), full(80));
        assert_eq!(ask(&[&[0, 80, 0, 0], &[0, 80, 0, 0]]), full(80));
        assert_eq!([ask(&[&[0, 80, 0, 0], &[0, 12, 0, 0]]), ask(&[&[0, 80, 0, 0]]), ask(&[])], [Heard::Nothing, Heard::Silence, Heard::Silence]);
    }
}
