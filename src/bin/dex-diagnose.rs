//! Read-only, explicitly selected Android device diagnostics.

use dex_protocol::{diagnostics::listening_ports, CONTROL_PORT, FILE_PORT};
use std::{env, error::Error, path::PathBuf, process::Command};

struct Adb {
    executable: PathBuf,
    serial: String,
}

impl Adb {
    fn shell(&self, args: &[&str]) -> Result<String, Box<dyn Error>> {
        let output = Command::new(&self.executable)
            .args(["-s", &self.serial, "shell"])
            .args(args)
            .output()?;
        if !output.status.success() {
            return Err(format!(
                "ADB query failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )
            .into());
        }
        Ok(String::from_utf8(output.stdout)?.replace('\r', ""))
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let mut executable = PathBuf::from("adb");
    let mut serial = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--adb" => executable = args.next().ok_or("--adb requires a path")?.into(),
            "--serial" => serial = Some(args.next().ok_or("--serial requires a device serial")?),
            "--help" | "-h" => {
                println!("dex-diagnose --serial DEVICE [--adb /absolute/path/to/adb]");
                println!(
                    "Read-only properties, desktop capabilities and legacy port observations."
                );
                return Ok(());
            }
            _ => return Err(format!("unknown argument: {arg}").into()),
        }
    }
    let serial = serial
        .filter(|s| !s.is_empty() && !s.starts_with('-'))
        .ok_or("--serial is required; device selection is never automatic")?;
    let adb = Adb { executable, serial };
    println!("DeX device diagnostics (read-only)");
    for (label, property) in [
        ("Model", "ro.product.model"),
        ("Android", "ro.build.version.release"),
        ("SDK", "ro.build.version.sdk"),
        ("One UI property", "ro.build.version.oneui"),
        ("Build", "ro.build.version.incremental"),
    ] {
        println!("{label}: {}", adb.shell(&["getprop", property])?.trim());
    }
    let features = adb.shell(&["pm", "list", "features"])?;
    for feature in [
        "android.software.freeform_window_management",
        "android.software.activities_on_secondary_displays",
    ] {
        println!(
            "{feature}: {}",
            features
                .lines()
                .any(|s| s.trim() == format!("feature:{feature}"))
        );
    }
    let services = adb.shell(&["dumpsys", "-l"])?;
    println!(
        "Legacy desktopmode service: {}",
        services.lines().any(|s| s.trim() == "desktopmode")
    );
    let help = adb.shell(&["wm", "shell", "help"])?;
    println!(
        "WMShell desktopmode commands: {}",
        help.lines().any(|s| s.trim() == "desktopmode")
    );
    let mut observed = Vec::new();
    let mut unreadable = false;
    for table in ["/proc/net/tcp", "/proc/net/tcp6"] {
        match adb
            .shell(&["cat", table])
            .and_then(|s| listening_ports(&s).map_err(Into::into))
        {
            Ok(ports) => observed.extend(ports),
            Err(_) => {
                println!("{table}: unavailable; no absence inferred");
                unreadable = true;
            }
        }
    }
    for (label, port) in [("Control", CONTROL_PORT), ("Files", FILE_PORT)] {
        let status = if observed.contains(&port) {
            "listening"
        } else if unreadable {
            "unknown (incomplete observation)"
        } else {
            "not listening at observation time"
        };
        println!("Legacy {label} port {port}: {status}");
    }
    println!("Port absence does not prove service removal or incompatibility.");
    Ok(())
}
