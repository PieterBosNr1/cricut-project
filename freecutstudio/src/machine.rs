//! Talking to the Freecut firmware over USB serial, on a background thread.
//!
//! Protocol (115200 baud, 8N1, lines ended with CR): `move x y`, `draw x y`, `speed n`,
//! `press n`, `version`. After every line the machine replies with "<number queued>>".
//!
//! From Freecut 0.2 on the firmware reports the STOP button as `# stop`, and then ignores
//! `move` and `draw` until it gets `clear`. Older versions stop the blade but say nothing.
//! 0.2 also has `lcd <text>`, which shows up to 16 characters on the machine's display.

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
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
    /// A whole job, streamed part by part; `title` goes on the machine's display.
    Run { title: String, parts: Vec<RunPart> },
    /// Text for the machine's display (Freecut 0.2 and later). Empty clears it.
    Display(String),
}

/// Characters on the machine's display.
pub const DISPLAY_WIDTH: usize = 16;

/// Text the display can show: plain ASCII, single spaces, at most 16 characters.
pub fn display_text(text: &str) -> String {
    let plain: String = text
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'À' | 'Á' | 'Â' | 'Ä' | 'Ã' | 'Å' => 'A',
            'È' | 'É' | 'Ê' | 'Ë' => 'E',
            'Ì' | 'Í' | 'Î' | 'Ï' => 'I',
            'Ò' | 'Ó' | 'Ô' | 'Ö' | 'Õ' => 'O',
            'Ù' | 'Ú' | 'Û' | 'Ü' => 'U',
            'ç' => 'c',
            'Ç' => 'C',
            'ñ' => 'n',
            'Ñ' => 'N',
            c if c.is_ascii_graphic() => c,
            _ => ' ',
        })
        .collect();
    plain
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(DISPLAY_WIDTH)
        .collect::<String>()
        .trim_end()
        .to_string()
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
    /// The job was stopped; `by_stop` when that was the STOP button on the machine.
    Aborted {
        by_stop: bool,
    },
    /// The STOP button on the machine was pressed (Freecut 0.2 and later).
    Stop,
    Error(String),
    /// A key on the machine's keypad that the firmware doesn't handle itself
    /// (it reports those as "# unknown key 2e"). The code is row * 16 + column.
    Key(u8),
    /// A line the machine sent on its own, not as a reply to a command.
    Heard(String),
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
            incoming: Vec::new(),
            events: ev_tx,
            on_event: Box::new(on_event),
            abort: abort.clone(),
            resume: resume.clone(),
            newer_firmware: false,
            stopped: false,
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
        if matches!(r, Request::Run { .. }) {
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
    /// Text the machine sent on its own that doesn't end in a newline yet.
    incoming: Vec<u8>,
    events: Sender<Event>,
    on_event: Box<dyn Fn() + Send>,
    abort: Arc<AtomicBool>,
    resume: Arc<AtomicBool>,
    /// Freecut 0.2 or later: knows `clear` and `lcd`, and reports STOP.
    newer_firmware: bool,
    /// STOP was pressed during the current job.
    stopped: bool,
}

impl Worker {
    fn emit(&self, e: Event) {
        let _ = self.events.send(e);
        (self.on_event)();
    }

    fn run(mut self, requests: Receiver<Request>) {
        loop {
            let req = match requests.recv_timeout(Duration::from_millis(40)) {
                Ok(req) => req,
                Err(RecvTimeoutError::Timeout) => {
                    // idle: listen for key presses and other messages
                    if let Err(e) = self.listen() {
                        self.fail(e);
                    }
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            };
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
                    if let Err(e) = self.clear_stop() {
                        self.fail(e);
                        continue;
                    }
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
                Request::Run { title, parts } => {
                    self.stopped = false;
                    let result = self
                        .clear_stop()
                        .and_then(|_| self.show(&title))
                        .and_then(|_| self.run_parts(&title, &parts));
                    match result {
                        Ok(true) => {
                            let _ = self.show("Done");
                            self.emit(Event::Finished);
                        }
                        Ok(false) if self.stopped => {
                            // STOP on the machine: the blade is up and the cutter ignores
                            // moves until the next job, so leave it where it is
                            let _ = self.show("Stopped");
                            self.emit(Event::Aborted { by_stop: true });
                        }
                        Ok(false) => {
                            // aborted: blade up and back to the origin
                            let _ = self.send("move 0 0", Duration::from_secs(10));
                            let _ = self.show("Aborted");
                            self.emit(Event::Aborted { by_stop: false });
                        }
                        Err(e) => self.fail(e),
                    }
                }
                Request::Display(text) => {
                    if let Err(e) = self.show(&text) {
                        self.fail(e);
                    }
                }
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

    /// Read what the machine sent on its own (key presses), without waiting for it.
    fn listen(&mut self) -> Result<()> {
        let Some(port) = self.port.as_mut() else {
            return Ok(());
        };
        let waiting = port
            .bytes_to_read()
            .map_err(|e| CutterError(format!("Serial error: {e}")))?;
        if waiting == 0 {
            return Ok(());
        }
        let mut chunk = [0u8; 128];
        match port.read(&mut chunk) {
            Ok(n) => self.incoming.extend_from_slice(&chunk[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
            Err(e) => return Err(e.into()),
        }
        for line in take_lines(&mut self.incoming) {
            if is_stop(&line) {
                self.on_stop();
            } else if let Some(k) = key_code(&line) {
                self.emit(Event::Key(k));
            } else {
                self.emit(Event::Heard(line));
            }
        }
        Ok(())
    }

    /// Report the key presses hidden in a reply (a key pressed while a command was sent).
    fn notice_keys(&mut self, reply: &str) {
        for line in reply.lines() {
            if is_stop(line) {
                self.on_stop();
            } else if let Some(k) = key_code(line) {
                self.emit(Event::Key(k));
            }
        }
    }

    /// STOP on the machine: the firmware has already lifted the blade and emptied its queue;
    /// stop sending the rest of the job.
    fn on_stop(&mut self) {
        self.stopped = true;
        self.abort.store(true, Ordering::SeqCst);
        self.emit(Event::Stop);
    }

    /// After STOP the firmware ignores moves until it hears `clear`. Every new request from
    /// the app is a new decision, so it clears first.
    fn clear_stop(&mut self) -> Result<()> {
        if self.newer_firmware {
            self.send("clear", Duration::from_secs(3))?;
        }
        Ok(())
    }

    /// Put text on the machine's display; older firmware has no display command.
    fn show(&mut self, text: &str) -> Result<()> {
        if self.newer_firmware {
            let text = display_text(text);
            self.send(format!("lcd {text}").trim_end(), Duration::from_secs(3))?;
        }
        Ok(())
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
        self.incoming.clear();
        thread::sleep(Duration::from_millis(300));
        let port = self.port.as_mut().unwrap();
        let _ = port.clear(serialport::ClearBuffer::Input);
        // an empty line gets us a fresh prompt, whatever state the parser was in
        port.write_all(b"\r")?;
        self.read_prompt(Duration::from_secs(3))?;
        let reply = self.send("version", Duration::from_secs(3))?;
        let version = tidy(&reply).lines().next().unwrap_or("?").to_string();
        self.newer_firmware = is_newer_firmware(&version);
        Ok(version)
    }

    fn port(&mut self) -> Result<&mut Box<dyn SerialPort>> {
        self.port
            .as_mut()
            .ok_or_else(|| CutterError("Not connected to the cutter.".into()))
    }

    /// Read until the prompt `>`; returns the text before it.
    fn read_prompt(&mut self, timeout: Duration) -> Result<String> {
        // a half line heard while idle belongs in front of this reply
        let mut buf = std::mem::take(&mut self.incoming);
        let port = self.port()?;
        let end = Instant::now() + timeout;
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
        self.notice_keys(&text);
        check_reply(line, &text)?;
        Ok(text)
    }

    /// Run the parts in order, pausing where asked. Returns false when aborted.
    fn run_parts(&mut self, title: &str, parts: &[RunPart]) -> Result<bool> {
        let total: usize = parts.iter().map(|p| p.commands.len()).sum();
        let mut done = 0;
        for part in parts {
            if part.pause_before {
                // blade up at the start point, wait until everything has stopped
                self.send("move 0 0", Duration::from_secs(10))?;
                self.wait_idle()?;
                self.show("Press CUT to go")?;
                self.emit(Event::Paused(part.label.clone()));
                loop {
                    // keys still count while waiting (the CUT key can continue)
                    self.listen()?;
                    if self.abort.load(Ordering::SeqCst) {
                        return Ok(false);
                    }
                    if self.resume.swap(false, Ordering::SeqCst) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(50));
                }
                self.show(title)?;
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
                let reply = String::from_utf8_lossy(&reply);
                self.notice_keys(&reply);
                check_reply(line, &reply)?;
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

/// The complete, non-empty lines at the front of `buf`; a half line stays behind.
fn take_lines(buf: &mut Vec<u8>) -> Vec<String> {
    let mut lines = Vec::new();
    while let Some(i) = buf.iter().position(|&b| b == b'\n' || b == b'\r') {
        let line: Vec<u8> = buf.drain(..=i).collect();
        let line = String::from_utf8_lossy(&line).trim().to_string();
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines
}

/// "# stop": the STOP button was pressed (Freecut 0.2 and later).
fn is_stop(line: &str) -> bool {
    line.trim() == "# stop"
}

/// Freecut 0.2 or later: `clear`, `lcd` and a reported STOP.
pub fn is_newer_firmware(version: &str) -> bool {
    firmware_version(version).is_some_and(|v| v >= (0, 2))
}

/// (major, minor) from "Freecut version 0.2" or "Freecut v0.1".
fn firmware_version(text: &str) -> Option<(u32, u32)> {
    let v = text.split_whitespace().last()?.trim_start_matches('v');
    let (major, minor) = v.split_once('.')?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// The key code in a line like "# unknown key 2e".
fn key_code(line: &str) -> Option<u8> {
    let hex = line.trim().strip_prefix("# unknown key")?.trim();
    u8::from_str_radix(hex, 16).ok()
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
        assert!(check_reply("move 0 0", "# unknown key 2e\r\n1>").is_ok());
        assert_eq!(key_code("# unknown key 2e"), Some(0x2e));
        assert_eq!(key_code("# unknown key 4d\r"), Some(0x4d));
        assert_eq!(key_code("Freecut v0.1"), None);
        assert!(is_stop("# stop\r"));
        assert!(!is_stop("# unknown key 2e"));
        assert_eq!(key_code("# stop"), None);
        assert_eq!(firmware_version("Freecut version 0.2"), Some((0, 2)));
        assert_eq!(firmware_version("Freecut v0.1"), Some((0, 1)));
        assert_eq!(firmware_version("?"), None);
    }

    #[test]
    fn text_for_the_display() {
        assert_eq!(display_text("Snowman card"), "Snowman card");
        assert_eq!(display_text("  Kerst   kaart\t"), "Kerst kaart");
        assert_eq!(display_text("Crème brûlée"), "Creme brulee");
        assert_eq!(display_text("A very long project name"), "A very long proj");
        assert_eq!(display_text("Sixteen chars ab cd"), "Sixteen chars ab");
        assert_eq!(display_text("Fifteen chars a bcd"), "Fifteen chars a");
        assert_eq!(display_text("☃ snow"), "snow");
        assert_eq!(display_text(""), "");
    }

    #[test]
    fn lines_heard_while_idle() {
        let mut buf = b"# unknown key 2e\r\n# unknown ke".to_vec();
        assert_eq!(take_lines(&mut buf), vec!["# unknown key 2e"]);
        assert_eq!(buf, b"# unknown ke");
        buf.extend_from_slice(b"y 05\r\n");
        let lines = take_lines(&mut buf);
        assert_eq!(lines, vec!["# unknown key 05"]);
        assert_eq!(key_code(&lines[0]), Some(0x05));
        assert!(buf.is_empty());
    }
}

