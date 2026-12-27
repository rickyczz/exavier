// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional FFmpeg pack, installed only on request. Inputs come from native
//! file pickers. The renderer cannot pass a path, executable, filter or URL.
use crate::{
    download::{download, running, verify},
    shell::{send, Event},
};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, BufRead, BufReader, Cursor, Read, Write},
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

const ARCHIVE:&str="/packages/d9/07/73b19acba7237928a8199c5526d9370b842bf51db457c4cbe835d7d2b9cd/imageio_ffmpeg-0.8.2-py3-none-win_amd64.whl";
const ARCHIVE_SIZE: usize = 38_893_844;
const HASH: &str = "c5d528e1daa9c17c71d7a600c31e1a0983ca739a20dd014159b2b7431b0b1ea7";
const MEMBER: &str = "imageio_ffmpeg/binaries/ffmpeg-win-x86_64-v9.0.2.exe";
const BIN_HASH: &str = "3256173f3f8bffd7df12227c68adf68025edb1832273a9530688a7bb1ed8edec";
const SIZE: u64 = 105_423_872;
const ENGINE: &str = "ffmpeg-9.0.2.exe";
const CREATE_NO_WINDOW: u32 = 0x08000000;
fn progress(n: usize) {
    send(Event::Data(
        "encoder",
        json!({"downloading":true,"bytes":ARCHIVE_SIZE,"received":n}),
    ))
}
pub fn info(dir: &Path) -> Value {
    let meta = dir.join(ENGINE).symlink_metadata().ok();
    json!({"installed":meta.as_ref().is_some_and(|m|m.is_file()&&m.len()==SIZE),"exists":meta.is_some(),"bytes":ARCHIVE_SIZE,"size":SIZE})
}
pub fn remove(dir: &Path) -> Result<()> {
    let file = dir.join(ENGINE);
    if file.exists() {
        ensure!(
            file.symlink_metadata()?.is_file(),
            "Unexpected encoder path."
        );
        fs::remove_file(file)?
    }
    Ok(())
}
struct TempFile(PathBuf);
impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn install(dir: &Path, bytes: Vec<u8>, stop: &AtomicBool) -> Result<()> {
    running(stop)?;
    verify(&bytes, HASH)?;
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    archive.validate_header_consistency()?;
    let mut source = archive.by_name(MEMBER)?;
    ensure!(
        source.size() == SIZE && !source.is_symlink(),
        "Unexpected encoder file."
    );
    let stage = dir.join(format!("encoder-{}.part", std::process::id()));
    let mut out = fs::File::create_new(&stage)?;
    let temp = TempFile(stage);
    let mut digest = Sha256::new();
    let mut buf = vec![0; 128 * 1024];
    let mut remaining = SIZE;
    loop {
        running(stop)?;
        let n = source.read(&mut buf)?;
        if n == 0 {
            break;
        }
        remaining = remaining
            .checked_sub(n as u64)
            .context("Unexpected package size.")?;
        digest.update(&buf[..n]);
        out.write_all(&buf[..n])?;
    }
    ensure!(
        remaining == 0 && format!("{:x}", digest.finalize()) == BIN_HASH,
        "The encoder did not pass verification."
    );
    out.sync_all()?;
    drop(out);
    running(stop)?;
    ensure!(
        !dir.join(ENGINE).exists(),
        "Remove the existing encoder first."
    );
    fs::rename(&temp.0, dir.join(ENGINE))?;
    Ok(())
}
fn verified(dir: &Path) -> Result<fs::File> {
    let exe = dir.join(ENGINE);
    ensure!(
        exe.symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.file_attributes() & 0x400 == 0 && m.len() == SIZE),
        "Download the video converter first."
    );
    // Hold a sharing restriction until the process starts.
    let mut file = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .custom_flags(0x00200000)
        .open(exe)?;
    let meta = file.metadata()?;
    ensure!(
        meta.is_file() && meta.file_attributes() & 0x400 == 0 && meta.len() == SIZE,
        "Unexpected encoder file."
    );
    let mut digest = Sha256::new();
    let copied = io::copy(&mut (&mut file).take(SIZE + 1), &mut digest)?;
    ensure!(copied == SIZE, "Unexpected encoder size.");
    ensure!(
        format!("{:x}", digest.finalize()) == BIN_HASH,
        "Remove the changed encoder and download it again."
    );
    Ok(file)
}
pub struct Job {
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}
impl Job {
    fn start(body: impl FnOnce(Arc<AtomicBool>) + Send + 'static) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        let handle = Some(thread::spawn(move || body(cancel)));
        Self { stop, handle }
    }
    pub fn cancel(&self) {
        self.stop.store(true, Ordering::Release);
    }
    pub fn join(mut self) {
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel();
    }
}
pub fn fetch(dir: PathBuf) -> Job {
    Job::start(move |stop| {
        progress(0);
        let result = download(
            "files.pythonhosted.org",
            ARCHIVE,
            ARCHIVE_SIZE,
            0,
            &stop,
            progress,
        )
        .and_then(|bytes| {
            progress(ARCHIVE_SIZE);
            install(&dir, bytes, &stop)
        });
        let mut v = info(&dir);
        if let Err(e) = result {
            v["error"] = json!(format!("{e:#}"));
        }
        send(Event::Data("encoder", v));
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub format: String,
    width: u32,
    quality: u32,
    seconds: u32,
    start: u32,
    mute: bool,
}
impl Options {
    pub fn parse(v: &Value) -> Result<Self> {
        let format = v["format"].as_str().unwrap_or("mp4");
        ensure!(
            matches!(format, "mp4" | "webm" | "gif"),
            "Unsupported export format."
        );
        let width = v["width"].as_u64().unwrap_or(1280);
        ensure!(
            matches!(width, 320 | 480 | 640 | 854 | 1280 | 1920 | 2560 | 3840),
            "Invalid video dimensions."
        );
        let seconds = v["seconds"].as_u64().unwrap_or(0);
        let start = v["start"].as_u64().unwrap_or(0);
        ensure!(
            start <= 86400 && seconds <= 86400,
            "Select a time within 24 hours."
        );
        let gif = format == "gif";
        Ok(Self {
            format: format.into(),
            width: if gif { width.min(854) } else { width } as u32,
            quality: v["quality"].as_u64().unwrap_or(24).clamp(18, 36) as u32,
            seconds: if gif {
                if seconds == 0 {
                    10
                } else {
                    seconds.min(60)
                }
            } else {
                seconds
            } as u32,
            start: start as u32,
            mute: gif || v["mute"] == true,
        })
    }
}
fn demuxer(input: &Path) -> Result<&'static str> {
    match input
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "mov" | "mp4" | "m4v" => Ok("mov"),
        "webm" | "mkv" => Ok("matroska"),
        "avi" => Ok("avi"),
        _ => bail!("Choose a local MP4, MOV, M4V, WebM, MKV or AVI video."),
    }
}
fn validate_paths(input: &Path, output: &Path, opt: &Options) -> Result<()> {
    demuxer(input)?;
    for p in [input, output] {
        let s = p.to_string_lossy();
        ensure!(
            p.is_absolute() && !s.starts_with('\\') && s.matches(':').count() == 1,
            "Choose a local file on a drive."
        );
    }
    ensure!(
        output
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case(std::ffi::OsStr::new(&opt.format))),
        "Choose a .{} file.",
        opt.format
    );
    ensure!(
        !input.as_os_str().eq_ignore_ascii_case(output.as_os_str())
            && !(output.exists() && input.canonicalize()? == output.canonicalize()?),
        "Choose a different name to keep the original."
    );
    ensure!(input.is_file(), "Choose a video file.");
    Ok(())
}
fn convert(
    dir: &Path,
    input: &Path,
    output: &Path,
    opt: &Options,
    cancel: &AtomicBool,
) -> Result<()> {
    validate_paths(input, output, opt)?;
    let lock = verified(dir)?;
    let dest = output.parent().context("Choose a destination.")?;
    let partial = dest.join(format!(
        "Exavier-{}-export.{}",
        std::process::id(),
        opt.format
    ));
    ensure!(
        !partial.exists() && partial != output,
        "Choose another location for this export."
    );
    let temp = TempFile(partial);
    let mut command = Command::new(dir.join(ENGINE));
    command
        .current_dir(dir)
        .env_remove("FFREPORT")
        .env_remove("AV_LOG_FORCE_COLOR")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .args([
            "-n",
            "-hide_banner",
            "-nostdin",
            "-loglevel",
            "error",
            "-progress",
            "pipe:1",
            "-protocol_whitelist",
            "file",
            "-threads",
            "4",
            "-f",
            demuxer(input)?,
        ]);
    if opt.start > 0 {
        command.arg("-ss").arg(opt.start.to_string());
    }
    command.arg("-i").arg(input).args([
        "-map",
        "0:v:0",
        "-map_metadata",
        "-1",
        "-map_chapters",
        "-1",
        "-sn",
        "-dn",
    ]);
    if opt.seconds > 0 {
        command.arg("-t").arg(opt.seconds.to_string());
    }
    if opt.mute {
        command.arg("-an");
    } else {
        command.args(["-map", "0:a:0?"]);
    }
    let size = format!(
        "scale=w='trunc(min(iw,{})/2)*2':h=-2:flags=lanczos",
        opt.width
    );
    if opt.format == "gif" {
        command.args(["-vf",&format!("fps=12,{size},split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer"),"-loop","0"]);
    } else {
        command.args(["-vf", &size, "-threads", "4", "-pix_fmt", "yuv420p"]);
        if opt.format == "webm" {
            command.args([
                "-c:v",
                "libvpx-vp9",
                "-crf",
                &(opt.quality + 7).to_string(),
                "-b:v",
                "0",
                "-row-mt",
                "1",
                "-speed",
                "4",
                "-c:a",
                "libopus",
            ]);
        } else {
            command.args([
                "-c:v",
                "libx264",
                "-crf",
                &opt.quality.to_string(),
                "-preset",
                "veryfast",
                "-movflags",
                "+faststart",
                "-c:a",
                "aac",
            ]);
        }
    }
    command.arg(&temp.0);
    running(cancel)?;
    let mut child = command
        .spawn()
        .context("Windows could not start the video encoder.")?;
    drop(lock);
    let stdout = child.stdout.take().context("Encoder startup failed.")?;
    let log = thread::spawn(move || {
        let mut bytes = 0u64;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(n) = line.strip_prefix("total_size=") {
                bytes = n.parse().unwrap_or(0);
            }
            if let Some(time) = line.strip_prefix("out_time_us=") {
                let seconds = time.parse::<u64>().unwrap_or(0) / 1_000_000;
                send(Event::Data(
                    "video",
                    json!({"busy":true,"elapsed":seconds,"size":bytes}),
                ));
            }
        }
    });
    let start = Instant::now();
    let status = loop {
        if cancel.load(Ordering::Acquire) || start.elapsed() > Duration::from_secs(86_400) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = log.join();
            bail!("Export stopped.");
        }
        match child.try_wait() {
            Ok(Some(code)) => break code,
            Ok(None) => thread::sleep(Duration::from_millis(95)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e.into());
            }
        }
    };
    let _ = log.join();
    ensure!(
        status.success() && temp.0.metadata().is_ok_and(|m| m.len() > 120),
        "Video export failed. Check the selected time, input codec and free space."
    );
    running(cancel)?;
    fs::rename(&temp.0, output)
        .context("Unable to save the new video. Close any app using the destination.")?;
    Ok(())
}
pub fn export(dir: PathBuf, input: PathBuf, output: PathBuf, opt: Options) -> Job {
    Job::start(move |stop| {
        send(Event::Data("video", json!({"busy":true})));
        let result = convert(&dir, &input, &output, &opt, &stop);
        let data = match result {
            Ok(()) => {
                json!({"done":true,"size":output.metadata().ok().map(|m|m.len()),"file":output.file_name().map(|s|s.to_string_lossy())})
            }
            Err(e) => json!({"error":format!("{e:#}")}),
        };
        send(Event::Data("video", data));
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restrict_export_inputs() {
        assert!(Options::parse(&json!({"format":"other"})).is_err());
        assert!(demuxer(Path::new("list.m3u8")).is_err());
        let gif = Options::parse(&json!({"format":"gif","width":1920,"seconds":240})).unwrap();
        assert!(gif.mute && gif.seconds <= 60 && gif.width <= 854);
        assert!(validate_paths(
            Path::new("https://example.com/a.mp4"),
            Path::new("x.gif"),
            &gif
        )
        .is_err());
    }
    #[test]
    #[ignore = "Uses the verified local wheel and creates a silent test card in a private temp directory."]
    fn offline_video_cycle() -> Result<()> {
        let root = std::env::temp_dir().join(format!("Exavier-test-video-{}", std::process::id()));
        fs::create_dir(&root)?;
        struct Dir(PathBuf);
        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _temp = Dir(root.clone());
        let cancel = AtomicBool::new(false);
        install(&root, fs::read(".build/current-video.zip")?, &cancel)?;
        assert_eq!(info(&root)["installed"], true);
        let input = root.join("Original with spaces.mp4");
        let _lock = verified(&root)?;
        let status = Command::new(root.join(ENGINE))
            .creation_flags(CREATE_NO_WINDOW)
            .current_dir(&root)
            .env_remove("FFREPORT")
            .args([
                "-hide_banner",
                "-nostdin",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=c=navy:s=160x90:r=12:d=0.75",
                "-an",
                "-c:v",
                "libx264",
                "-threads",
                "1",
            ])
            .arg(&input)
            .status()?;
        drop(_lock);
        ensure!(status.success(), "Unable to create synthetic video");
        let original = fs::read(&input)?;
        for format in ["mp4", "webm", "gif"] {
            let out = root.join(format!("New video.{format}"));
            let opts = Options::parse(&json!({"format":format,"mute":true,"width":480}))?;
            convert(&root, &input, &out, &opts, &cancel)?;
            let data = fs::read(&out)?;
            println!("{format} · {} bytes", data.len());
            match format {
                "gif" => assert!(data.starts_with(b"GIF8")),
                "mp4" => assert_eq!(&data[4..8], b"ftyp"),
                "webm" => assert!(data.starts_with(&[0x1a, 0x45, 0xdf, 0xa3])),
                _ => unreachable!(),
            }
        }
        assert_eq!(original, fs::read(&input)?);
        remove(&root)?;
        assert_eq!(info(&root)["installed"], false);
        Ok(())
    }
}
