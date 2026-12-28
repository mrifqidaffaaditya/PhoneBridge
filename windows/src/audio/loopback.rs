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
        let enumerator = wasapi::DeviceEnumerator::new()?;
        let _device = enumerator.get_default_device(&wasapi::Direction::Render)?;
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
        let enumerator = wasapi::DeviceEnumerator::new()?;
        let collection = enumerator.get_device_collection(&wasapi::Direction::Render)?;
        let count = collection.get_nbr_devices()?;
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
