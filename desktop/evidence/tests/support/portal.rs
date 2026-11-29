//! A document portal of the tests (lot E-19): a bus of their own (`dbus-daemon`) and a fake
//! `org.freedesktop.portal.FileTransfer` that keeps the files given to a key by their paths.

use std::collections::HashMap;
use std::io::{BufRead as _, BufReader};
use std::os::fd::AsRawFd as _;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use zbus::zvariant::{OwnedFd, OwnedValue};

pub struct FakePortal {
    transfers: Mutex<HashMap<String, Vec<String>>>,
}

#[zbus::interface(name = "org.freedesktop.portal.FileTransfer")]
impl FakePortal {
    fn start_transfer(&self, _options: HashMap<String, OwnedValue>) -> String {
        let mut transfers = self.transfers.lock().unwrap();
        let key = format!("key-{}", transfers.len() + 1);
        transfers.insert(key.clone(), Vec::new());
        key
    }

    fn add_files(
        &self,
        key: &str,
        fds: Vec<OwnedFd>,
        _options: HashMap<String, OwnedValue>,
    ) -> zbus::fdo::Result<()> {
        let mut transfers = self.transfers.lock().unwrap();
        let files = transfers
            .get_mut(key)
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs(key.into()))?;
        for fd in fds {
            let path = std::fs::read_link(format!("/proc/self/fd/{}", fd.as_raw_fd()))
                .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
            files.push(path.to_string_lossy().into_owned());
        }
        Ok(())
    }

    fn retrieve_files(
        &self,
        key: &str,
        _options: HashMap<String, OwnedValue>,
    ) -> zbus::fdo::Result<Vec<String>> {
        self.transfers
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs(key.into()))
    }
}

/// A bus of the tests, with the fake portal on it, kept while it lives.
pub struct Bus {
    pub address: String,
    daemon: Child,
    _portal: zbus::blocking::Connection,
}

impl Bus {
    pub fn start() -> Self {
        let mut daemon = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("dbus-daemon");
        let mut address = String::new();
        BufReader::new(daemon.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        let address = address.trim().to_owned();
        let portal = zbus::blocking::connection::Builder::address(address.as_str())
            .unwrap()
            .name("org.freedesktop.portal.Documents")
            .unwrap()
            .serve_at(
                "/org/freedesktop/portal/documents",
                FakePortal {
                    transfers: Mutex::new(HashMap::new()),
                },
            )
            .unwrap()
            .build()
            .unwrap();
        Self {
            address,
            daemon,
            _portal: portal,
        }
    }

    pub fn connect(&self) -> zbus::blocking::Connection {
        zbus::blocking::connection::Builder::address(self.address.as_str())
            .unwrap()
            .build()
            .unwrap()
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}
