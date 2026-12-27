// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional US English recognition. Archives and executable files have pinned
//! digests. No general-purpose package URL or shell command comes from the UI.
use crate::download::{download, running, verify};
use crate::shell::{send, Event};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    ffi::{c_char, c_void, CStr, CString},
    fs,
    io::{self, Cursor, Read},
    mem::size_of,
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{HSTRING, PCSTR, PSTR},
    Win32::{Foundation::*, Media::Audio::*, System::LibraryLoader::*},
};

const SPEECH: &str = "word-tracking-en-015";
const MODEL: &str = "vosk-model-small-en-us-0.15";
const RUNTIME_LEN: usize = 13_997_596;
const MODEL_LEN: usize = 41_205_931;
const TOTAL: usize = RUNTIME_LEN + MODEL_LEN;
const RUNTIME_HASH: &str = "6994ddc68556c7e5730c3b6f6bad13320e3519b13ce3ed2aa25a86724e7c10ac";
const MODEL_HASH: &str = "30f26242c4eb449f948e42cb302dd7a686cb29a3423a8367f99ff41780942498";
const BINARIES: [(&str, &str); 4] = [
    (
        "libgcc_s_seh-1.dll",
        "201bf8a54ebb490f93ea4beb20740a483bf67036b90b5720f32d0c746a72d1e9",
    ),
    (
        "libstdc++-6.dll",
        "a1d96a848a567d7657e152cfe92e2fd62da412968cc11ec8bdb04bf20ebc5747",
    ),
    (
        "libvosk.dll",
        "9331c2f6a32cf77141af27c9750e79532718f51bbc2e3cea3c60f14ca4251e4e",
    ),
    (
        "libwinpthread-1.dll",
        "92caeb8a4ea281c674003462a233f3b445b685b0a6f93eb11254feda2dda9cde",
    ),
];
type Cancel = Arc<AtomicBool>;

fn progress(bytes: usize) {
    send(Event::Data(
        "speech",
        json!({"downloading":true,"received":bytes,"bytes":TOTAL}),
    ))
}
pub fn info(dir: &Path) -> Value {
    let path = dir.join(SPEECH);
    let installed = path.join(MODEL).join("am/final.mdl").is_file()
        && BINARIES.iter().all(|(name, _)| path.join(name).is_file());
    json!({"installed":installed,"bytes":TOTAL})
}
fn check_binaries(path: &Path) -> Result<Vec<fs::File>> {
    let mut verified_files = Vec::with_capacity(BINARIES.len());
    for (name, hash) in BINARIES {
        let p = path.join(name);
        let meta = p.symlink_metadata()?;
        ensure!(
            meta.is_file() && meta.file_attributes() & 0x400 == 0 && meta.len() <= 30_000_000,
            "Unexpected speech runtime."
        );
        // Reject reparse points and hold read-only sharing until loading completes.
        let mut file = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .custom_flags(0x00200000)
            .open(&p)?;
        let meta = file.metadata()?;
        ensure!(
            meta.is_file() && meta.file_attributes() & 0x400 == 0 && meta.len() <= 30_000_000,
            "Unexpected speech runtime."
        );
        let mut bytes = Vec::with_capacity(meta.len() as usize);
        (&mut file).take(30_000_001).read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= 30_000_000, "Unexpected speech runtime.");
        verify(&bytes, hash)?;
        verified_files.push(file);
    }
    Ok(verified_files)
}
fn remove_owned(dir: &Path, name: &str) -> Result<()> {
    ensure!(
        name == SPEECH || name == "word-tracking-staging",
        "Invalid speech directory."
    );
    let path = dir.join(name);
    if !path.exists() {
        return Ok(());
    }
    let real = path.canonicalize()?;
    ensure!(
        real.parent() == Some(dir.canonicalize()?.as_path())
            && real.file_name() == path.file_name(),
        "Unexpected speech folder."
    );
    fs::remove_dir_all(real)?;
    Ok(())
}
pub fn remove(dir: &Path) -> Result<()> {
    remove_owned(dir, SPEECH)
}
fn unpack(data: Vec<u8>, stage: &Path, runtime: bool, cancel: &AtomicBool) -> Result<()> {
    let mut zip = zip::ZipArchive::new(Cursor::new(data))?;
    zip.validate_header_consistency()?;
    let mut limit = 130_000_000u64;
    for i in 0..zip.len() {
        running(cancel)?;
        let mut f = zip.by_index(i)?;
        if f.is_dir() {
            continue;
        }
        let source = f
            .enclosed_name()
            .context("Unsafe path in speech archive.")?;
        ensure!(!f.is_symlink(), "Unexpected link in speech archive.");
        let dest = if runtime {
            let Ok(file) = source.strip_prefix("vosk") else {
                continue;
            };
            if !BINARIES.iter().any(|(name, _)| file == Path::new(name)) {
                continue;
            }
            stage.join(file)
        } else {
            ensure!(source.starts_with(MODEL), "Unexpected model path.");
            stage.join(source)
        };
        limit = limit
            .checked_sub(f.size())
            .context("Unexpected model size.")?;
        fs::create_dir_all(dest.parent().unwrap())?;
        let mut out = fs::File::create_new(dest)?;
        io::copy(&mut f, &mut out)?;
        out.sync_all()?;
    }
    Ok(())
}
fn install(dir: &Path, rt: Vec<u8>, model: Vec<u8>, cancel: &AtomicBool) -> Result<()> {
    running(cancel)?;
    verify(&rt, RUNTIME_HASH)?;
    verify(&model, MODEL_HASH)?;
    let stage = dir.join("word-tracking-staging");
    remove_owned(dir, "word-tracking-staging")?;
    fs::create_dir(&stage)?;
    let result = (|| -> Result<()> {
        unpack(rt, &stage, true, cancel)?;
        unpack(model, &stage, false, cancel)?;
        ensure!(
            stage.join(MODEL).join("am/final.mdl").is_file(),
            "Incomplete speech model."
        );
        check_binaries(&stage)?;
        running(cancel)?;
        ensure!(
            !dir.join(SPEECH).exists(),
            "Remove the existing model before reinstalling."
        );
        fs::rename(&stage, dir.join(SPEECH))?;
        Ok(())
    })();
    let _ = remove_owned(dir, "word-tracking-staging");
    result
}
pub fn fetch(dir: PathBuf) -> Cancel {
    let stop = Arc::new(AtomicBool::new(false));
    let cancel = stop.clone();
    thread::spawn(move || {
        progress(0);
        let res = (|| -> Result<()> {
            let runtime=download("files.pythonhosted.org","/packages/c0/4c/deb0861f7da9696f8a255f1731bb73e9412cca29c4b3888a3fcb2a930a59/vosk-0.3.45-py3-none-win_amd64.whl",RUNTIME_LEN,0,&cancel,progress)?;
            verify(&runtime, RUNTIME_HASH)?;
            running(&cancel)?;
            let model = download(
                "alphacephei.com",
                "/vosk/models/vosk-model-small-en-us-0.15.zip",
                MODEL_LEN,
                RUNTIME_LEN,
                &cancel,
                progress,
            )?;
            progress(TOTAL);
            install(&dir, runtime, model, &cancel)
        })();
        let mut v = info(&dir);
        if let Err(err) = res {
            v["error"] = json!(if cancel.load(Ordering::Acquire) {
                "Download cancelled.".into()
            } else {
                format!("{err:#}")
            });
        }
        send(Event::Data("speech", v))
    });
    stop
}

// Pointers are resolved only after the whole runtime is checked, from a
// private directory with no fallback to a working-directory DLL search.
type Handle = *mut c_void;
type Free = unsafe extern "C" fn(Handle);
type Accept = unsafe extern "C" fn(Handle, *const i16, i32) -> i32;
type Recognized = unsafe extern "C" fn(Handle) -> *const c_char;
struct Module(HMODULE);
impl Drop for Module {
    fn drop(&mut self) {
        unsafe {
            let _ = FreeLibrary(self.0);
        }
    }
}
struct Recognizer {
    _module: Module,
    model: Handle,
    recognizer: Handle,
    release: Free,
    free_model: Free,
    accept: Accept,
    partial: Recognized,
    result: Recognized,
}
impl Recognizer {
    fn load(dir: &Path) -> Result<Self> {
        unsafe {
            let base = dir.join(SPEECH);
            let verified_files = check_binaries(&base)
                .context("Word tracking is missing or damaged. Reinstall the model.")?;
            let dll = base.join("libvosk.dll");
            let module = Module(LoadLibraryExW(
                &HSTRING::from(dll.as_os_str()),
                None,
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )?);
            drop(verified_files);
            macro_rules! api {
                ($name:literal,$ty:ty) => {{
                    let f = GetProcAddress(module.0, PCSTR(concat!($name, "\0").as_ptr()))
                        .context("Unexpected Vosk interface.")?;
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(f)
                }};
            }
            let new_model = api!(
                "vosk_model_new",
                unsafe extern "C" fn(*const c_char) -> Handle
            );
            let new_rec = api!(
                "vosk_recognizer_new",
                unsafe extern "C" fn(Handle, f32) -> Handle
            );
            let free_model = api!("vosk_model_free", Free);
            let release = api!("vosk_recognizer_free", Free);
            let accept = api!("vosk_recognizer_accept_waveform_s", Accept);
            let partial = api!("vosk_recognizer_partial_result", Recognized);
            let result = api!("vosk_recognizer_result", Recognized);
            api!("vosk_set_log_level", unsafe extern "C" fn(i32))(-1);
            let name = CString::new(base.join(MODEL).to_string_lossy().as_bytes())?;
            let model = new_model(name.as_ptr());
            ensure!(!model.is_null(), "Unable to load the English model.");
            let recognizer = new_rec(model, 16000.);
            if recognizer.is_null() {
                free_model(model);
                bail!("Unable to initialize word tracking.")
            }
            Ok(Self {
                _module: module,
                model,
                recognizer,
                release,
                free_model,
                accept,
                partial,
                result,
            })
        }
    }
    fn process(&self, samples: &[i16]) -> (String, bool) {
        unsafe {
            let done = (self.accept)(self.recognizer, samples.as_ptr(), samples.len() as i32) > 0;
            let ptr = if done {
                (self.result)(self.recognizer)
            } else {
                (self.partial)(self.recognizer)
            };
            if ptr.is_null() {
                return (String::new(), done);
            }
            let v: Value =
                serde_json::from_slice(CStr::from_ptr(ptr).to_bytes()).unwrap_or_default();
            (
                v[if done { "text" } else { "partial" }]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                done,
            )
        }
    }
}
impl Drop for Recognizer {
    fn drop(&mut self) {
        unsafe {
            (self.release)(self.recognizer);
            (self.free_model)(self.model);
        }
    }
}

const HEADER: u32 = size_of::<WAVEHDR>() as u32;
struct Buffer {
    samples: Box<[i16; 1600]>,
    header: Box<WAVEHDR>,
}
struct Input {
    h: HWAVEIN,
    buffers: Vec<Buffer>,
}
impl Input {
    fn open() -> Result<Self> {
        unsafe {
            let fmt = WAVEFORMATEX {
                wFormatTag: 1,
                nChannels: 1,
                nSamplesPerSec: 16000,
                nAvgBytesPerSec: 32000,
                nBlockAlign: 2,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            let mut h = HWAVEIN::default();
            ensure!(
                waveInOpen(Some(&mut h), WAVE_MAPPER, &fmt, None, None, CALLBACK_NULL) == 0,
                "No microphone available. Check Windows microphone permissions."
            );
            let mut stream = Self { h, buffers: vec![] };
            for i in 0..6 {
                let mut samples = Box::new([0i16; 1600]);
                let header = Box::new(WAVEHDR {
                    lpData: PSTR(samples.as_mut_ptr().cast()),
                    dwBufferLength: 3200,
                    ..Default::default()
                });
                stream.buffers.push(Buffer { samples, header });
                stream.queue(i)?;
            }
            ensure!(
                waveInStart(h) == 0,
                "Windows could not start microphone capture."
            );
            Ok(stream)
        }
    }
    fn queue(&mut self, i: usize) -> Result<()> {
        unsafe {
            let header = &mut *self.buffers[i].header;
            ensure!(
                waveInPrepareHeader(self.h, header, HEADER) == 0
                    && waveInAddBuffer(self.h, header, HEADER) == 0,
                "Microphone capture stopped."
            );
            Ok(())
        }
    }
}
impl Drop for Input {
    fn drop(&mut self) {
        unsafe {
            let _ = waveInReset(self.h);
            for b in &mut self.buffers {
                let _ = waveInUnprepareHeader(self.h, &mut *b.header, HEADER);
            }
            let _ = waveInClose(self.h);
        }
    }
}
fn capture(dir: &Path, tracking: bool, cancel: &AtomicBool, generation: u64) -> Result<()> {
    let recog = if tracking {
        Some(Recognizer::load(dir)?)
    } else {
        None
    };
    if cancel.load(Ordering::Acquire) {
        return Ok(());
    }
    let mut input = Input::open()?;
    let mut i = 0;
    let mut last = Instant::now() - Duration::from_secs(5);
    while !cancel.load(Ordering::Acquire) {
        let b = &mut input.buffers[i];
        let state = unsafe { waveInUnprepareHeader(input.h, &mut *b.header, HEADER) };
        if state == WAVERR_STILLPLAYING {
            thread::sleep(Duration::from_millis(15));
            continue;
        }
        ensure!(state == 0, "Windows stopped microphone capture.");
        let n = (b.header.dwBytesRecorded as usize / 2).min(b.samples.len());
        let mut samples = [0i16; 1600];
        samples[..n].copy_from_slice(&b.samples[..n]);
        input.queue(i)?;
        i = (i + 1) % input.buffers.len();
        let rms = (samples.iter().map(|n| (*n as f64).powi(2)).sum::<f64>() / samples.len() as f64)
            .sqrt();
        if rms > 500. {
            last = Instant::now()
        }
        let (words, finalized) = recog
            .as_ref()
            .map(|r| r.process(&samples[..n]))
            .unwrap_or_default();
        send(Event::Data(
            "voice",
            json!({"generation":generation,"speaking":last.elapsed()<Duration::from_millis(430),"words":words,"final":finalized}),
        ));
    }
    Ok(())
}
pub fn listen(dir: PathBuf, tracking: bool, generation: u64) -> Cancel {
    let stop = Arc::new(AtomicBool::new(false));
    let cancel = stop.clone();
    thread::spawn(move || {
        if let Err(e) = capture(&dir, tracking, &cancel, generation) {
            send(Event::Data(
                "voice",
                json!({"generation":generation,"error":format!("{e:#}")}),
            ));
        }
    });
    stop
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_corruption_and_cancel() {
        let cancel = AtomicBool::new(false);
        let dir = std::env::temp_dir().join("exavier-missing-pack");
        assert!(install(&dir, vec![1], vec![2], &cancel).is_err());
        cancel.store(true, Ordering::Release);
        assert!(running(&cancel).is_err());
        assert!(remove_owned(&dir, "other").is_err());
    }
    #[test]
    #[ignore = "requires the two pinned archives, never accesses a microphone"]
    fn offline_pack_cycle() {
        let root = std::env::temp_dir().join(format!("exavier-test-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        install(
            &root,
            fs::read(".build/speech.zip").unwrap(),
            fs::read(".build/english.zip").unwrap(),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(info(&root)["installed"], true);
        let r = Recognizer::load(&root).unwrap();
        let (words, _) = r.process(&[0; 1600]);
        assert!(words.is_empty());
        drop(r);
        remove(&root).unwrap();
        assert_eq!(info(&root)["installed"], false);
        fs::remove_dir(&root).unwrap();
    }
}
