//! Talking to the Freecut firmware over USB serial, on a background thread.
//!
//! Protocol (115200 baud, 8N1, lines ended with CR): `move x y`, `draw x y`, `speed n`,
//! `press n`, `version`. After every line the machine replies with "<number queued>>".

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use serialport::SerialPort;

use crate::job::{MAT_EDGE, parse_motion};

const BAUD: u32 = 115_200;
const ERRORS: [&str; 3] = ["expected", "unknown command", "unrecognized"];
/// Freecut lifts the blade when its 8-command queue runs empty, so keep a few lines in transit,
/// but stay well below its 128-byte input buffer.
const MAX_LINES_IN_TRANSIT: usize = 4;
const MAX_BYTES_IN_TRANSIT: usize = 96;
const REPLY_TIMEOUT: Duration = Duration::from_secs(120);

pub enum Request {
    Connect(String),
    Disconnect,
    /// Single commands (jogging, test moves). Ignored while a job runs.
    Send(Vec<String>),
    /// A whole job, streamed part by part.
    Run(Vec<RunPart>),
}

/// A stretch of commands; with `pause_before` the machine stops at the start point first
/// and waits for `Machine::resume`.
#[derive(Debug, Clone)]
pub struct RunPart {
    pub label: String,
    pub pause_before: bool,
    pub commands: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum Event {
    Connected {
        port: String,
        version: String,
    },
    Disconnected {
        reason: Option<String>,
    },
    Log(String),
    /// `sent` commands of `total` have been handed to the cutter; `pos` is the last target in steps.
    Progress {
        sent: usize,
        total: usize,
        pos: Option<(i32, i32)>,
    },
    /// Waiting before the part with this label.
    Paused(String),
    Resumed,
    Finished,
    Aborted,
    Error(String),
}

/// The UI side of the machine thread.
pub struct Machine {
    tx: Sender<Request>,
    pub rx: Receiver<Event>,
    abort: Arc<AtomicBool>,
    resume: Arc<AtomicBool>,
}

impl Machine {
    /// `on_event` is called on the machine thread after every event (e.g. to repaint the UI).
    pub fn spawn(on_event: impl Fn() + Send + 'static) -> Self {
        let (tx, req_rx) = channel();
        let (ev_tx, rx) = channel();
        let abort = Arc::new(AtomicBool::new(false));
        let resume = Arc::new(AtomicBool::new(false));
        let worker = Worker {
            port: None,
            events: ev_tx,
            on_event: Box::new(on_event),
            abort: abort.clone(),
            resume: resume.clone(),
        };
        thread::Builder::new()
            .name("freecut".into())
            .spawn(move || worker.run(req_rx))
            .expect("could not start the machine thread");
        Self {
            tx,
            rx,
            abort,
            resume,
        }
    }

    pub fn request(&self, r: Request) {
        if matches!(r, Request::Run(_)) {
            self.abort.store(false, Ordering::SeqCst);
            self.resume.store(false, Ordering::SeqCst);
        }
        let _ = self.tx.send(r);
    }

    pub fn abort(&self) {
        self.abort.store(true, Ordering::SeqCst);
    }

    pub fn resume(&self) {
        self.resume.store(true, Ordering::SeqCst);
    }
}

/// Serial ports that could be the cutter, most likely first.
pub fn list_ports() -> Vec<String> {
    let mut ports: Vec<String> = serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.port_name)
        // on macOS every device appears twice; /dev/cu.* is the one to use
        .filter(|n| !n.starts_with("/dev/tty."))
        .filter(|n| !n.contains("Bluetooth") && !n.contains("debug-console"))
        .collect();
    ports.sort_by_key(|n| {
        !(n.contains("usbserial") || n.contains("ttyUSB") || n.contains("usbmodem"))
    });
    ports
}

#[derive(Debug)]
struct CutterError(String);

type Result<T> = std::result::Result<T, CutterError>;

impl From<std::io::Error> for CutterError {
    fn from(e: std::io::Error) -> Self {
        CutterError(format!("Serial error: {e}"))
    }
}

struct Worker {
    port: Option<Box<dyn SerialPort>>,
    events: Sender<Event>,
    on_event: Box<dyn Fn() + Send>,
    abort: Arc<AtomicBool>,
    resume: Arc<AtomicBool>,
}

impl Worker {
    fn emit(&self, e: Event) {
        let _ = self.events.send(e);
        (self.on_event)();
    }

    fn run(mut self, requests: Receiver<Request>) {
        while let Ok(req) = requests.recv() {
            match req {
                Request::Connect(name) => {
                    self.port = None;
                    match self.connect(&name) {
                        Ok(version) => self.emit(Event::Connected {
                            port: name,
                            version,
                        }),
                        Err(CutterError(e)) => {
                            self.port = None;
                            self.emit(Event::Disconnected { reason: Some(e) });
                        }
                    }
                }
                Request::Disconnect => {
                    self.port = None;
                    self.emit(Event::Disconnected { reason: None });
                }
                Request::Send(cmds) => {
                    for c in cmds {
                        match self.send(&c, Duration::from_secs(10)) {
                            Ok(reply) => self.emit(Event::Log(format!("> {c}  {}", tidy(&reply)))),
                            Err(e) => {
                                self.fail(e);
                                break;
                            }
                        }
                    }
                }
                Request::Run(parts) => match self.run_parts(&parts) {
                    Ok(true) => self.emit(Event::Finished),
                    Ok(false) => {
                        // aborted: blade up and back to the origin
                        let _ = self.send("move 0 0", Duration::from_secs(10));
                        self.emit(Event::Aborted);
                    }
                    Err(e) => self.fail(e),
                },
            }
        }
    }

    fn fail(&mut self, CutterError(e): CutterError) {
        self.emit(Event::Error(e.clone()));
        if e.starts_with("Serial error") || e.starts_with("No reply") {
            self.port = None;
            self.emit(Event::Disconnected { reason: Some(e) });
        }
    }

    fn connect(&mut self, name: &str) -> Result<String> {
        let port = serialport::new(name, BAUD)
            .data_bits(serialport::DataBits::Eight)
            .parity(serialport::Parity::None)
            .stop_bits(serialport::StopBits::One)
            .timeout(Duration::from_millis(100))
            .open()
            .map_err(|e| CutterError(format!("Could not open {name}: {e}")))?;
        self.port = Some(port);
        thread::sleep(Duration::from_millis(300));
        let port = self.port.as_mut().unwrap();
        let _ = port.clear(serialport::ClearBuffer::Input);
        // an empty line gets us a fresh prompt, whatever state the parser was in
        port.write_all(b"\r")?;
        self.read_prompt(Duration::from_secs(3))?;
        let reply = self.send("version", Duration::from_secs(3))?;
        Ok(tidy(&reply).lines().next().unwrap_or("?").to_string())
    }

    fn port(&mut self) -> Result<&mut Box<dyn SerialPort>> {
        self.port
            .as_mut()
            .ok_or_else(|| CutterError("Not connected to the cutter.".into()))
    }

    /// Read until the prompt `>`; returns the text before it.
    fn read_prompt(&mut self, timeout: Duration) -> Result<String> {
        let port = self.port()?;
        let end = Instant::now() + timeout;
        let mut buf = Vec::new();
        let mut chunk = [0u8; 64];
        while Instant::now() < end {
            match port.read(&mut chunk) {
                Ok(n) => {
                    buf.extend_from_slice(&chunk[..n]);
                    if buf.trim_ascii_end().ends_with(b">") {
                        return Ok(String::from_utf8_lossy(&buf).into_owned());
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
                Err(e) => return Err(e.into()),
            }
        }
        Err(CutterError(format!(
            "No reply from the cutter (received {:?}). Is it switched on and running Freecut?",
            String::from_utf8_lossy(&buf)
        )))
    }

    fn send(&mut self, line: &str, timeout: Duration) -> Result<String> {
        self.port()?.write_all(format!("{line}\r").as_bytes())?;
        let text = self.read_prompt(timeout)?;
        check_reply(line, &text)?;
        Ok(text)
    }

    /// Run the parts in order, pausing where asked. Returns false when aborted.
    fn run_parts(&mut self, parts: &[RunPart]) -> Result<bool> {
        let total: usize = parts.iter().map(|p| p.commands.len()).sum();
        let mut done = 0;
        for part in parts {
            if part.pause_before {
                // blade up at the start point, wait until everything has stopped
                self.send("move 0 0", Duration::from_secs(10))?;
                self.wait_idle()?;
                self.emit(Event::Paused(part.label.clone()));
                loop {
                    if self.abort.load(Ordering::SeqCst) {
                        return Ok(false);
                    }
                    if self.resume.swap(false, Ordering::SeqCst) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(50));
                }
                self.emit(Event::Resumed);
            }
            if !self.stream(&part.commands, done, total)? {
                return Ok(false);
            }
            done += part.commands.len();
        }
        self.wait_idle()?;
        Ok(true)
    }

    /// Stream commands, keeping a few lines in transit. Returns false when aborted.
    /// `done` and `total` are for the progress over the whole run.
    fn stream(&mut self, cmds: &[String], done: usize, total: usize) -> Result<bool> {
        let mut inflight: VecDeque<(&str, usize)> = VecDeque::new();
        let mut buf: Vec<u8> = Vec::new();
        let mut pos = None;
        let mut aborted = false;

        for (i, c) in cmds.iter().enumerate() {
            if self.abort.load(Ordering::SeqCst) {
                aborted = true;
                break;
            }
            let data = format!("{c}\r");
            while !inflight.is_empty()
                && (inflight.len() >= MAX_LINES_IN_TRANSIT
                    || inflight.iter().map(|(_, n)| n).sum::<usize>() + data.len()
                        > MAX_BYTES_IN_TRANSIT)
            {
                self.pump(&mut inflight, &mut buf)?;
            }
            self.port()?.write_all(data.as_bytes())?;
            inflight.push_back((c, data.len()));
            if let Some((_, x, y)) = parse_motion(c) {
                pos = Some((x, y));
            }
            if i % 5 == 0 || i + 1 == cmds.len() {
                self.emit(Event::Progress {
                    sent: done + i + 1,
                    total,
                    pos,
                });
            }
        }
        while !inflight.is_empty() {
            self.pump(&mut inflight, &mut buf)?;
        }
        Ok(!aborted)
    }

    /// Read whatever has arrived and acknowledge one line per prompt.
    fn pump(&mut self, inflight: &mut VecDeque<(&str, usize)>, buf: &mut Vec<u8>) -> Result<()> {
        let end = Instant::now() + REPLY_TIMEOUT;
        let mut chunk = [0u8; 128];
        while Instant::now() < end {
            let n = match self.port()?.read(&mut chunk) {
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::TimedOut => continue,
                Err(e) => return Err(e.into()),
            };
            if n == 0 {
                continue;
            }
            buf.extend_from_slice(&chunk[..n]);
            while let Some(i) = buf.iter().position(|&b| b == b'>') {
                let reply: Vec<u8> = buf.drain(..=i).collect();
                let line = inflight.pop_front().map(|(l, _)| l).unwrap_or("?");
                check_reply(line, &String::from_utf8_lossy(&reply))?;
            }
            return Ok(());
        }
        Err(CutterError(format!(
            "No reply from the cutter ({} lines still in transit).",
            inflight.len()
        )))
    }

    /// Wait until the cutter's queue is empty.
    fn wait_idle(&mut self) -> Result<()> {
        let end = Instant::now() + Duration::from_secs(600);
        while Instant::now() < end {
            let reply = self.send("", Duration::from_secs(5))?;
            if queued(&reply) == Some(0) {
                // the last command has left the queue but may still be running
                thread::sleep(Duration::from_millis(500));
                return Ok(());
            }
            thread::sleep(Duration::from_millis(300));
        }
        Err(CutterError(
            "The cutter did not finish within 10 minutes.".into(),
        ))
    }
}

fn check_reply(line: &str, text: &str) -> Result<()> {
    if ERRORS.iter().any(|e| text.contains(e)) {
        return Err(CutterError(format!(
            "Cutter rejected '{line}': {}",
            tidy(text)
        )));
    }
    Ok(())
}

/// The number before the prompt: how many commands are queued.
fn queued(reply: &str) -> Option<i32> {
    reply
        .trim_end()
        .strip_suffix('>')?
        .lines()
        .last()?
        .trim()
        .parse()
        .ok()
}

/// Reply text without the trailing "<queued>>" prompt.
fn tidy(reply: &str) -> String {
    let t = reply
        .trim_end()
        .trim_end_matches('>')
        .trim_end_matches(|c: char| c.is_ascii_digit())
        .trim();
    if t.is_empty() {
        "ok".into()
    } else {
        t.to_string()
    }
}

/// Commands for the machine buttons.
pub fn home() -> Vec<String> {
    vec!["move 0 0".into()]
}

pub fn unload() -> Vec<String> {
    vec![format!("move {} 0", -MAT_EDGE)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reply_parsing() {
        assert_eq!(queued("\r\n3>"), Some(3));
        assert_eq!(queued("Freecut v0.1\r\n0>"), Some(0));
        assert_eq!(tidy("Freecut v0.1\r\n0>"), "Freecut v0.1");
        assert_eq!(tidy("\r\n2>"), "ok");
        assert!(check_reply("foo", "unknown command\r\n0>").is_err());
    }
}
