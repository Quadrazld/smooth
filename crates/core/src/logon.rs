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
}
