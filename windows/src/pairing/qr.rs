use anyhow::Result;
use qrcode::QrCode;

use crate::crypto::hex_encode;

/// Builds the canonical pairing URI scanned by the Android app.
pub fn build_pairing_uri(ip: &str, port: u16, key: &[u8; 32]) -> String {
    format!(
        "phonebridge://pair?ip={}&port={}&key={}",
        ip,
        port,
        hex_encode(key)
    )
}

/// Renders a pairing URI as Unicode block art for dark terminals (CMD/PowerShell).
/// Uses inverted characters so dark terminals display a bright white quiet zone
/// with dark modules—matching standard QR polarity for ZXing and phone cameras.
pub fn render_ascii_qr(uri: &str) -> Result<String> {
    let code = QrCode::new(uri.as_bytes())?;
    let s = code
        .render::<char>()
        .quiet_zone(true)
        .module_dimensions(2, 1)
        .dark_color(' ')
        .light_color('█')
        .build();
    Ok(s)
}
