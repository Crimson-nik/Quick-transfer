//! Zero-dependency, zero-`unsafe` ref-counted keep-awake guard for active transfers.
//!
//! Spawns no child process when idle; only acquires an OS sleep-inhibit hold while at
//! least one transfer is actively running and `keep_awake` is enabled in Settings.

use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

#[derive(Debug, Default)]
struct Inner {
    active_count: usize,
    child: Option<Child>,
}

#[derive(Debug, Default)]
pub struct KeepAwakeManager {
    inner: Mutex<Inner>,
}

impl KeepAwakeManager {
    pub fn acquire(&self, enabled: bool) -> KeepAwakeGuard<'_> {
        let mut active = false;
        if enabled {
            if let Ok(mut guard) = self.inner.lock() {
                guard.active_count += 1;
                active = true;
                if guard.child.is_none() {
                    guard.child = spawn_inhibitor();
                }
            }
        }
        KeepAwakeGuard { mgr: self, active }
    }

    pub fn force_release(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(mut child) = guard.child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    fn release_one(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.active_count = guard.active_count.saturating_sub(1);
            if guard.active_count == 0 {
                if let Some(mut child) = guard.child.take() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
        }
    }
}

impl Drop for KeepAwakeManager {
    fn drop(&mut self) {
        self.force_release();
    }
}

pub struct KeepAwakeGuard<'a> {
    mgr: &'a KeepAwakeManager,
    active: bool,
}

impl Drop for KeepAwakeGuard<'_> {
    fn drop(&mut self) {
        if self.active {
            self.mgr.release_one();
        }
    }
}

fn spawn_inhibitor() -> Option<Child> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new("powershell")
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                "Add-Type -MemberDefinition '[DllImport(\"kernel32.dll\")] public static extern uint SetThreadExecutionState(uint f);' -Name P -Namespace Q; [void][Q.P]::SetThreadExecutionState(0x80000001); while ($true) { Start-Sleep -Seconds 30 }",
            ])
            .spawn()
            .ok()
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("caffeinate")
            .args(["-i"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("systemd-inhibit")
            .args([
                "--what=sleep",
                "--who=QuickTransfer",
                "--why=Active file transfer",
                "sleep",
                "86400",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()
    }
}
