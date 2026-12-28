use anyhow::{bail, Result};
use std::collections::{HashSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left = 1,
    Right = 2,
    Middle = 3,
}

impl MouseButton {
    pub fn from_u8(v: u8) -> Result<Self> {
        match v {
            1 => Ok(Self::Left),
            2 => Ok(Self::Right),
            3 => Ok(Self::Middle),
            _ => bail!("unknown mouse button: {v}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputEvent {
    TouchMove { x_norm: u16, y_norm: u16 },
    TouchDown { x_norm: u16, y_norm: u16, button: MouseButton },
    TouchUp { x_norm: u16, y_norm: u16, button: MouseButton },
    CursorDelta { dx: i16, dy: i16 },
    Scroll { dx: i16, dy: i16 },
    KeyDown { vk: u16 },
    KeyUp { vk: u16 },
    TextUtf8(String),
}

impl InputEvent {
    pub fn decode(payload: &[u8]) -> Result<(u32, Self)> {
        if payload.len() < 5 {
            bail!("INPUT payload too short");
        }
        let event_id = u32::from_be_bytes(payload[0..4].try_into()?);
        let kind = payload[4];
        let data = &payload[5..];
        let ev = match kind {
            1 => {
                if data.len() != 4 {
                    bail!("TOUCH_MOVE expects 4 bytes");
                }
                Self::TouchMove {
                    x_norm: u16::from_be_bytes(data[0..2].try_into()?),
                    y_norm: u16::from_be_bytes(data[2..4].try_into()?),
                }
            }
            2 => {
                if data.len() != 5 {
                    bail!("TOUCH_DOWN expects 5 bytes");
                }
                Self::TouchDown {
                    x_norm: u16::from_be_bytes(data[0..2].try_into()?),
                    y_norm: u16::from_be_bytes(data[2..4].try_into()?),
                    button: MouseButton::from_u8(data[4])?,
                }
            }
            3 => {
                if data.len() != 5 {
                    bail!("TOUCH_UP expects 5 bytes");
                }
                Self::TouchUp {
                    x_norm: u16::from_be_bytes(data[0..2].try_into()?),
                    y_norm: u16::from_be_bytes(data[2..4].try_into()?),
                    button: MouseButton::from_u8(data[4])?,
                }
            }
            4 => {
                if data.len() != 4 {
                    bail!("CURSOR_DELTA expects 4 bytes");
                }
                Self::CursorDelta {
                    dx: i16::from_be_bytes(data[0..2].try_into()?),
                    dy: i16::from_be_bytes(data[2..4].try_into()?),
                }
            }
            5 => {
                if data.len() != 4 {
                    bail!("SCROLL expects 4 bytes");
                }
                Self::Scroll {
                    dx: i16::from_be_bytes(data[0..2].try_into()?),
                    dy: i16::from_be_bytes(data[2..4].try_into()?),
                }
            }
            6 => {
                if data.len() != 2 {
                    bail!("KEY_DOWN expects 2 bytes");
                }
                Self::KeyDown {
                    vk: u16::from_be_bytes(data[0..2].try_into()?),
                }
            }
            7 => {
                if data.len() != 2 {
                    bail!("KEY_UP expects 2 bytes");
                }
                Self::KeyUp {
                    vk: u16::from_be_bytes(data[0..2].try_into()?),
                }
            }
            8 => {
                if data.is_empty() {
                    bail!("TEXT_UTF8 missing length byte");
                }
                let len = data[0] as usize;
                if data.len() != 1 + len {
                    bail!("TEXT_UTF8 length mismatch");
                }
                let text = String::from_utf8(data[1..].to_vec())?;
                Self::TextUtf8(text)
            }
            _ => bail!("unknown input kind: {kind}"),
        };
        Ok((event_id, ev))
    }

    pub fn is_reliable(&self) -> bool {
        !matches!(self, Self::TouchMove { .. } | Self::CursorDelta { .. } | Self::Scroll { .. })
    }
}

/// Tracks pressed keys/buttons and deduplicates reliable event IDs so that no
/// key or mouse button stays stuck if the connection drops.
#[derive(Debug, Default)]
pub struct InputState {
    seen_order: VecDeque<u32>,
    seen_set: HashSet<u32>,
    pub pressed_keys: HashSet<u16>,
    pub pressed_buttons: HashSet<u8>,
}

impl InputState {
    const MAX_SEEN: usize = 256;

    pub fn should_apply(&mut self, event_id: u32, reliable: bool) -> bool {
        if !reliable {
            return true;
        }
        if self.seen_set.contains(&event_id) {
            return false;
        }
        if self.seen_order.len() >= Self::MAX_SEEN {
            if let Some(old) = self.seen_order.pop_front() {
                self.seen_set.remove(&old);
            }
        }
        self.seen_order.push_back(event_id);
        self.seen_set.insert(event_id);
        true
    }

    pub fn inject(&mut self, event: &InputEvent) -> Result<()> {
        match event {
            InputEvent::KeyDown { vk } => {
                self.pressed_keys.insert(*vk);
            }
            InputEvent::KeyUp { vk } => {
                self.pressed_keys.remove(vk);
            }
            InputEvent::TouchDown { button, .. } => {
                self.pressed_buttons.insert(*button as u8);
            }
            InputEvent::TouchUp { button, .. } => {
                self.pressed_buttons.remove(&(*button as u8));
            }
            _ => {}
        }
        inject_os(event)
    }

    pub fn release_all(&mut self) {
        let keys: Vec<u16> = self.pressed_keys.drain().collect();
        for vk in keys {
            let _ = inject_os(&InputEvent::KeyUp { vk });
        }
        let buttons: Vec<u8> = self.pressed_buttons.drain().collect();
        for b in buttons {
            if let Ok(button) = MouseButton::from_u8(b) {
                let _ = inject_os(&InputEvent::TouchUp {
                    x_norm: 0,
                    y_norm: 0,
                    button,
                });
            }
        }
    }
}

#[cfg(windows)]
fn inject_os(event: &InputEvent) -> Result<()> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP,
        KEYEVENTF_UNICODE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE,
        MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT, VIRTUAL_KEY,
    };

    let mut inputs: Vec<INPUT> = Vec::new();
    match event {
        InputEvent::CursorDelta { dx, dy } => {
            inputs.push(INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: *dx as i32,
                        dy: *dy as i32,
                        dwFlags: MOUSEEVENTF_MOVE,
                        ..Default::default()
                    },
                },
            });
        }
        InputEvent::Scroll { dy, .. } => {
            inputs.push(INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        mouseData: (*dy as i32) as u32,
                        dwFlags: MOUSEEVENTF_WHEEL,
                        ..Default::default()
                    },
                },
            });
        }
        InputEvent::TouchDown { button, .. } => {
            let flag = match button {
                MouseButton::Right => MOUSEEVENTF_RIGHTDOWN,
                _ => MOUSEEVENTF_LEFTDOWN,
            };
            inputs.push(INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dwFlags: flag,
                        ..Default::default()
                    },
                },
            });
        }
        InputEvent::TouchUp { button, .. } => {
            let flag = match button {
                MouseButton::Right => MOUSEEVENTF_RIGHTUP,
                _ => MOUSEEVENTF_LEFTUP,
            };
            inputs.push(INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dwFlags: flag,
                        ..Default::default()
                    },
                },
            });
        }
        InputEvent::KeyDown { vk } => {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(*vk),
                        ..Default::default()
                    },
                },
            });
        }
        InputEvent::KeyUp { vk } => {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(*vk),
                        dwFlags: KEYEVENTF_KEYUP,
                        ..Default::default()
                    },
                },
            });
        }
        InputEvent::TextUtf8(text) => {
            for unit in text.encode_utf16() {
                inputs.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wScan: unit,
                            dwFlags: KEYEVENTF_UNICODE,
                            ..Default::default()
                        },
                    },
                });
                inputs.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wScan: unit,
                            dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                            ..Default::default()
                        },
                    },
                });
            }
        }
        InputEvent::TouchMove { .. } => {}
    }

    if !inputs.is_empty() {
        unsafe {
            SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn inject_os(_event: &InputEvent) -> Result<()> {
    Ok(())
}
