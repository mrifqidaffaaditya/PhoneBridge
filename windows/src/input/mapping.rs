#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Maps normalized coordinates [0.0, 1.0] from the phone display onto a target
/// virtual monitor rectangle, clamping out-of-bounds values.
pub fn map_touch(x_norm: f32, y_norm: f32, monitor: MonitorRect) -> (i32, i32) {
    let x = x_norm.clamp(0.0, 1.0);
    let y = y_norm.clamp(0.0, 1.0);
    let max_x = (monitor.width - 1).max(0) as f32;
    let max_y = (monitor.height - 1).max(0) as f32;
    let px = monitor.x + (x * max_x).round() as i32;
    let py = monitor.y + (y * max_y).round() as i32;
    (px, py)
}

pub fn norm_u16_to_f32(v: u16) -> f32 {
    (v as f32) / (u16::MAX as f32)
}

pub fn enable_per_monitor_dpi_awareness() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::UI::HiDpi::{
            SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        };
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}
