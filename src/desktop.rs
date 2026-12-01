//! Session profiles and native desktop detection, independent of ADB execution.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Smooth,
    Light,
    Compatibility,
}

impl Profile {
    pub fn parse(value: &str) -> Result<Self, &'static str> {
        match value {
            "smooth" => Ok(Self::Smooth),
            "light" => Ok(Self::Light),
            "compatibility" => Ok(Self::Compatibility),
            _ => Err("profile must be smooth, light or compatibility"),
        }
    }

    pub fn scrcpy_args(self) -> [&'static str; 5] {
        match self {
            Self::Smooth => [
                "--new-display=1920x1080/160",
                "--max-fps=60",
                "--video-bit-rate=16M",
                "--hwdec=auto",
                "--render-driver=opengl",
            ],
            Self::Light => [
                "--new-display=1600x900/160",
                "--max-fps=60",
                "--video-bit-rate=8M",
                "--hwdec=auto",
                "--render-driver=opengl",
            ],
            Self::Compatibility => [
                "--new-display=1920x1080/160",
                "--max-fps=30",
                "--video-bit-rate=8M",
                "--hwdec=disabled",
                "--render-driver=software",
            ],
        }
    }
}

/// Read the external desktop IDs only; ignore unrelated task and app information.
pub fn native_desktop_detected(dump: &str, display_id: u32) -> bool {
    dump.lines().any(|line| {
        line.trim()
            .strip_prefix("desktopExternalDisplayIds=[")
            .and_then(|s| s.strip_suffix(']'))
            .is_some_and(|ids| {
                ids.split(',')
                    .any(|id| id.trim().parse::<u32>() == Ok(display_id))
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modern_profile_lifts_frame_limit_and_enables_accelerated_video() {
        let args = Profile::Smooth.scrcpy_args();
        assert!(args.contains(&"--max-fps=60"));
        assert!(args.contains(&"--render-driver=opengl"));
        assert!(args.contains(&"--hwdec=auto"));
    }

    #[test]
    fn light_profile_reduces_pixels_while_preserving_sixty_fps() {
        assert!(Profile::Light
            .scrcpy_args()
            .contains(&"--new-display=1600x900/160"));
        assert!(Profile::Light.scrcpy_args().contains(&"--max-fps=60"));
        assert!(Profile::parse("invalid").is_err());
    }

    #[test]
    fn detects_exact_display_membership_instead_of_substring_or_global_state() {
        assert!(native_desktop_detected(
            "inDesktopWindowing=false\n  desktopExternalDisplayIds=[10, 12]\n",
            10
        ));
        assert!(!native_desktop_detected(
            "desktopExternalDisplayIds=[10]",
            1
        ));
        assert!(!native_desktop_detected("desktopExternalDisplayIds=[]", 10));
        assert!(!native_desktop_detected("activeTask displayId=10", 10));
    }
}
