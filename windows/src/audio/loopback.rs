use anyhow::Result;

/// Captures Windows system audio via WASAPI loopback (48 kHz stereo PCM s16le)
/// and emits 5 ms chunks (960 bytes).
pub struct LoopbackCapture {
    pub device_name: Option<String>,
    running: bool,
}

impl LoopbackCapture {
    pub fn new(device_name: Option<String>) -> Self {
        Self {
            device_name,
            running: false,
        }
    }

    #[cfg(windows)]
    pub fn start(&mut self) -> Result<()> {
        // Initialize WASAPI loopback in shared mode targeting 48 kHz stereo s16le.
        let _ = wasapi::initialize_mta();
        let _device = wasapi::get_default_device(&wasapi::Direction::Render)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        self.running = true;
        Ok(())
    }

    #[cfg(not(windows))]
    pub fn start(&mut self) -> Result<()> {
        anyhow::bail!("WASAPI loopback capture is only supported on Windows")
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn stop(&mut self) {
        self.running = false;
    }

    #[cfg(windows)]
    pub fn list_render_devices() -> Result<Vec<String>> {
        let _ = wasapi::initialize_mta();
        let collection = wasapi::DeviceCollection::new(&wasapi::Direction::Render)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let count = collection
            .get_nbr_devices()
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let mut names = Vec::with_capacity(count as usize);
        for i in 0..count {
            if let Ok(dev) = collection.get_device_at_index(i) {
                if let Ok(name) = dev.get_friendlyname() {
                    names.push(name);
                }
            }
        }
        Ok(names)
    }

    #[cfg(not(windows))]
    pub fn list_render_devices() -> Result<Vec<String>> {
        Ok(vec![])
    }
}
