//! Runs the compiled bridge against a network that only exists in a folder.

use std::fs;
use std::io::{BufRead, BufReader};
use std::net::UdpSocket;
use std::os::unix::fs::PermissionsExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::{iter, thread};

use tempfile::TempDir;

use super::light::FakeLight;

pub struct Bridge {
    folder: TempDir,
    pub port: u16,
    process: Child,
    log: Arc<Mutex<String>>,
}

impl Bridge {
    /// Starts the bridge on a network where the given lights announce themselves.
    pub fn start(lights: &[&FakeLight]) -> Self {
        let folder = TempDir::new().unwrap();
        let avahi = folder.path().join("avahi-browse");
        let script = format!("#!/bin/sh\ncat {}/network\n", folder.path().display());
        fs::write(&avahi, script).unwrap();
        fs::set_permissions(&avahi, fs::Permissions::from_mode(0o755)).unwrap();
        announce(&folder, lights);
        let port = free_port();
        let log = Arc::default();
        let process = run(&folder, port, &log);
        Self {
            folder,
            port,
            process,
            log,
        }
    }

    pub fn announce(&self, lights: &[&FakeLight]) {
        announce(&self.folder, lights);
    }

    pub fn restart(&mut self) {
        assert!(self.stop().success(), "the bridge stops cleanly");
        self.process = run(&self.folder, self.port, &self.log);
    }

    fn stop(&mut self) -> ExitStatus {
        let id = self.process.id().to_string();
        let _ = Command::new("kill").arg(id).status();
        self.process.wait().unwrap()
    }

    /// Who may use the folder with the keys that Home trusts.
    pub fn storage_mode(&self) -> u32 {
        let storage = fs::metadata(self.folder.path().join("storage")).unwrap();
        storage.permissions().mode() & 0o777
    }

    pub fn log(&self) -> String {
        self.log.lock().unwrap().clone()
    }

    /// The code from the pairing code the bridge prints for its owner.
    pub fn passcode(&self) -> Option<u32> {
        let log = self.log();
        let code = log.split("PairingCode: [").nth(1)?.split(']').next()?;
        let digits: Vec<u32> = code.chars().filter_map(|c| c.to_digit(10)).collect();
        let number = |range: std::ops::Range<usize>| {
            digits[range]
                .iter()
                .fold(0, |number, digit| number * 10 + digit)
        };
        Some((number(6..10) << 14) | (number(1..6) & 0x3fff))
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        if !thread::panicking() {
            self.stop();
            return;
        }
        eprintln!("--- log of the bridge ---\n{}", self.log());
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

fn announce(folder: &TempDir, lights: &[&FakeLight]) {
    let network: String = lights
        .iter()
        .map(|light| {
            format!(
                "=;eth0;IPv4;{};_elg._tcp;local;light.local;{};{};\"mf=Elgato\" \"id={}\"\n",
                light.name.replace(' ', "\\032"),
                light.address.ip(),
                light.address.port(),
                light.id,
            )
        })
        .collect();
    let next = folder.path().join("network.new");
    fs::write(&next, network).unwrap();
    fs::rename(next, folder.path().join("network")).unwrap();
}

fn run(folder: &TempDir, port: u16, log: &Arc<Mutex<String>>) -> Child {
    let path = std::env::var("PATH").unwrap();
    let mut process = Command::new(env!("CARGO_BIN_EXE_keylight-matter-bridge"))
        .env("PATH", format!("{}:{path}", folder.path().display()))
        .env_remove("RUST_LOG")
        .env("KEYLIGHT_BRIDGE_STORAGE", folder.path().join("storage"))
        .env("KEYLIGHT_BRIDGE_PORT", port.to_string())
        .env("KEYLIGHT_BRIDGE_READ_INTERVAL_MS", "100")
        .env("KEYLIGHT_BRIDGE_SCAN_INTERVAL_MS", "100")
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let output = BufReader::new(process.stderr.take().unwrap());
    let log = log.clone();
    thread::spawn(move || {
        for line in output.lines().map_while(Result::ok) {
            log.lock().unwrap().push_str(&(line + "\n"));
        }
    });
    process
}

/// A port outside the range from which the system hands out ports, so that nothing else
/// takes it between this check and the start of the bridge.
fn free_port() -> u16 {
    static NEXT: AtomicU16 = AtomicU16::new(0);
    let offset = std::process::id() as u16 % 1000 * 10;
    iter::repeat_with(|| 20_000 + offset + NEXT.fetch_add(1, Ordering::Relaxed))
        .find(|port| UdpSocket::bind(("::", *port)).is_ok())
        .unwrap()
}
