//! Terminal QR Code renderer.

use qrcode::render::unicode;
use qrcode::QrCode;

/// Render text as a compact Unicode QR Code string suitable for printing to stdout.
pub fn render_terminal_qr(data: &str) -> Result<String, String> {
    let code = QrCode::new(data.as_bytes())
        .map_err(|e| format!("Failed to generate QR Code: {e}"))?;

    let string = code
        .render::<unicode::Dense1x2>()
        .quiet_zone(true)
        .build();

    Ok(string)
}
