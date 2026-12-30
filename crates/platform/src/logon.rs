//! The task of Windows that starts a program when this user signs in. It needs no rights that a user does not have.
use windows::core::{Error, Result, BSTR, HSTRING, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::System::Variant::VARIANT;

/// The number of the account this runs for.
fn user() -> Result<String> {
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t)?;
        // Aligned for what is read from it.
        let mut b = [0u64; 32];
        let mut n = 0;
        let r = GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as _), size_of_val(&b) as u32, &mut n);
        let _ = CloseHandle(t);
        r?;
        let mut s = PWSTR::null();
        ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut s)?;
        let text = s.to_string();
        let _ = LocalFree(Some(HLOCAL(s.0 as _)));
        text.map_err(|_| E_FAIL.into())
    }
}
/// The tasks of all users lie side by side, so each has a name of its own.
fn name(user: &str) -> BSTR {
    format!("Smooth {user}").into()
}
/// On a thread of its own: whoever asks may have set up COM in another way, or not at all.
fn ask<T: Send + 'static>(f: impl FnOnce(&ITaskFolder, &str) -> Result<T> + Send + 'static) -> Result<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    crate::util::thread("logon", move || {
        let r = (|| unsafe {
            let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_ALL)?;
            let none = VARIANT::default();
            s.Connect(&none, &none, &none, &none)?;
            f(&s.GetFolder(&"\\".into())?, &user()?)
        })();
        // An error of COM belongs to its thread; the number does not.
        let _ = tx.send(r.map_err(|e| (e.code(), e.message())));
    });
    match rx.recv() {
        Ok(r) => r.map_err(|(c, m)| Error::new(c, m)),
        Err(_) => Err(Error::new(E_FAIL, HSTRING::from("task").to_string())),
    }
}

pub fn on() -> bool {
    ask(|all, user| unsafe { all.GetTask(&name(user))?.Enabled() }).is_ok_and(|e| e.as_bool())
}
pub fn set(exe: &str) -> Result<()> {
    let exe = exe.to_string();
    ask(move |all, user| unsafe {
        let none = VARIANT::default();
        let xml = smooth_core::logon::task(user, &exe);
        all.RegisterTask(&name(user), &xml.as_str().into(), TASK_CREATE_OR_UPDATE.0, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &none).map(drop)
    })
}
/// It is no mistake if there was none.
pub fn remove() -> Result<()> {
    ask(|all, user| unsafe {
        match all.DeleteTask(&name(user), 0) {
            Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(()),
            r => r,
        }
    })
}
