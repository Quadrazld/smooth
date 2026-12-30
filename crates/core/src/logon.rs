//! The task that starts the program when its user signs in. Windows starts the programs of its `Run` list one after another, some of
//! them minutes later; a task starts at once.

/// What a task is made of. `user`: the number of the account, for which alone it is.
///
/// What is not said here would be decided by Windows: a task ends after three days, does not start on battery, and gets less of the
/// processor and the disk than other programs, which is what its usual priority of 7 means. 4 is that of any program.
pub fn task(user: &str, exe: &str) -> String {
    let (user, exe) = (plain(user), plain(exe));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Description>Smooth</Description></RegistrationInfo>
<Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
<Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><AllowHardTerminate>false</AllowHardTerminate><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>4</Priority><Enabled>true</Enabled></Settings>
<Actions Context="Author"><Exec><Command>"{exe}"</Command></Exec></Actions>
</Task>"#
    )
}
fn plain(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// So long after signing in it is still the beginning, in seconds.
const EARLY: i64 = 10 * 60;
/// Has somebody just signed in who was not greeted yet? `last` is when the one who was greeted last had signed in.
pub fn greets(signed_in: i64, now: i64, last: i64) -> bool {
    signed_in != last && (0..EARLY).contains(&(now - signed_in))
}

/// A screen that was dark for so long was left, in seconds. It goes dark by itself after a few minutes, also while somebody reads.
const LEFT: i64 = 30 * 60;
/// Has somebody come back? `slept`: the computer was asleep. `dark` is since when nobody could see anything.
pub fn returns(slept: bool, dark: Option<i64>, now: i64) -> bool {
    slept || dark.is_some_and(|d| now - d >= LEFT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_is_for_one_user_and_never_ends_by_itself() {
        let t = task("S-1-5-21-1", r"C:\Users\A & B\smooth.exe");
        assert!(t.contains(r#"<Command>"C:\Users\A &amp; B\smooth.exe"</Command>"#));
        assert_eq!(t.matches("<UserId>S-1-5-21-1</UserId>").count(), 2);
        for must in ["<Priority>4<", "<ExecutionTimeLimit>PT0S<", "LeastPrivilege", "<StopIfGoingOnBatteries>false<", "<DisallowStartIfOnBatteries>false<"] {
            assert!(t.contains(must), "{must}");
        }
    }
    #[test]
    fn one_greeting_for_every_time_somebody_signs_in() {
        let at = 1_800_000_000;
        assert!(greets(at, at + 20, 0) && greets(at, at + 20, at - 86_400));
        assert!(!greets(at, at + 60, at), "it started again");
        assert!(!greets(at, at + 3600, 0), "in the middle of the day");
        assert!(!greets(at, at - 60, 0), "the clock was turned back");
    }
    #[test]
    fn who_comes_back_is_greeted_again() {
        let now = 1_800_000_000;
        assert!(returns(true, None, now) && returns(true, Some(now - 60), now), "it was asleep");
        assert!(returns(false, Some(now - 1800), now));
        assert!(!returns(false, Some(now - 900), now), "only gone for a coffee");
        assert!(!returns(false, None, now));
    }
}
