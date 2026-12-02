//! Session profiles and native desktop detection, independent of ADB execution.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Smooth,
    Light,
    Performance,
    Compatibility,
}

impl Profile {
    pub fn parse(value: &str) -> Result<Self, &'static str> {
        match value {
            "smooth" => Ok(Self::Smooth),
            "light" => Ok(Self::Light),
            "performance" => Ok(Self::Performance),
            "compatibility" => Ok(Self::Compatibility),
            _ => Err("profile must be smooth, light, performance or compatibility"),
        }
    }

    pub fn scrcpy_args(self) -> [&'static str; 5] {
        match self {
            Self::Smooth => [
                "--new-display=1920x1080/160",
                "--max-fps=60",
                "--video-bit-rate=28M",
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
            Self::Performance => [
                "--new-display=1280x720/160",
                "--max-fps=60",
                "--video-bit-rate=6M",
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

/// Select only unnamed desks whose task lists are explicitly empty.
pub fn empty_desks(dump: &str, display_id: u32) -> Option<Vec<u32>> {
    let repository = dump.split_once("DesktopUserRepositories:")?.1;
    let repository = repository.split_once("Preserved Displays")?.0;
    let header = format!("Display #{display_id}:");
    let Some((_, display)) = repository.split_once(&header) else {
        return Some(Vec::new());
    };
    let display = display
        .split("Display #")
        .next()?
        .split("DesktopRepository")
        .next()?;
    Some(
        display
            .split("Desk #")
            .skip(1)
            .filter_map(|desk| {
                let (id, state) = desk.split_once(':')?;
                [
                    "activeTasks=[]",
                    "visibleTasks=[]",
                    "minimizedTasks=[]",
                    "freeformTasksInZOrder=[]",
                    "deskName=null",
                    "tiledTasks={}",
                ]
                .iter()
                .all(|entry| state.lines().any(|line| line.trim() == *entry))
                .then(|| id.trim().parse::<u32>().ok().filter(|id| *id != 0))
                .flatten()
            })
            .collect(),
    )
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

    #[test]
    fn only_returns_empty_unnamed_desks_on_the_requested_display() {
        let empty = "activeTasks=[]\nvisibleTasks=[]\nminimizedTasks=[]\nfreeformTasksInZOrder=[]\ntiledTasks={}\n";
        let dump = format!(
            "DesktopUserRepositories:\nDisplay #10:\nDesk #100:\n{empty}deskName=null\n\
             Desk #101:\n{empty}deskName=Work\nDesk #102:\nactiveTasks=[42]\ndeskName=null\n\
             Display #11:\nDesk #103:\n{empty}deskName=null\nPreserved Displays\n"
        );
        assert_eq!(empty_desks(&dump, 10), Some(vec![100]));
        assert_eq!(empty_desks(&dump, 11), Some(vec![103]));
        assert_eq!(empty_desks("unknown repository format", 10), None);
    }
}
