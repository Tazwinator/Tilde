//! Offline speech recognition: what Tilde understands of a sentence the
//! player says aloud. The recogniser is sherpa-onnx with Kroko's Spanish
//! model, which scripts/setup-hearing.sh installs. Without them, or if they
//! stop working, everything else about speaking works as it did.
//!
//! The model takes seconds to load and about 300 MB, so it lives in a
//! process of its own: this same program, started as `<program> hear <dir>`
//! (see `serve`). It is started when the player is about to speak, stays for
//! the next sentence, and ends by itself when nothing has been said for a
//! while. If the recogniser crashes, only that process does.
//!
//! What was said is passed on in memory, and never written to disk.

mod engine;

use crate::tts;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::Mutex;
use std::time::Duration;

/// Loading the model on a slow machine and listening to a long sentence.
/// Under the 30 s that a page waits for any answer.
const TIMEOUT: Duration = Duration::from_secs(25);

/// How long the process waits for another sentence before it ends.
const IDLE: Duration = Duration::from_secs(10 * 60);

/// Not tried again after this many failures in a row, as with Piper.
const STRIKES: u32 = 2;

/// Longer than any recording the page makes (`LONGEST_MS` in recorder.ts).
const LONGEST_S: usize = 60;

/// A recording: one channel, 16 bits.
#[derive(Debug, Clone, PartialEq)]
pub struct Recording {
    rate: u32,
    samples: Vec<i16>,
}

impl Recording {
    /// Reads the kind of wav that the page makes (`wav` in voice.ts).
    pub fn from_wav(bytes: &[u8]) -> Option<Recording> {
        if bytes.get(..4)? != b"RIFF" || bytes.get(8..12)? != b"WAVE" {
            return None;
        }
        let number = |at: usize, len: usize| -> Option<u32> {
            Some(bytes.get(at..at + len)?.iter().rev().fold(0, |n, b| n << 8 | u32::from(*b)))
        };
        let (mut at, mut rate) = (12, None);
        loop {
            let (name, len) = (bytes.get(at..at + 4)?, number(at + 4, 4)? as usize);
            let body = at + 8;
            match name {
                b"fmt " => {
                    let plain = number(body, 2)? == 1 && number(body + 2, 2)? == 1 && number(body + 14, 2)? == 16;
                    rate = number(body + 4, 4).filter(|rate| plain && (8_000..=48_000).contains(rate));
                    rate?;
                }
                b"data" => {
                    let rate = rate?;
                    let data = bytes.get(body..body.checked_add(len)?)?;
                    let samples: Vec<i16> = data.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
                    return (samples.len() <= rate as usize * LONGEST_S).then_some(Recording { rate, samples });
                }
                _ => {}
            }
            at = body.checked_add(len)?.checked_add(len % 2)?;
        }
    }

    /// As the process takes it: the rate, how many samples, and those.
    fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + self.samples.len() * 2);
        out.extend(self.rate.to_le_bytes());
        out.extend((self.samples.len() as u32).to_le_bytes());
        self.samples.iter().for_each(|s| out.extend(s.to_le_bytes()));
        out
    }

    /// `None` when there are no more.
    fn read(from: &mut impl Read) -> Option<Recording> {
        let mut number = [0; 4];
        from.read_exact(&mut number).ok()?;
        let rate = u32::from_le_bytes(number);
        from.read_exact(&mut number).ok()?;
        let mut data = vec![0; u32::from_le_bytes(number) as usize * 2];
        from.read_exact(&mut data).ok()?;
        Some(Recording { rate, samples: data.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect() })
    }

    /// Nothing to listen to, only a sign that something is about to come.
    fn wake_up() -> Recording {
        Recording { rate: 0, samples: Vec::new() }
    }
}

/// A line from the process: what was understood each time it listened, or
/// what is wrong with it, before it ends.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Answer {
    Heard(Vec<String>),
    Broken(String),
}

/// The process, while there is one.
struct Listener {
    child: Child,
    stdin: ChildStdin,
    answers: Receiver<Answer>,
}

impl Listener {
    fn start(program: &Path, args: &[PathBuf]) -> std::io::Result<Listener> {
        // The library notes everything it does on stderr.
        let mut child = Command::new(program).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(std::io::Error::other("no pipes"));
        };
        let (send, answers) = mpsc::channel();
        std::thread::spawn(move || {
            // Anything else on it comes from the recogniser's own library.
            let lines = BufReader::new(stdout).lines().map_while(Result::ok);
            for answer in lines.filter_map(|line| serde_json::from_str(&line).ok()) {
                if send.send(answer).is_err() {
                    break;
                }
            }
        });
        Ok(Listener { child, stdin, answers })
    }

    fn running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    fn send(&mut self, recording: &Recording) -> std::io::Result<()> {
        self.stdin.write_all(&recording.to_bytes())?;
        self.stdin.flush()
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct Hearing {
    /// What to start, and with what; `None` when there is no recogniser.
    program: Option<(PathBuf, Vec<PathBuf>)>,
    listener: Mutex<Option<Listener>>,
    failures: AtomicU32,
    timeout: Duration,
}

impl Hearing {
    /// Looks for the recogniser next to Piper. `program` is the one to start
    /// for it, which must call `serve` when it is given `hear` and a folder.
    pub fn discover(app_dir: &Path, program: Option<PathBuf>) -> Hearing {
        let found = tts::folders(app_dir).into_iter().map(|dir| dir.join("hearing")).find(|dir| engine::installed(dir));
        Hearing { program: program.zip(found).map(|(program, dir)| (program, vec!["hear".into(), dir])), ..Hearing::off() }
    }

    /// No recogniser: for the desktop app, which has no microphone either
    /// (`canRecord` in mic.ts), and for tests.
    pub fn off() -> Hearing {
        Hearing { program: None, listener: Mutex::new(None), failures: AtomicU32::new(0), timeout: TIMEOUT }
    }

    fn working(&self) -> Option<&(PathBuf, Vec<PathBuf>)> {
        self.program.as_ref().filter(|_| self.failures.load(Ordering::Relaxed) < STRIKES)
    }

    /// Whether Tilde can listen. If so it starts to load the model, so that
    /// it is ready by the time the player has read the sentence and said it.
    pub fn wake(&self) -> bool {
        let Some((program, args)) = self.working() else { return false };
        // taken: it is awake, and busy listening
        let Ok(mut listener) = self.listener.try_lock() else { return true };
        let awake = listener.as_mut().is_some_and(|l| l.running() && l.send(&Recording::wake_up()).is_ok());
        if !awake {
            *listener = None;
            match Listener::start(program, args) {
                Ok(started) => *listener = Some(started),
                Err(e) => {
                    drop(listener);
                    self.failed(&e.to_string());
                    return false;
                }
            }
        }
        true
    }

    /// What was understood, once for each time it was listened to; `None` if
    /// it couldn't be listened to at all, which says nothing about the player.
    pub fn hear(&self, recording: &Recording) -> Option<Vec<String>> {
        let (program, args) = self.working()?;
        let mut slot = self.listener.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        // The process may have gone to sleep since, or be doing so right now.
        let sent = slot.as_mut().is_some_and(|l| l.running() && l.send(recording).is_ok());
        let answer = if sent {
            Ok(())
        } else {
            *slot = None;
            Listener::start(program, args).and_then(|started| slot.insert(started).send(recording))
        }
        .map_err(|e| e.to_string())
        .and_then(|()| {
            let answers = &slot.as_ref().expect("just started").answers;
            match answers.recv_timeout(self.timeout) {
                Ok(Answer::Heard(heard)) => Ok(heard),
                Ok(Answer::Broken(why)) => Err(why),
                Err(RecvTimeoutError::Timeout) => Err("no answer in time".into()),
                Err(RecvTimeoutError::Disconnected) => Err("it ended".into()),
            }
        });
        match answer {
            Ok(heard) => {
                self.failures.store(0, Ordering::Relaxed);
                Some(heard)
            }
            Err(why) => {
                // a late answer would be taken for the next sentence's
                *slot = None;
                drop(slot);
                self.failed(&why);
                None
            }
        }
    }

    fn failed(&self, why: &str) {
        let failures = self.failures.fetch_add(1, Ordering::Relaxed) + 1;
        let rest = if failures == STRIKES { "; doing without it until Tilde starts again" } else { "" };
        eprintln!("the speech recogniser failed: {why}{rest}");
    }
}

/// The process that listens: recordings on stdin, and for each an `Answer`
/// on stdout, as a line of JSON. It ends when stdin does (Tilde has stopped),
/// or when nothing has come for a while.
pub fn serve(dir: &Path) -> Result<(), String> {
    let (send, recordings) = mpsc::channel();
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin().lock();
        while let Some(recording) = Recording::read(&mut stdin) {
            if send.send(recording).is_err() {
                break;
            }
        }
    });
    let answer = |answer: &Answer| -> std::io::Result<()> {
        let mut stdout = std::io::stdout().lock();
        writeln!(stdout, "{}", serde_json::to_string(answer)?)?;
        stdout.flush()
    };
    let listen = || -> Result<(), String> {
        let engine = engine::Engine::load(dir)?;
        while let Ok(recording) = recordings.recv_timeout(IDLE) {
            if recording != Recording::wake_up() {
                answer(&Answer::Heard(engine.listen(&recording)?)).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    };
    listen().inspect_err(|why| {
        let _ = answer(&Answer::Broken(why.clone()));
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Instant;

    fn wav(rate: u32, samples: &[i16]) -> Vec<u8> {
        let mut out = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        out.extend(rate.to_le_bytes());
        out.extend((rate * 2).to_le_bytes());
        out.extend(*b"\x02\0\x10\0data");
        out.extend((samples.len() as u32 * 2).to_le_bytes());
        samples.iter().for_each(|s| out.extend(s.to_le_bytes()));
        out
    }

    #[test]
    fn a_recording_is_read_and_passed_on_whole() {
        let recording = Recording::from_wav(&wav(24_000, &[0, -1, i16::MAX, i16::MIN])).unwrap();
        assert_eq!(recording, Recording { rate: 24_000, samples: vec![0, -1, i16::MAX, i16::MIN] });
        let mut bytes: &[u8] = &recording.to_bytes();
        assert_eq!(Recording::read(&mut bytes), Some(recording));
        assert_eq!(Recording::read(&mut bytes), None);
    }

    #[test]
    fn what_is_no_recording_is_refused() {
        let good = wav(24_000, &[1; 100]);
        assert!(Recording::from_wav(&good).is_some());
        for end in 0..good.len() {
            assert_eq!(Recording::from_wav(&good[..end]), None, "cut off at {end}");
        }
        assert_eq!(Recording::from_wav(&wav(1_000_000, &[1])), None);
        assert_eq!(Recording::from_wav(&wav(8_000, &vec![1; 8_000 * LONGEST_S + 1])), None);
        let mut stereo = good.clone();
        stereo[22] = 2;
        assert_eq!(Recording::from_wav(&stereo), None);
        // a length that would run past the end of memory
        let mut huge = good;
        huge[40..44].fill(0xff);
        assert_eq!(Recording::from_wav(&huge), None);
    }

    /// Listens with a script in place of the recogniser's process.
    fn hearing(name: &str, body: &str) -> (Hearing, PathBuf) {
        let dir = std::env::temp_dir().join(format!("tilde_hearing_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let program = dir.join("listener");
        std::fs::write(&program, format!("#!/bin/sh\ncd '{}'\necho x >> starts\n{body}\n", dir.display())).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        (Hearing { program: Some((program, Vec::new())), timeout: Duration::from_secs(5), ..Hearing::off() }, dir)
    }

    fn starts(dir: &Path) -> usize {
        std::fs::read_to_string(dir.join("starts")).unwrap_or_default().lines().count()
    }

    /// Two samples: with the rate and the count, 12 bytes.
    fn word() -> Recording {
        Recording { rate: 16_000, samples: vec![1, 2] }
    }

    #[test]
    fn one_process_listens_to_one_sentence_after_another() {
        let (hearing, dir) = hearing(
            "stays",
            r#"echo "a line of the library's own"; while [ "$(head -c 12 | wc -c)" = 12 ]; do echo '["hola","ola"]'; done"#,
        );
        for _ in 0..3 {
            assert_eq!(hearing.hear(&word()), Some(vec!["hola".into(), "ola".into()]));
        }
        assert_eq!(starts(&dir), 1);
    }

    #[test]
    fn a_process_that_went_to_sleep_is_started_again() {
        let (hearing, dir) = hearing("sleeps", r#"head -c 12 >/dev/null; echo '["hola"]'"#);
        for _ in 0..4 {
            assert_eq!(hearing.hear(&word()), Some(vec!["hola".into()]));
            let started = Instant::now();
            while hearing.listener.lock().unwrap().as_mut().unwrap().running() && started.elapsed() < Duration::from_secs(5) {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        assert_eq!(starts(&dir), 4);
    }

    #[test]
    fn a_broken_recogniser_is_given_up_on() {
        let (hearing, dir) = hearing("broken", "exit 1");
        assert!(hearing.wake());
        for _ in 0..4 {
            assert_eq!(hearing.hear(&word()), None);
        }
        assert!(!hearing.wake());
        assert!(starts(&dir) <= STRIKES as usize + 1, "kept trying");
    }

    #[test]
    fn a_recogniser_that_says_what_is_wrong_is_not_waited_for() {
        let (hearing, _) = hearing("says-why", r#"echo '"no model"'; exec sleep 30"#);
        let started = Instant::now();
        assert_eq!(hearing.hear(&word()), None);
        assert!(started.elapsed() < Duration::from_secs(4));
    }

    #[test]
    fn a_recogniser_that_hangs_is_ended() {
        let (mut hearing, _) = hearing("hangs", "exec sleep 30");
        hearing.timeout = Duration::from_millis(200);
        let started = Instant::now();
        assert_eq!(hearing.hear(&word()), None);
        assert!(started.elapsed() < Duration::from_secs(5));
        assert!(hearing.listener.lock().unwrap().is_none());
    }

    #[test]
    fn without_a_recogniser_nothing_is_started() {
        assert!(!Hearing::off().wake());
        assert_eq!(Hearing::off().hear(&word()), None);
        assert!(serve(Path::new("/nowhere")).is_err());
    }
}
