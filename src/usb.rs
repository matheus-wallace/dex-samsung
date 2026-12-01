//! USB presence and reconnect latch for the per-user session service.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsbState {
    Absent,
    NotAuthorized,
    Ready,
}

pub fn state(devices: &str, serial: &str) -> UsbState {
    if serial.starts_with("emulator-") {
        return UsbState::Absent;
    }
    for line in devices.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.first().copied() != Some(serial) || !fields.iter().any(|f| f.starts_with("usb:"))
        {
            continue;
        }
        return if fields.get(1).copied() == Some("device") {
            UsbState::Ready
        } else {
            UsbState::NotAuthorized
        };
    }
    UsbState::Absent
}

#[derive(Default)]
pub struct ConnectionLatch {
    launched: bool,
}

impl ConnectionLatch {
    /// Launch once per physical connection. Closing the window does not reopen it.
    pub fn should_launch(&mut self, state: UsbState) -> bool {
        if state == UsbState::Absent {
            self.launched = false;
        }
        if state == UsbState::Ready && !self.launched {
            self.launched = true;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_emulators_wifi_and_other_devices() {
        let list =
            "emulator-5554 device product:sdk\nother device usb:3-9\nphone device transport_id:5\n";
        assert_eq!(state(list, "emulator-5554"), UsbState::Absent);
        assert_eq!(state(list, "phone"), UsbState::Absent);
        assert_eq!(state(list, "other"), UsbState::Ready);
    }

    #[test]
    fn waits_for_usb_authorization() {
        assert_eq!(
            state("phone unauthorized usb:3-10\n", "phone"),
            UsbState::NotAuthorized
        );
        assert_eq!(state("phone device usb:3-10\n", "phone"), UsbState::Ready);
    }

    #[test]
    fn closes_once_and_rearms_only_after_disconnect() {
        let mut latch = ConnectionLatch::default();
        assert!(!latch.should_launch(UsbState::NotAuthorized));
        assert!(latch.should_launch(UsbState::Ready));
        assert!(!latch.should_launch(UsbState::Ready));
        assert!(!latch.should_launch(UsbState::NotAuthorized));
        assert!(!latch.should_launch(UsbState::Ready));
        assert!(!latch.should_launch(UsbState::Absent));
        assert!(latch.should_launch(UsbState::Ready));
    }
}
