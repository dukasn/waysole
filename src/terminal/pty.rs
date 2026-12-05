use super::grid::{TerminalEvent, TerminalGrid};
use super::parser::VtParser;
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub fn expand_tilde(path: &str) -> PathBuf {
    if path == "~" {
        return dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    }
    if let Some(rest) = path.strip_prefix("~/")
        && let Some(home) = dirs::home_dir()
    {
        return home.join(rest);
    }
    PathBuf::from(path)
}

pub struct PtyHandle {
    master: Mutex<Box<dyn MasterPty + Send>>,
    writer: Mutex<Box<dyn Write + Send>>,
    child: Mutex<Box<dyn Child + Send + Sync>>,
}

impl PtyHandle {
    pub fn spawn(
        cwd: &str,
        cols: u16,
        rows: u16,
        grid: Arc<Mutex<TerminalGrid>>,
        dirty: Arc<AtomicBool>,
        event_tx: std::sync::mpsc::Sender<TerminalEvent>,
    ) -> Result<Self, String> {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: rows.max(4),
                cols: cols.max(10),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|err| format!("openpty failed: {err}"))?;

        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        let mut cmd = CommandBuilder::new(&shell);
        let dir = expand_tilde(cwd);
        if dir.is_dir() {
            cmd.cwd(dir);
        } else if let Some(home) = dirs::home_dir() {
            cmd.cwd(home);
        }
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");

        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|err| format!("spawn shell failed: {err}"))?;
        drop(pair.slave);

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|err| format!("pty reader failed: {err}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|err| format!("pty writer failed: {err}"))?;

        std::thread::Builder::new()
            .name("waysole-pty".to_string())
            .spawn(move || {
                let mut parser = VtParser::new();
                let mut buf = [0u8; 65536];
                let mut events = Vec::new();
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) | Err(_) => {
                            let _ = event_tx.send(TerminalEvent::Exited);
                            break;
                        }
                        Ok(n) => {
                            {
                                let mut locked = grid.lock().expect("terminal grid lock poisoned");
                                parser.feed(&buf[..n], &mut locked, &mut events);
                            }
                            for ev in events.drain(..) {
                                let _ = event_tx.send(ev);
                            }
                            dirty.store(true, Ordering::Release);
                        }
                    }
                }
            })
            .map_err(|err| format!("pty thread failed: {err}"))?;

        Ok(Self {
            master: Mutex::new(pair.master),
            writer: Mutex::new(writer),
            child: Mutex::new(child),
        })
    }

    pub fn write_bytes(&self, bytes: &[u8]) {
        if let Ok(mut writer) = self.writer.lock() {
            let _ = writer.write_all(bytes);
            let _ = writer.flush();
        }
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        if let Ok(master) = self.master.lock() {
            let _ = master.resize(PtySize {
                rows: rows.max(4),
                cols: cols.max(10),
                pixel_width: 0,
                pixel_height: 0,
            });
        }
    }

    /// Returns the shell process's current directory on Linux. This keeps
    /// session restore accurate even when the shell does not emit OSC 7.
    #[cfg(target_os = "linux")]
    pub fn current_dir(&self) -> Option<PathBuf> {
        let child = self.child.lock().ok()?;
        let pid = child.process_id()?;
        std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
    }

    #[cfg(not(target_os = "linux"))]
    pub fn current_dir(&self) -> Option<PathBuf> {
        None
    }
}

impl Drop for PtyHandle {
    fn drop(&mut self) {
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
        }
    }
}
