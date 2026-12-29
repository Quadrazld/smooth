//! The tabs of a browser, by what it tells screen readers. Asked only when somebody wants to go to one.
use crate::util::hwnd;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;

/// A browser that takes longer, or has more to it than that, keeps the tab it shows.
const PATIENCE: Duration = Duration::from_millis(1500);
const MOST: usize = 800;

/// Goes to one of the tabs in these windows, whichever `pick` chooses by their names. Says in which window it is.
/// Takes a while: not for the thread of the interface, and only for one from `util::thread`.
pub fn show(windows: &[isize], pick: impl FnOnce(&[String]) -> Option<usize>) -> Option<isize> {
    let (window, tab) = one(windows, pick)?;
    unsafe { tab.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).and_then(|p| p.Select()) }.ok()?;
    Some(window)
}
/// The same without going there.
pub fn find(windows: &[isize], pick: impl FnOnce(&[String]) -> Option<usize>) -> Option<isize> {
    Some(one(windows, pick)?.0)
}
fn one(windows: &[isize], pick: impl FnOnce(&[String]) -> Option<usize>) -> Option<(isize, IUIAutomationElement)> {
    let mut all = unsafe { list(windows) }.ok()?;
    let names: Vec<String> = all.iter().map(|t| t.1.clone()).collect();
    let (window, _, tab) = all.swap_remove(pick(&names)?);
    Some((window, tab))
}

unsafe fn list(windows: &[isize]) -> Result<Vec<(isize, String, IUIAutomationElement)>> {
    let uia: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
    // One that hangs must not keep the thread for good.
    if let Ok(u) = uia.cast::<IUIAutomation2>() {
        u.SetConnectionTimeout(PATIENCE.as_millis() as u32)?;
        u.SetTransactionTimeout(PATIENCE.as_millis() as u32)?;
    }
    let (every, know) = (uia.CreateTrueCondition()?, uia.CreateCacheRequest()?);
    know.AddProperty(UIA_NamePropertyId)?;
    know.AddProperty(UIA_ControlTypePropertyId)?;
    let (mut out, mut seen, since) = (vec![], 0, Instant::now());
    for w in windows {
        let Ok(top) = uia.ElementFromHandle(hwnd(*w)) else { continue };
        let mut next = std::collections::VecDeque::from([top]);
        while let Some(e) = next.pop_front() {
            if since.elapsed() > PATIENCE || seen > MOST {
                // Among half of them the only one that fits may be the wrong one.
                return Err(Error::empty());
            }
            let Ok(children) = e.FindAllBuildCache(TreeScope_Children, &every, &know) else { continue };
            for i in 0..children.Length()? {
                let c = children.GetElement(i)?;
                seen += 1;
                match c.CachedControlType()? {
                    t if t == UIA_TabItemControlTypeId => out.push((*w, c.CachedName()?.to_string(), c)),
                    // The page itself, which may be endless.
                    t if t == UIA_DocumentControlTypeId => {}
                    _ => next.push_back(c),
                }
            }
        }
    }
    Ok(out)
}
