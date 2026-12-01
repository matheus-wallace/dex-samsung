//! Per-user, allowlisted USB auto-start. No udev rules or root are required.

use dex_protocol::usb::{self, ConnectionLatch, UsbState};
use std::{
    env,
    error::Error,
    path::PathBuf,
    process::{Child, Command},
    thread,
    time::Duration,
};

fn stop_group(child: &mut Child) -> Result<(), Box<dyn Error>> {
    if child.try_wait()?.is_some() {
        return Ok(());
    }
    let group = format!("-{}", child.id());
    Command::new("/usr/bin/kill")
        .args(["-TERM", "--", &group])
        .status()?;
    for _ in 0..30 {
        if child.try_wait()?.is_some() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    Command::new("/usr/bin/kill")
        .args(["-KILL", "--", &group])
        .status()?;
    let _ = child.wait();
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let mut serial = None;
    let mut adb = PathBuf::from("adb");
    let mut desktop = None;
    let mut directory = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--serial" => serial = Some(args.next().ok_or("missing serial")?),
            "--adb" => adb = args.next().ok_or("missing adb path")?.into(),
            "--desktop" => {
                desktop = Some(PathBuf::from(args.next().ok_or("missing desktop path")?))
            }
            "--working-directory" => {
                directory = Some(PathBuf::from(
                    args.next().ok_or("missing working directory")?,
                ))
            }
            "--help" | "-h" => {
                println!("dex-usb-watch --serial DEVICE --desktop PATH --working-directory PATH [--adb PATH]");
                return Ok(());
            }
            _ => return Err(format!("unknown argument: {arg}").into()),
        }
    }
    let serial = serial
        .filter(|s| !s.is_empty() && !s.starts_with('-'))
        .ok_or("--serial is required")?;
    let desktop = desktop.ok_or("--desktop is required")?.canonicalize()?;
    let directory = directory
        .ok_or("--working-directory is required")?
        .canonicalize()?;
    let mut latch = ConnectionLatch::default();
    let mut session: Option<Child> = None;
    println!(
        "Waiting for the configured authorized USB phone; emulators and Wi-Fi devices are ignored."
    );
    loop {
        if let Some(child) = session.as_mut() {
            if let Some(status) = child.try_wait()? {
                println!("Desktop ended ({status}); waiting for unplug/replug or service restart.");
                session = None;
            }
        }
        let output = Command::new(&adb).args(["devices", "-l"]).output()?;
        // A query failure is not a physical unplug and must not reset the latch.
        if !output.status.success() {
            thread::sleep(Duration::from_secs(2));
            continue;
        }
        let state = usb::state(&String::from_utf8(output.stdout)?, &serial);
        if state == UsbState::Absent {
            if let Some(mut child) = session.take() {
                stop_group(&mut child)?;
            }
        }
        if latch.should_launch(state) {
            println!("Authorized USB phone detected; opening desktop.");
            match Command::new("/usr/bin/setsid")
                .arg(&desktop)
                .args(["--serial", &serial, "--adb"])
                .arg(&adb)
                .current_dir(&directory)
                .spawn()
            {
                Ok(child) => session = Some(child),
                Err(error) => eprintln!(
                    "Could not start desktop: {error}; reconnect USB or restart service to retry."
                ),
            }
        }
        thread::sleep(Duration::from_secs(1));
    }
}
