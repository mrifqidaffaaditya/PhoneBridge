use anyhow::Result;

#[derive(Debug, Clone)]
pub struct CapturedFrame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// Captures frames from a selected virtual display monitor (e.g. Virtual Display Driver).
pub struct ScreenCapture {
    pub monitor_index: usize,
    pub width: u32,
    pub height: u32,
}

impl ScreenCapture {
    pub fn new(monitor_index: usize, width: u32, height: u32) -> Self {
        Self {
            monitor_index,
            width,
            height,
        }
    }

    #[cfg(windows)]
    pub fn next_frame(&mut self) -> Result<CapturedFrame> {
        // Production hook: integrate DXGI Desktop Duplication or Windows Graphics Capture
        // bound to the monitor selected from Virtual Display Driver.
        anyhow::bail!("DXGI/WGC capture requires an active Windows desktop session and Virtual Display Driver")
    }

    #[cfg(not(windows))]
    pub fn next_frame(&mut self) -> Result<CapturedFrame> {
        anyhow::bail!("ScreenCapture is only supported on Windows")
    }
}
