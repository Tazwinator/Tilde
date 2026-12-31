//! The recogniser itself: sherpa-onnx, through its C interface. It is opened
//! when it is needed and not linked, so that Tilde builds and runs without
//! it. The layouts below are those of one version, 2.0.4, which is the one
//! scripts/setup-hearing.sh installs and the only one that is accepted: see
//! sherpa-onnx/c-api/c-api.h there before changing `VERSION`.

use super::Recording;
use libloading::{Library, Symbol};
use std::ffi::{c_char, c_float, c_void, CStr, CString};
use std::path::Path;

const VERSION: &str = "2.0.4";

const LIBRARY: &str = "libsherpa-onnx-c-api.so";
const RUNTIME: &str = "libonnxruntime.so";
const MODEL: [&str; 4] = ["encoder.onnx", "decoder.onnx", "joiner.onnx", "tokens.txt"];

/// How long it is silent before what was said, each time it is listened to,
/// in seconds. The model hears in steps of 0.64 s, and what it makes of an
/// unclear word depends on where the steps fall: this moves them. With a
/// learner's 128 words, one listen missed 21, these three 14, and four 13;
/// of 39 slips, three hid no more than one did.
const LISTENS: [f32; 3] = [0.0, 0.16, 0.32];

/// Without this much silence after it, the last word gets cut off.
const AFTER_S: f32 = 2.0;

/// Whether everything it takes is in the folder.
pub fn installed(dir: &Path) -> bool {
    [LIBRARY, RUNTIME].iter().chain(&MODEL).all(|file| dir.join(file).is_file())
}

#[repr(C)]
struct FeatureConfig {
    sample_rate: i32,
    feature_dim: i32,
}

/// `SherpaOnnxOnlineModelConfig`. The kinds of model that aren't used are
/// there for their size.
#[repr(C)]
struct ModelConfig {
    encoder: *const c_char,
    decoder: *const c_char,
    joiner: *const c_char,
    paraformer: [*const c_char; 2],
    zipformer2_ctc: *const c_char,
    tokens: *const c_char,
    num_threads: i32,
    provider: *const c_char,
    debug: i32,
    model_type: *const c_char,
    modeling_unit: *const c_char,
    bpe_vocab: *const c_char,
    tokens_buf: *const c_char,
    tokens_buf_size: i32,
    nemo_ctc: *const c_char,
    t_one_ctc: *const c_char,
    kaldi: *const c_char,
}

/// `SherpaOnnxOnlineRecognizerConfig`.
#[repr(C)]
struct RecognizerConfig {
    feat: FeatureConfig,
    model: ModelConfig,
    decoding_method: *const c_char,
    max_active_paths: i32,
    enable_endpoint: i32,
    rule1_min_trailing_silence: c_float,
    rule2_min_trailing_silence: c_float,
    rule3_min_utterance_length: c_float,
    hotwords_file: *const c_char,
    hotwords_score: c_float,
    ctc_graph: *const c_char,
    ctc_max_active: i32,
    rule_fsts: *const c_char,
    rule_fars: *const c_char,
    blank_penalty: c_float,
    hotwords_buf: *const c_char,
    hotwords_buf_size: i32,
    homophones: [*const c_char; 3],
}

/// The start of `SherpaOnnxOnlineRecognizerResult`, which is only ever seen
/// through a pointer.
#[repr(C)]
struct Outcome {
    text: *const c_char,
}

type Recognizer = *const c_void;
type Stream = *const c_void;

pub struct Engine {
    library: Library,
    recognizer: Recognizer,
}

/// A function of the library.
///
/// # Safety
/// `F` must be its type.
unsafe fn function<'l, F>(library: &'l Library, name: &str) -> Result<Symbol<'l, F>, String> {
    unsafe { library.get(name) }.map_err(|e| format!("{name}: {e}"))
}

impl Engine {
    /// Loads the library and the model, which takes seconds.
    pub fn load(dir: &Path) -> Result<Engine, String> {
        if !installed(dir) {
            return Err(format!("no speech recogniser in {}", dir.display()));
        }
        let path = |file: &str| CString::new(dir.join(file).to_string_lossy().as_bytes()).map_err(|e| e.to_string());
        let [encoder, decoder, joiner, tokens] = MODEL.map(path);
        let (encoder, decoder, joiner, tokens) = (encoder?, decoder?, joiner?, tokens?);
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(2));
        // SAFETY: the library is one that setup-hearing.sh has checked, and
        // the types are those of its version, which is looked at first.
        // It finds the runtime by itself, next to it.
        unsafe {
            let library = Library::new(dir.join(LIBRARY)).map_err(|e| e.to_string())?;
            let version = function::<unsafe extern "C" fn() -> *const c_char>(&library, "SherpaOnnxGetVersionStr")?();
            let version = if version.is_null() { "none".into() } else { CStr::from_ptr(version).to_string_lossy().into_owned() };
            if version != VERSION {
                return Err(format!("sherpa-onnx is {version}, not {VERSION}"));
            }
            // all of it may be zero: that is "not given"
            let mut config: RecognizerConfig = std::mem::zeroed();
            config.feat = FeatureConfig { sample_rate: 16_000, feature_dim: 80 };
            config.model.encoder = encoder.as_ptr();
            config.model.decoder = decoder.as_ptr();
            config.model.joiner = joiner.as_ptr();
            config.model.tokens = tokens.as_ptr();
            config.model.num_threads = threads as i32;
            config.model.provider = c"cpu".as_ptr();
            config.decoding_method = c"greedy_search".as_ptr();
            let create = function::<unsafe extern "C" fn(*const RecognizerConfig) -> Recognizer>(&library, "SherpaOnnxCreateOnlineRecognizer")?;
            let recognizer = create(&config);
            if recognizer.is_null() {
                return Err("the model can't be loaded".into());
            }
            Ok(Engine { library, recognizer })
        }
    }

    /// What it understands, for each of `LISTENS`.
    pub fn listen(&self, recording: &Recording) -> Result<Vec<String>, String> {
        let silence = |seconds: f32| vec![0.0f32; (seconds * recording.rate as f32) as usize];
        let speech: Vec<f32> = recording.samples.iter().map(|s| f32::from(*s) / 32768.0).collect();
        LISTENS.iter().map(|before| self.listen_once(recording.rate, &[silence(*before), speech.clone(), silence(AFTER_S)].concat())).collect()
    }

    fn listen_once(&self, rate: u32, samples: &[f32]) -> Result<String, String> {
        type OfBoth<T> = unsafe extern "C" fn(Recognizer, Stream) -> T;
        let library = &self.library;
        // SAFETY: the types are those of this version (see `load`), the
        // recogniser lives as long as `self`, and what is made here is given
        // back here, once.
        unsafe {
            let create = function::<unsafe extern "C" fn(Recognizer) -> Stream>(library, "SherpaOnnxCreateOnlineStream")?;
            let accept =
                function::<unsafe extern "C" fn(Stream, i32, *const c_float, i32)>(library, "SherpaOnnxOnlineStreamAcceptWaveform")?;
            let finished = function::<unsafe extern "C" fn(Stream)>(library, "SherpaOnnxOnlineStreamInputFinished")?;
            let ready = function::<OfBoth<i32>>(library, "SherpaOnnxIsOnlineStreamReady")?;
            let decode = function::<OfBoth<()>>(library, "SherpaOnnxDecodeOnlineStream")?;
            let outcome = function::<OfBoth<*const Outcome>>(library, "SherpaOnnxGetOnlineStreamResult")?;
            let forget = function::<unsafe extern "C" fn(*const Outcome)>(library, "SherpaOnnxDestroyOnlineRecognizerResult")?;
            let destroy = function::<unsafe extern "C" fn(Stream)>(library, "SherpaOnnxDestroyOnlineStream")?;

            let stream = create(self.recognizer);
            if stream.is_null() {
                return Err("can't listen".into());
            }
            accept(stream, rate as i32, samples.as_ptr(), samples.len() as i32);
            finished(stream);
            while ready(self.recognizer, stream) != 0 {
                decode(self.recognizer, stream);
            }
            let result = outcome(self.recognizer, stream);
            let mut text = String::new();
            if !result.is_null() {
                if !(*result).text.is_null() {
                    text = CStr::from_ptr((*result).text).to_string_lossy().trim().to_string();
                }
                forget(result);
            }
            destroy(stream);
            Ok(text)
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        type Destroy = unsafe extern "C" fn(Recognizer);
        // SAFETY: as in `listen_once`; nothing uses it after this.
        if let Ok(destroy) = unsafe { function::<Destroy>(&self.library, "SherpaOnnxDestroyOnlineRecognizer") } {
            unsafe { destroy(self.recognizer) }
        }
    }
}

#[cfg(all(test, target_pointer_width = "64"))]
mod tests {
    use super::*;
    use std::mem::offset_of;

    /// Where a C compiler puts them, by `offsetof` on 2.0.4's c-api.h.
    #[test]
    fn the_layout_is_that_of_the_library() {
        macro_rules! at {
            ($($of:ident.$field:ident $at:literal),* $(,)?) => { $( assert_eq!(offset_of!($of, $field), $at, stringify!($field)); )* };
        }
        assert_eq!((size_of::<ModelConfig>(), size_of::<RecognizerConfig>()), (144, 280));
        at!(
            ModelConfig.paraformer 24, ModelConfig.zipformer2_ctc 40, ModelConfig.tokens 48, ModelConfig.num_threads 56,
            ModelConfig.provider 64, ModelConfig.debug 72, ModelConfig.model_type 80, ModelConfig.tokens_buf 104,
            ModelConfig.tokens_buf_size 112, ModelConfig.nemo_ctc 120, ModelConfig.kaldi 136,
            RecognizerConfig.model 8, RecognizerConfig.decoding_method 152, RecognizerConfig.max_active_paths 160,
            RecognizerConfig.rule3_min_utterance_length 176, RecognizerConfig.hotwords_file 184, RecognizerConfig.hotwords_score 192,
            RecognizerConfig.ctc_graph 200, RecognizerConfig.rule_fsts 216, RecognizerConfig.blank_penalty 232,
            RecognizerConfig.hotwords_buf 240, RecognizerConfig.hotwords_buf_size 248, RecognizerConfig.homophones 256,
            Outcome.text 0,
        );
    }
}
