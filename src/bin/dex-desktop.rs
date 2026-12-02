//! Experimental Rust session launcher using the verified scrcpy backend.

use dex_protocol::desktop::{empty_desks, native_desktop_detected, Profile};

use std::{
    collections::BTreeSet,
    env,
    error::Error,
    fs, io,
    path::PathBuf,
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};

struct Session(Child);

impl Drop for Session {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn display_ids(text: &str) -> Result<BTreeSet<u32>, Box<dyn Error>> {
    let ids = text
        .split_whitespace()
        .map(str::parse::<u32>)
        .collect::<Result<BTreeSet<_>, _>>()?;
    if ids.is_empty() {
        return Err("ADB returned no display IDs".into());
    }
    Ok(ids)
}

fn shell(adb: &PathBuf, serial: &str, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let output = Command::new(adb)
        .args(["-s", serial, "shell"])
        .args(args)
        .output()?;
    if !output.status.success() {
        return Err(format!("ADB failed: {}", String::from_utf8_lossy(&output.stderr)).into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

fn read_settings() -> io::Result<String> {
    let Some(home) = env::var_os("HOME") else {
        return Ok(String::new());
    };
    match fs::read_to_string(PathBuf::from(home).join(".config/dex-ubuntu/session.conf")) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        result => result,
    }
}

fn session_state(adb: &PathBuf, serial: &str) -> Option<PathBuf> {
    let boot_id = shell(adb, serial, &["cat", "/proc/sys/kernel/random/boot_id"]).ok()?;
    let boot_id = boot_id.trim();
    if boot_id.len() != 36 || !boot_id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        return None;
    }
    let state = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))?;
    let state = state.join("dex-ubuntu/displays").join(boot_id);
    fs::create_dir_all(&state).ok()?;
    Some(state)
}

fn tidy_disconnected_desks(
    adb: &PathBuf,
    serial: &str,
    state: &PathBuf,
) -> Result<(), Box<dyn Error>> {
    let active = display_ids(&shell(
        adb,
        serial,
        &["cmd", "display", "get-displays", "-i"],
    )?)?;
    for entry in fs::read_dir(state)? {
        let entry = entry?;
        let Ok(id) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        if id == 0 || active.contains(&id) || !entry.file_type()?.is_file() {
            continue;
        }
        let dump = shell(adb, serial, &["wm", "shell", "dump"])?;
        let Some(desks) = empty_desks(&dump, id) else {
            continue;
        };
        for desk in desks {
            shell(
                adb,
                serial,
                &[
                    "wm",
                    "shell",
                    "desktopmode",
                    "removeDesk",
                    &desk.to_string(),
                ],
            )?;
            println!("Requested cleanup of empty desk {desk} on disconnected display {id}.");
        }
        let dump = shell(adb, serial, &["wm", "shell", "dump"])?;
        if matches!(empty_desks(&dump, id), Some(desks) if desks.is_empty()) {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let mut adb = PathBuf::from("adb");
    let mut scrcpy = PathBuf::from("tools/scrcpy-linux-x86_64-v5.0.1/scrcpy");
    let mut serial = None;
    let mut profile = None;
    let mut server = None;
    let mut print_fps = false;
    let mut no_audio = false;
    let mut software_decode = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--serial" => serial = Some(args.next().ok_or("missing --serial value")?),
            "--adb" => adb = args.next().ok_or("missing --adb value")?.into(),
            "--scrcpy" => scrcpy = args.next().ok_or("missing --scrcpy value")?.into(),
            "--profile" => {
                profile = Some(Profile::parse(
                    &args.next().ok_or("missing --profile value")?,
                )?)
            }
            "--server" => {
                server = Some(PathBuf::from(args.next().ok_or("missing --server value")?))
            }
            "--print-fps" => print_fps = true,
            "--no-audio" => no_audio = true,
            "--software-decode" => software_decode = true,
            "--help" | "-h" => {
                println!("dex-desktop --serial DEVICE [--adb PATH] [--scrcpy PATH]");
                println!("  [--profile smooth|light|performance|compatibility] [--server PATH] [--print-fps] [--no-audio] [--software-decode]");
                println!(
                    "Default: adaptive display (initially 1080p), up to 60 FPS, 28 Mbps, OpenGL rendering."
                );
                return Ok(());
            }
            _ => return Err(format!("unknown argument: {arg}").into()),
        }
    }
    let serial = serial
        .filter(|s| !s.is_empty() && !s.starts_with('-'))
        .ok_or("--serial is required; device selection is never automatic")?;
    let settings = read_settings()?;
    let setting = |key| {
        settings.lines().rev().find_map(|line| {
            let (name, value) = line.split_once('=')?;
            (name.trim() == key).then(|| value.trim())
        })
    };
    let profile = match profile
        .or_else(|| setting("DEX_PROFILE").and_then(|value| Profile::parse(value).ok()))
    {
        Some(profile) => profile,
        None => match env::var("DEX_PROFILE") {
            Ok(value) => Profile::parse(&value)?,
            Err(env::VarError::NotPresent) => Profile::Smooth,
            Err(error) => return Err(error.into()),
        },
    };
    let query = ["cmd", "display", "get-displays", "-i"];
    let before = display_ids(&shell(&adb, &serial, &query)?)?;
    let api: u32 = shell(&adb, &serial, &["getprop", "ro.build.version.sdk"])?
        .trim()
        .parse()?;
    let patched = api >= 37;
    let state = if patched
        && shell(&adb, &serial, &["getprop", "ro.product.manufacturer"])?
            .trim()
            .eq_ignore_ascii_case("samsung")
    {
        session_state(&adb, &serial)
    } else {
        None
    };
    if let Some(state) = &state {
        if let Err(error) = tidy_disconnected_desks(&adb, &serial, state) {
            eprintln!("Could not clean up disconnected DeX displays: {error}");
        }
    }
    if patched && server.is_none() {
        server = Some(PathBuf::from("tools/scrcpy-android17-build/scrcpy-server"));
    }
    let mut command = Command::new(scrcpy);
    command.env("ADB", &adb).args(profile.scrcpy_args()).args([
        "--serial",
        &serial,
        "--no-clipboard-autosync",
        "--display-ime-policy=local",
        "--window-title=DeX Ubuntu - desktop do celular",
    ]);
    if profile == Profile::Smooth {
        command.args(["--flex-display", "--no-downsize-on-error"]);
    }
    if setting("DEX_VIDEO_SMOOTHING") == Some("on") {
        command.arg("--video-buffer=8");
    }
    if let Some(path) = server {
        command.env(
            "SCRCPY_SERVER_PATH",
            path.canonicalize().map_err(|e| {
                format!(
                    "scrcpy server unavailable at {}: {e}; see README build instructions",
                    path.display()
                )
            })?,
        );
    }
    // Optional Ubuntu Intel media driver, extracted locally from APT packages.
    // Only this child receives the library paths; system configuration is unchanged.
    let vaapi_lib = PathBuf::from("tools/vaapi/usr/lib/x86_64-linux-gnu");
    let software_decode = software_decode || setting("DEX_HARDWARE_DECODE") == Some("off");
    if !software_decode
        && profile != Profile::Compatibility
        && vaapi_lib.join("dri/iHD_drv_video.so").is_file()
        && vaapi_lib.join("libigdgmm.so.12").exists()
    {
        let vaapi_lib = vaapi_lib.canonicalize()?;
        let mut paths = vec![vaapi_lib.clone()];
        if let Some(existing) = env::var_os("LD_LIBRARY_PATH") {
            paths.extend(env::split_paths(&existing));
        }
        command
            .env("LIBVA_DRIVER_NAME", "iHD")
            .env("LIBVA_DRIVERS_PATH", vaapi_lib.join("dri"))
            .env("LD_LIBRARY_PATH", env::join_paths(paths)?);
    }
    if software_decode {
        // Override the profile's automatic hardware probing explicitly.
        command.arg("--hwdec=disabled");
    }
    if print_fps || setting("DEX_PRINT_FPS") == Some("on") {
        command.arg("--print-fps");
    }
    if no_audio || setting("DEX_AUDIO") == Some("off") {
        command.arg("--no-audio");
    }
    let mut session = Session(command.spawn()?);
    let deadline = Instant::now() + Duration::from_secs(15);
    let new_id = loop {
        if let Some(status) = session.0.try_wait()? {
            return Err(format!("scrcpy ended before creating the display: {status}").into());
        }
        let current = display_ids(&shell(&adb, &serial, &query)?)?;
        let added: Vec<_> = current.difference(&before).copied().collect();
        match added.as_slice() {
            [id] => break *id,
            [] => {}
            _ => return Err("multiple displays appeared; refusing ambiguous selection".into()),
        }
        if Instant::now() >= deadline {
            return Err("timed out waiting for scrcpy virtual display".into());
        }
        thread::sleep(Duration::from_millis(200));
    };
    let id = new_id.to_string();
    if patched {
        // Android 17 owns workspace/window state. Forcing the entire display to
        // freeform bypasses that lifecycle and is not a substitute for a desk.
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = session.0.try_wait()? {
                return Err(format!("scrcpy ended during desktop setup: {status}").into());
            }
            let dump = shell(&adb, &serial, &["wm", "shell", "dump"])?;
            if native_desktop_detected(&dump, new_id) {
                break;
            }
            if Instant::now() >= deadline {
                return Err(
                    "Android did not register the virtual display as a native desktop".into(),
                );
            }
            thread::sleep(Duration::from_millis(200));
        }
        println!("Native desktop ready on temporary display {new_id}. Close the scrcpy window to finish.");
        if let Some(state) = &state {
            if let Err(error) = fs::write(state.join(&id), []) {
                eprintln!("Could not record display {new_id} for cleanup: {error}");
            }
        }
    } else {
        shell(
            &adb,
            &serial,
            &["wm", "set-display-windowing-mode", "-d", &id, "5"],
        )?;
        let mode = shell(
            &adb,
            &serial,
            &["wm", "get-display-windowing-mode", "-d", &id],
        )?;
        if !mode.contains("mode=freeform") {
            return Err(format!("freeform mode was not confirmed: {}", mode.trim()).into());
        }
        println!(
            "Temporary display {new_id} ready in freeform mode. Close the scrcpy window to finish."
        );
    }
    let status = session.0.wait()?;
    if let Some(state) = &state {
        // The display can outlive the client briefly. Leave the marker for reconnect.
        let _ = tidy_disconnected_desks(&adb, &serial, state);
    }
    if !status.success() {
        return Err("scrcpy exited with an error".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::display_ids;

    #[test]
    fn parses_multiple_display_ids_without_fixed_number() {
        assert_eq!(
            display_ids("0\r\n12\r\n")
                .unwrap()
                .into_iter()
                .collect::<Vec<_>>(),
            vec![0, 12]
        );
    }

    #[test]
    fn rejects_permission_errors_instead_of_selecting_another_display() {
        assert!(display_ids("Permission denied").is_err());
        assert!(display_ids("").is_err());
    }
}
