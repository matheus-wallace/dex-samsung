//! Golden wire layouts reconstructed from independent x86 disassembly.

use dex_protocol::{confirm_connected, decode, keyboard, mouse, Frame, FrameError};

#[test]
fn confirm_bytes_from_request_constructor() {
    assert_eq!(confirm_connected(), [0x03, 0x04, 0x00, 0x05, 0x00]);
}

#[test]
fn keyboard_preserves_four_raw_key_bytes() {
    assert_eq!(
        keyboard(1, 2, [0x78, 0x56, 0x34, 0x12]),
        [0x03, 0x15, 0x00, 0x0b, 0x00, 0x01, 0x02, 0x78, 0x56, 0x34, 0x12]
    );
}

#[test]
fn mouse_coordinate_byte_order_and_signed_bits() {
    assert_eq!(
        mouse(2, 0x01020304, -2_i32 as u32),
        [0x03, 0x14, 0x00, 0x0e, 0x00, 0x02, 0x01, 0x02, 0x03, 0x04, 0xff, 0xff, 0xff, 0xfe]
    );
}

#[test]
fn decoder_preserves_unknown_message() {
    let bytes = [0x09, 0xfe, 0x00, 0x06, 0xaa, 0xbb];
    let frame = decode(&bytes).unwrap();
    assert_eq!(
        frame,
        Frame {
            version: 9,
            opcode: 254,
            body: vec![0xaa, 0xbb]
        }
    );
    assert_eq!(frame.encode().unwrap(), bytes);
}

#[test]
fn decoder_rejects_incomplete_or_mismatched_frames() {
    for bytes in [
        vec![],
        vec![3],
        vec![3, 4, 0, 3],
        vec![3, 4, 0, 5],
        vec![3, 4, 0, 4, 0],
    ] {
        assert!(decode(&bytes).is_err(), "accepted invalid frame: {bytes:?}");
    }
}

#[test]
fn encoder_accepts_maximum_length_and_rejects_overflow() {
    let mut frame = Frame {
        version: 3,
        opcode: 0xfe,
        body: vec![0; 65531],
    };
    let bytes = frame.encode().unwrap();
    assert_eq!(&bytes[2..4], &[0xff, 0xff]);
    assert_eq!(decode(&bytes).unwrap(), frame);
    frame.body.push(0);
    assert_eq!(frame.encode(), Err(FrameError::TooLarge { actual: 65536 }));
}
