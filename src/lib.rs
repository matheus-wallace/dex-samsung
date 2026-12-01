//! Offline reconstruction of selected DeX 2.4.1.27 control frames.
//!
//! Derived from NativeSamsungDexFramework.dll; not validated against a phone.
//! This crate performs no networking, ADB operations, or input injection.

#![forbid(unsafe_code)]

use std::{error::Error, fmt};

pub mod desktop;
pub mod diagnostics;
pub mod usb;

pub const CONTROL_PORT: u16 = 30830;
pub const FILE_PORT: u16 = 30831;
const HEADER_LEN: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub version: u8,
    pub opcode: u8,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameError {
    IncompleteHeader,
    InvalidLength { declared: usize, actual: usize },
    TooLarge { actual: usize },
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IncompleteHeader => write!(f, "incomplete four-byte header"),
            Self::InvalidLength { declared, actual } => {
                write!(
                    f,
                    "declared length {declared} does not match frame size {actual}"
                )
            }
            Self::TooLarge { actual } => write!(f, "frame size {actual} exceeds 65535 bytes"),
        }
    }
}

impl Error for FrameError {}

impl Frame {
    pub fn encode(&self) -> Result<Vec<u8>, FrameError> {
        // Reject before allocation or narrowing to the on-wire u16 length.
        if self.body.len() > usize::from(u16::MAX) - HEADER_LEN {
            return Err(FrameError::TooLarge {
                actual: self.body.len().saturating_add(HEADER_LEN),
            });
        }
        let length = (HEADER_LEN + self.body.len()) as u16;
        let mut bytes = Vec::with_capacity(usize::from(length));
        bytes.extend_from_slice(&[self.version, self.opcode]);
        bytes.extend_from_slice(&length.to_be_bytes());
        bytes.extend_from_slice(&self.body);
        Ok(bytes)
    }
}

/// Decode exactly one complete frame, retaining unknown opcodes and bodies.
pub fn decode(bytes: &[u8]) -> Result<Frame, FrameError> {
    if bytes.len() < HEADER_LEN {
        return Err(FrameError::IncompleteHeader);
    }
    let declared = usize::from(u16::from_be_bytes([bytes[2], bytes[3]]));
    if declared < HEADER_LEN || declared != bytes.len() {
        return Err(FrameError::InvalidLength {
            declared,
            actual: bytes.len(),
        });
    }
    Ok(Frame {
        version: bytes[0],
        opcode: bytes[1],
        body: bytes[HEADER_LEN..].to_vec(),
    })
}

pub fn confirm_connected() -> [u8; 5] {
    // requestConfirmConnected allocates six bytes but queues only five.
    [3, 4, 0, 5, 0]
}

/// Preserve caller-supplied key bytes; key meanings remain unresolved.
pub fn keyboard(action: u8, key_kind: u8, raw_key: [u8; 4]) -> [u8; 11] {
    let mut bytes = [3, 0x15, 0, 11, 0, action, key_kind, 0, 0, 0, 0];
    bytes[7..].copy_from_slice(&raw_key);
    bytes
}

/// Encode raw 32-bit fields; action meanings and coordinate units are unresolved.
///
/// Use `negative_value as u32` to preserve signed two's-complement bit patterns.
pub fn mouse(action: u8, x: u32, y: u32) -> [u8; 14] {
    let mut bytes = [3, 0x14, 0, 14, 0, action, 0, 0, 0, 0, 0, 0, 0, 0];
    bytes[6..10].copy_from_slice(&x.to_be_bytes());
    bytes[10..14].copy_from_slice(&y.to_be_bytes());
    bytes
}
