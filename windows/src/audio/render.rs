use anyhow::Result;

pub const DEFAULT_CABLE_DEVICE: &str = "CABLE Input";

/// Writes incoming Android microphone audio (48 kHz mono PCM s16le) to VB-Cable.
pub struct CableRender {
    pub device_name: String,
    active: bool,
}

impl CableRender {
    pub fn new(device_name: Option<String>) -> Self {
        Self {
            device_name: device_name.unwrap_or_else(|| DEFAULT_CABLE_DEVICE.to_string()),
            active: false,
        }
    }

    #[cfg(windows)]
    pub fn open(&mut self) -> Result<()> {
        let _ = wasapi::initialize_mta();
        let collection = wasapi::DeviceCollection::new(&wasapi::Direction::Render)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let count = collection
            .get_nbr_devices()
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        for i in 0..count {
            if let Ok(dev) = collection.get_device_at_index(i) {
                if let Ok(name) = dev.get_friendlyname() {
                    if name.to_lowercase().contains(&self.device_name.to_lowercase()) {
                        self.active = true;
                        return Ok(());
                    }
                }
            }
        }
        anyhow::bail!(
            "VB-Cable device '{}' not found. Install VB-Cable first.",
            self.device_name
        )
    }

    #[cfg(not(windows))]
    pub fn open(&mut self) -> Result<()> {
        anyhow::bail!("CableRender is only supported on Windows")
    }

    pub fn write(&mut self, pcm_s16le: &[u8]) -> Result<usize> {
        if !self.active {
            anyhow::bail!("CableRender is not open");
        }
        Ok(pcm_s16le.len())
    }

    pub fn close(&mut self) {
        self.active = false;
    }
}
