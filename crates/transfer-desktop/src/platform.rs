//! Cross-platform OS integration helpers (Windows & Linux) for QuickTransfer Desktop.

use std::path::Path;

/// Opens a file, folder, or URL with the OS default handler.
pub fn open_target(target: &str) -> Result<(), String> {
    open::that(target).map_err(|e| format!("Could not open '{target}': {e}"))
}

/// Reveals a file inside Windows Explorer (`/select`) or opens its parent folder on Linux.
pub fn show_in_folder(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn()
            .map_err(|e| format!("Failed to open Explorer: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let dir = path.parent().unwrap_or(path);
        open::that(dir).map_err(|e| format!("Failed to open folder: {e}"))
    }
}

/// Reads plain text from the OS clipboard.
pub fn read_clipboard_text() -> Result<String, String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| format!("Clipboard unavailable: {e}"))?;
    cb.get_text()
        .map_err(|e| format!("Clipboard does not contain text: {e}"))
}

/// Writes plain text to the OS clipboard.
pub fn write_clipboard_text(text: &str) -> Result<(), String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| format!("Clipboard unavailable: {e}"))?;
    cb.set_text(text.to_owned())
        .map_err(|e| format!("Failed to copy to clipboard: {e}"))
}

/// Returns a human-friendly device hostname.
pub fn default_device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "QuickTransfer-PC".to_owned())
}

/// Formats byte counts cleanly for tabular UI display.
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.0} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

/// Formats throughput in MiB/s.
pub fn format_speed(bytes_per_sec: f64) -> String {
    format!("{:.1} MiB/s", bytes_per_sec / (1024.0 * 1024.0))
}
