//! Offline text-to-speech: Piper (preferred) with espeak-ng fallback.
//! Synthesized audio is cached as wav files keyed by engine+voice+pace+text.

use base64::Engine;
use sha1::{Digest, Sha1};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use tilde_core::types::Pace;

const VOICE: &str = "es_ES-davefx-medium";

/// Long enough for Piper's first run on a slow machine, which loads a 60 MB
/// model; short enough that a hung engine can't stall a session for good.
const TIMEOUT: Duration = Duration::from_secs(10);

/// Piper is skipped after this many failures in a row, so a broken install
/// costs a couple of failed runs rather than one per word.
const PIPER_STRIKES: u32 = 2;

static TMP: AtomicUsize = AtomicUsize::new(0);

/// Where synthesized audio is kept.
pub fn cache_dir(app_dir: &Path) -> PathBuf {
    app_dir.join("audio_cache")
}

/// True for the name of a wav still being written (`cached_or_make`):
/// `<sha1>.wav.<pid>-<n>.tmp`. Only a killed run leaves one behind.
pub fn is_temp_name(name: &str) -> bool {
    let Some((sha, rest)) = name.split_once(".wav.") else {
        return false;
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    sha.len() == 40
        && sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        && rest
            .strip_suffix(".tmp")
            .and_then(|ids| ids.split_once('-'))
            .is_some_and(|(pid, n)| digits(pid) && digits(n))
}

// The engine itself speaks slower: a finished clip played slower would sound
// smeared.

/// Piper's `--length-scale`. Measured: 1.05 is 6.5 syllables a second, about
/// what people speak at, 1.7 is 4.6 and 2.6 is 3.2. Slower costs clarity: a
/// speech recogniser got 89 of 100 sentences exactly right at 1.05, 45 to 47
/// of 50 at 1.7 and 74 of 100 at 2.6.
fn length_scale(pace: Pace) -> &'static str {
    match pace {
        Pace::Normal => "1.05",
        Pace::Slow => "1.7",
        Pace::Slower => "2.6",
    }
}

/// espeak-ng's `-s`. 80 is the slowest it goes.
fn words_per_minute(pace: Pace) -> &'static str {
    match pace {
        Pace::Normal => "150",
        Pace::Slow => "105",
        Pace::Slower => "80",
    }
}

struct Piper {
    bin: PathBuf,
    model: PathBuf,
    config: PathBuf,
}

pub struct Tts {
    piper: Option<Piper>,
    espeak: Option<PathBuf>,
    piper_failures: AtomicU32,
    cache_dir: PathBuf,
    timeout: Duration,
}

impl Tts {
    pub fn discover(app_dir: &Path) -> Tts {
        let cache_dir = cache_dir(app_dir);
        let _ = std::fs::create_dir_all(&cache_dir);

        let mut candidates: Vec<PathBuf> = Vec::new();
        // Set by the web server's container image, which installs Piper
        // outside the data volume.
        if let Some(dir) = std::env::var_os("TILDE_TTS_DIR") {
            candidates.push(PathBuf::from(dir));
        }
        candidates.push(app_dir.join("tts"));
        if let Ok(home) = std::env::var("HOME") {
            candidates.push(PathBuf::from(&home).join(".local/share/tilde/tts"));
        }
        let piper = candidates.into_iter().find_map(|base| {
            let p = Piper {
                bin: base.join(format!("piper/piper{}", std::env::consts::EXE_SUFFIX)),
                model: base.join(format!("voice/{VOICE}.onnx")),
                config: base.join(format!("voice/{VOICE}.onnx.json")),
            };
            (p.bin.exists() && p.model.exists() && p.config.exists()).then_some(p)
        });
        Tts {
            piper,
            espeak: which_espeak(),
            piper_failures: AtomicU32::new(0),
            cache_dir,
            timeout: TIMEOUT,
        }
    }

    /// No engines: rounds carry no audio. For tests, which must not depend
    /// on (or wait for) whatever TTS the machine happens to have.
    pub fn off(app_dir: &Path) -> Tts {
        Tts {
            piper: None,
            espeak: None,
            piper_failures: AtomicU32::new(0),
            cache_dir: cache_dir(app_dir),
            timeout: TIMEOUT,
        }
    }

    /// Speaks with `espeak` (in tests, a stand-in script) and nothing else.
    #[cfg(test)]
    pub(crate) fn with_espeak(app_dir: &Path, espeak: PathBuf) -> Tts {
        let cache_dir = cache_dir(app_dir);
        let _ = std::fs::create_dir_all(&cache_dir);
        Tts {
            espeak: Some(espeak),
            cache_dir,
            ..Tts::off(app_dir)
        }
    }

    fn working_piper(&self) -> Option<&Piper> {
        self.piper
            .as_ref()
            .filter(|_| self.piper_failures.load(Ordering::Relaxed) < PIPER_STRIKES)
    }

    /// The engine speaking right now (Piper until it proves broken).
    pub fn engine(&self) -> &'static str {
        if self.working_piper().is_some() {
            "piper"
        } else if self.espeak.is_some() {
            "espeak-ng"
        } else {
            "none"
        }
    }

    pub fn voice(&self) -> &'static str {
        if self.working_piper().is_some() {
            VOICE
        } else {
            "es"
        }
    }

    pub fn available(&self) -> bool {
        self.working_piper().is_some() || self.espeak.is_some()
    }

    /// Audio for `text` if it has already been synthesized by the current
    /// engine at this pace; never starts an engine, so it's safe on a hot path.
    pub fn cached(&self, text: &str, pace: Pace) -> Option<String> {
        let text = text.trim();
        let (engine, voice) = if self.working_piper().is_some() {
            ("piper", VOICE)
        } else if self.espeak.is_some() {
            ("espeak-ng", "es")
        } else {
            return None;
        };
        read_b64(&self.wav_path(engine, voice, text, pace))
    }

    /// Returns base64-encoded wav audio for `text`, using the cache when possible.
    pub fn speak(&self, text: &str, pace: Pace) -> Option<String> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        if let Some(piper) = self.working_piper() {
            let spoken = self.cached_or_make("piper", VOICE, text, pace, |out| {
                let mut cmd = Command::new(&piper.bin);
                cmd.arg("-m")
                    .arg(&piper.model)
                    .arg("-c")
                    .arg(&piper.config)
                    .arg("-f")
                    .arg(out)
                    .args(["--length-scale", length_scale(pace)]);
                run(cmd, text, self.timeout)
            });
            if spoken.is_some() {
                self.piper_failures.store(0, Ordering::Relaxed);
                return spoken;
            }
            let failures = self.piper_failures.fetch_add(1, Ordering::Relaxed) + 1;
            if failures == PIPER_STRIKES {
                eprintln!("piper failed {failures} times in a row; using espeak-ng instead");
            }
        }
        let espeak = self.espeak.as_ref()?;
        self.cached_or_make("espeak-ng", "es", text, pace, |out| {
            // the text goes in on stdin: as an argument, text starting with
            // "-" would be read as an option. It ends with a newline: without
            // one, espeak-ng 1.51 says nothing for a word of one letter ("a",
            // "y", "o"), and a listening round on it is silent.
            let mut cmd = Command::new(espeak);
            cmd.args(["-v", "es", "-s", words_per_minute(pace), "--stdin", "-w"]).arg(out);
            run(cmd, &format!("{text}\n"), self.timeout)
        })
    }

    fn wav_path(&self, engine: &str, voice: &str, text: &str, pace: Pace) -> PathBuf {
        let mut hasher = Sha1::new();
        hasher.update(engine.as_bytes());
        hasher.update(voice.as_bytes());
        hasher.update(text.as_bytes());
        // The clips made before there was a choice are at the normal pace, and
        // keep their names. A NUL is in no text, so the two can't be mixed up;
        // and once a pace is changed in here, its clips are made again.
        if pace != Pace::Normal {
            hasher.update(format!("\0{}", length_scale(pace)));
        }
        self.cache_dir.join(format!("{}.wav", hex::encode(hasher.finalize())))
    }

    /// The cached wav for (engine, voice, text, pace), synthesizing it with
    /// `synth(path)` on a miss.
    fn cached_or_make(&self, engine: &str, voice: &str, text: &str, pace: Pace, synth: impl FnOnce(&Path) -> bool) -> Option<String> {
        let wav = self.wav_path(engine, voice, text, pace);
        // a silent wav cached before the fix above is made again
        if std::fs::read(&wav).is_ok_and(|bytes| is_silent_wav(&bytes)) {
            let _ = std::fs::remove_file(&wav);
        }
        if !wav.exists() {
            // a private temp name, so two synths of the same text can't collide
            // and a killed run never leaves a truncated wav in the cache
            let mut tmp = wav.clone().into_os_string();
            tmp.push(format!(".{}-{}.tmp", std::process::id(), TMP.fetch_add(1, Ordering::Relaxed)));
            let tmp = PathBuf::from(tmp);
            let made = synth(&tmp)
                && std::fs::read(&tmp).is_ok_and(|bytes| !is_silent_wav(&bytes))
                && std::fs::rename(&tmp, &wav).is_ok();
            let _ = std::fs::remove_file(&tmp);
            if !made {
                return None;
            }
        }
        read_b64(&wav)
    }
}

/// A wav with less than 50 ms of sound at 22 kHz: the header of a clip the
/// engine had nothing to say for. Not speech, so neither played nor cached.
fn is_silent_wav(bytes: &[u8]) -> bool {
    const HEADER: usize = 44;
    bytes.starts_with(b"RIFF") && bytes.len() < HEADER + 22_050 * 2 / 20
}

fn read_b64(wav: &Path) -> Option<String> {
    let bytes = std::fs::read(wav).ok()?;
    if is_silent_wav(&bytes) {
        return None;
    }
    Some(base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// Runs `cmd` with `input` on stdin; false if it fails or outlives `timeout`
/// (then it is killed).
fn run(mut cmd: Command, input: &str, timeout: Duration) -> bool {
    let Ok(mut child) = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    // dropping stdin after the write is what tells the engine the text is done
    let wrote = child
        .stdin
        .take()
        .is_some_and(|mut stdin| stdin.write_all(input.as_bytes()).is_ok());
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return wrote && status.success(),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

fn which_espeak() -> Option<PathBuf> {
    let exe = format!("espeak-ng{}", std::env::consts::EXE_SUFFIX);
    let path = std::env::var_os("PATH").unwrap_or_default();
    // apps started from a desktop launcher (macOS especially) don't get the
    // shell's PATH, so look in the usual package-manager places too
    std::env::split_paths(&path)
        .chain(["/usr/bin", "/usr/local/bin", "/opt/homebrew/bin"].map(PathBuf::from))
        .map(|dir| dir.join(&exe))
        .find(|p| p.is_file())
}

/// A script to stand in for a speech engine. A shell writes it, not this
/// process: what another test starts at that moment would hold the open file
/// for an instant too, and a file somebody is writing can't be run.
#[cfg(all(test, unix))]
pub(crate) fn script(path: &Path, body: &str) -> PathBuf {
    let write = r#"printf '#!/bin/sh\n%s\n' "$2" > "$1" && chmod 755 "$1""#;
    assert!(Command::new("/bin/sh").args(["-c", write, "sh"]).arg(path).arg(body).status().unwrap().success());
    path.to_path_buf()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tilde_tts_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A stand-in espeak-ng that "speaks" by copying stdin to the -w file.
    fn fake_espeak(d: &Path) -> PathBuf {
        script(
            &d.join("espeak-ng"),
            r#"out=""
while [ $# -gt 0 ]; do
  if [ "$1" = "-w" ]; then out="$2"; shift; fi
  shift
done
cat > "$out""#,
        )
    }

    fn tts(d: &Path, piper_body: Option<&str>, timeout: Duration) -> Tts {
        let piper = piper_body.map(|body| Piper {
            bin: script(&d.join("piper"), body),
            model: d.join("model.onnx"),
            config: d.join("model.onnx.json"),
        });
        let cache_dir = d.join("cache");
        std::fs::create_dir_all(&cache_dir).unwrap();
        Tts {
            piper,
            espeak: Some(fake_espeak(d)),
            piper_failures: AtomicU32::new(0),
            cache_dir,
            timeout,
        }
    }

    /// What the stand-in engine was given, without espeak's closing newline.
    fn decoded(b64: Option<String>) -> String {
        let bytes = base64::engine::general_purpose::STANDARD.decode(b64.expect("audio")).unwrap();
        String::from_utf8(bytes).unwrap().strip_suffix('\n').expect("a closing newline").to_string()
    }

    #[test]
    fn a_word_of_one_letter_is_spoken() {
        // espeak-ng says nothing for "a" unless a newline follows it
        let d = dir("one-letter");
        let tts = tts(&d, None, TIMEOUT);
        assert_eq!(decoded(tts.speak("a", Pace::Normal)), "a");
    }

    #[test]
    fn a_silent_wav_is_neither_played_nor_kept() {
        let d = dir("silent");
        let mut tts = tts(&d, None, TIMEOUT);
        // what espeak-ng 1.51 made of "a" with no newline: a header and 9 ms
        let silent = [b"RIFF".as_slice(), &[0; 436]].concat();
        let wav = tts.wav_path("espeak-ng", "es", "a", Pace::Normal);
        std::fs::write(&wav, &silent).unwrap();
        assert_eq!(tts.cached("a", Pace::Normal), None);
        // asked for, it is made again
        assert_eq!(decoded(tts.speak("a", Pace::Normal)), "a");
        // and an engine that still makes nothing of it leaves nothing behind
        tts.espeak = Some(script(&d.join("mute-espeak"), r#"printf 'RIFF%0436d' 0 > "$7""#));
        let _ = std::fs::remove_file(&wav);
        assert_eq!(tts.speak("a", Pace::Normal), None);
        assert!(!wav.exists());
    }

    #[test]
    fn text_that_looks_like_an_option_is_spoken_not_parsed() {
        let d = dir("argv");
        let tts = tts(&d, None, TIMEOUT);
        assert_eq!(decoded(tts.speak("--version -v en hola", Pace::Normal)), "--version -v en hola");
    }

    #[test]
    fn a_slower_pace_is_the_engines_own_and_has_clips_of_its_own() {
        let d = dir("pace");
        // stand-ins that "say" the options they were started with
        let piper = r#"while [ "$1" != "-f" ]; do shift; done; cat > /dev/null; echo "$3 $4 $(printf %0999d 0)" > "$2""#;
        let mut tts = tts(&d, Some(piper), TIMEOUT);
        let said = |b64: Option<String>| decoded(b64).rsplit_once(' ').unwrap().0.to_string();
        assert_eq!(said(tts.speak("hola", Pace::Normal)), "--length-scale 1.05");
        assert_eq!(tts.cached("hola", Pace::Slow), None, "the clip there is isn't slow");
        assert_eq!(said(tts.speak("hola", Pace::Slow)), "--length-scale 1.7");
        assert_eq!(tts.cached("hola", Pace::Slower), None, "nor is this one slow enough");
        assert_eq!(said(tts.speak("hola", Pace::Slower)), "--length-scale 2.6");
        // each is still there, whichever was made last
        assert_eq!(said(tts.cached("hola", Pace::Normal)), "--length-scale 1.05");
        assert_eq!(said(tts.cached("hola", Pace::Slow)), "--length-scale 1.7");
        assert_eq!(said(tts.cached("hola", Pace::Slower)), "--length-scale 2.6");

        tts.piper = None;
        tts.espeak = Some(script(&d.join("espeak"), r#"cat > /dev/null; echo "$3 $4 $(printf %0999d 0)" > "$7""#));
        assert_eq!(said(tts.speak("hola", Pace::Normal)), "-s 150");
        assert_eq!(said(tts.speak("hola", Pace::Slow)), "-s 105");
        assert_eq!(said(tts.speak("hola", Pace::Slower)), "-s 80");
    }

    #[test]
    fn clips_made_before_there_was_a_choice_are_still_found() {
        let d = dir("old-clips");
        let tts = tts(&d, None, TIMEOUT);
        // sha1 of "espeak-ng" + "es" + "hola"
        let old = hex::encode(Sha1::digest(b"espeak-ngeshola"));
        std::fs::write(d.join("cache").join(format!("{old}.wav")), "made last month\n").unwrap();
        assert_eq!(decoded(tts.speak("hola", Pace::Normal)), "made last month");
        assert_eq!(decoded(tts.speak("hola", Pace::Slow)), "hola");
    }

    #[test]
    fn a_broken_piper_hands_over_to_espeak() {
        let d = dir("broken");
        let calls = d.join("calls");
        let tts = tts(&d, Some(&format!("echo x >> '{}'\nexit 1", calls.display())), TIMEOUT);
        assert_eq!(tts.engine(), "piper");
        for word in ["uno", "dos", "tres", "cuatro"] {
            assert_eq!(decoded(tts.speak(word, Pace::Normal)), word);
        }
        let tried = std::fs::read_to_string(&calls).unwrap().lines().count();
        assert_eq!(tried as u32, PIPER_STRIKES, "kept retrying a broken piper");
        assert_eq!(tts.engine(), "espeak-ng");
    }

    #[test]
    fn a_hung_engine_is_killed_after_the_timeout() {
        let d = dir("hung");
        let tts = tts(&d, Some("sleep 30"), Duration::from_millis(300));
        let started = Instant::now();
        assert_eq!(decoded(tts.speak("hola", Pace::Normal)), "hola");
        assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
    }
}
