/// Windows system tray integration (Phase 4).
/// Displays connection status, Show QR, select audio device, Stop, and Exit.
pub struct TrayController {
    pub status: String,
}

impl TrayController {
    pub fn new() -> Self {
        Self {
            status: "Idle".to_string(),
        }
    }

    pub fn set_status(&mut self, status: impl Into<String>) {
        self.status = status.into();
    }

    #[cfg(windows)]
    pub fn show(&self) -> anyhow::Result<()> {
        // Production hook: register Win32 Shell_NotifyIconW window and context menu.
        Ok(())
    }

    #[cfg(not(windows))]
    pub fn show(&self) -> anyhow::Result<()> {
        Ok(())
    }
}

impl Default for TrayController {
    fn default() -> Self {
        Self::new()
    }
}
