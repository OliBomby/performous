//! Optional desktop video decoding in an isolated FFmpeg subprocess.
//!
//! The application does not link to FFmpeg or call native codec APIs. Install
//! `ffmpeg` and `ffprobe` on `PATH`, or provide their executable paths through
//! [`VideoDecoder::open_with_tools`]. This keeps codec crashes outside the game
//! process while retaining the broad format support of FFmpeg.

use std::{
    ffi::OsString,
    io::{self, BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Command, Output, Stdio},
    sync::mpsc,
    thread::JoinHandle,
    time::Duration,
};

/// Metadata needed to address decoded video frames on the song timeline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoInfo {
    pub width: u32,
    pub height: u32,
    pub frames_per_second: f64,
    pub duration_seconds: Option<f64>,
}

/// One tightly packed RGBA frame, with its presentation timestamp in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub timestamp: f64,
    pub rgba: Vec<u8>,
}

/// Executable paths used for the isolated FFmpeg tools.
#[derive(Clone, Debug)]
pub struct VideoToolchain {
    pub ffmpeg: OsString,
    pub ffprobe: OsString,
}

impl Default for VideoToolchain {
    fn default() -> Self {
        Self {
            ffmpeg: resolve_tool("ffmpeg", "PERFORMOUS_FFMPEG"),
            ffprobe: resolve_tool("ffprobe", "PERFORMOUS_FFPROBE"),
        }
    }
}

/// Resolve an explicitly configured executable, then the trusted packaged
/// `tools/` directory beside the application, then PATH. PATH is searched
/// directly so Windows does not implicitly search the current working directory.
pub(crate) fn resolve_tool(name: &str, override_variable: &str) -> OsString {
    let exe_suffix = if cfg!(windows) { ".exe" } else { "" };
    let filename = format!("{name}{exe_suffix}");
    let executable = std::env::current_exe()
        .or_else(|_| std::env::current_dir().map(|directory| directory.join("performous")))
        .ok();
    let override_path = std::env::var_os(override_variable);
    let path = std::env::var_os("PATH");
    resolve_tool_from(
        &filename,
        override_path.as_deref(),
        executable.as_deref(),
        path.as_deref(),
    )
    .into_os_string()
}

fn resolve_tool_from(
    filename: &str,
    override_path: Option<&std::ffi::OsStr>,
    executable: Option<&Path>,
    path: Option<&std::ffi::OsStr>,
) -> PathBuf {
    if let Some(path) = override_path {
        return PathBuf::from(path);
    }
    let packaged = executable
        .and_then(Path::parent)
        .map(|directory| directory.join("tools").join(filename));
    if let Some(path) = packaged.as_ref().filter(|path| path.is_file()) {
        return path.clone();
    }
    if let Some(path) = path {
        for directory in std::env::split_paths(path).filter(|path| !path.as_os_str().is_empty()) {
            let candidate = directory.join(filename);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    // Keep a path-qualified failure target so Windows cannot fall back to its
    // implicit current-directory search when the executable is absent.
    packaged.unwrap_or_else(|| PathBuf::from(filename))
}

#[derive(Debug)]
pub enum VideoError {
    Unavailable(String),
    Spawn(String),
    Probe(String),
    InvalidMetadata(String),
    Decode(String),
    InvalidTimestamp(f64),
}

impl std::fmt::Display for VideoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(message) => write!(f, "video support unavailable: {message}"),
            Self::Spawn(message) => write!(f, "could not start video tool: {message}"),
            Self::Probe(message) => write!(f, "could not read video metadata: {message}"),
            Self::InvalidMetadata(message) => write!(f, "invalid video metadata: {message}"),
            Self::Decode(message) => write!(f, "video decode failed: {message}"),
            Self::InvalidTimestamp(timestamp) => write!(f, "invalid video timestamp: {timestamp}"),
        }
    }
}
impl std::error::Error for VideoError {}

/// Sequential frame reader with timestamp-based seeking.
///
/// Frames are decoded on demand from an FFmpeg child process. Requests that
/// jump backwards or more than four seconds ahead restart decoding near the
/// requested timestamp, matching the desktop game's background-video use.
pub struct VideoDecoder {
    path: PathBuf,
    tools: VideoToolchain,
    info: VideoInfo,
    child: Option<Child>,
    stdout: Option<ChildStdout>,
    timestamps: Option<mpsc::Receiver<f64>>,
    stderr_reader: Option<JoinHandle<()>>,
    start_time: f64,
    pending: Option<VideoFrame>,
    current: Option<VideoFrame>,
    last_request: f64,
}

impl VideoDecoder {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, VideoError> {
        Self::open_with_tools(path, VideoToolchain::default())
    }

    pub fn open_with_tools(
        path: impl AsRef<Path>,
        tools: VideoToolchain,
    ) -> Result<Self, VideoError> {
        let path = path.as_ref().to_path_buf();
        if !path.is_file() {
            return Err(VideoError::Probe(format!(
                "file does not exist: {}",
                path.display()
            )));
        }
        let info = probe(&path, &tools)?;
        let mut decoder = Self {
            path,
            tools,
            info,
            child: None,
            stdout: None,
            timestamps: None,
            stderr_reader: None,
            start_time: 0.0,
            pending: None,
            current: None,
            last_request: 0.0,
        };
        decoder.restart(0.0)?;
        Ok(decoder)
    }

    pub fn info(&self) -> VideoInfo {
        self.info
    }

    /// Decode exactly the next frame in presentation order without advancing
    /// to a requested song time. This is the worker-side sequential read seam.
    pub fn next_frame(&mut self) -> Result<Option<VideoFrame>, VideoError> {
        self.read_frame()
    }

    /// Return the newest frame with a timestamp at or before `timestamp`.
    /// A returned frame remains valid until the next call that mutates this decoder.
    pub fn frame_at(&mut self, timestamp: f64) -> Result<Option<&VideoFrame>, VideoError> {
        if !timestamp.is_finite() || timestamp < 0.0 {
            return Err(VideoError::InvalidTimestamp(timestamp));
        }
        if self
            .info
            .duration_seconds
            .is_some_and(|duration| timestamp > duration)
        {
            return Ok(self.current.as_ref());
        }
        let latest = self
            .current
            .as_ref()
            .map_or(self.start_time, |frame| frame.timestamp);
        if timestamp < self.last_request || timestamp > latest + 4.0 {
            self.restart(timestamp)?;
        }
        self.last_request = timestamp;

        loop {
            if self.pending.is_none() {
                self.pending = self.read_frame()?;
                if self.pending.is_none() {
                    break;
                }
            }
            if self
                .pending
                .as_ref()
                .is_some_and(|frame| frame.timestamp <= timestamp)
            {
                self.current = self.pending.take();
            } else {
                break;
            }
        }
        Ok(self.current.as_ref())
    }

    pub fn seek(&mut self, timestamp: f64) -> Result<(), VideoError> {
        if !timestamp.is_finite() || timestamp < 0.0 {
            return Err(VideoError::InvalidTimestamp(timestamp));
        }
        self.restart(timestamp)?;
        self.last_request = timestamp;
        Ok(())
    }

    fn restart(&mut self, timestamp: f64) -> Result<(), VideoError> {
        self.close_child();
        // Decode from a short lead-in so frame_at can return the prior frame
        // when the requested time falls between presentation timestamps.
        let decode_start = (timestamp - 1.0).max(0.0);
        let mut command = Command::new(&self.tools.ffmpeg);
        command.args([
            OsString::from("-v"),
            OsString::from("info"),
            OsString::from("-nostdin"),
        ]);
        if decode_start > 0.0 {
            command.args([
                OsString::from("-ss"),
                OsString::from(format!("{decode_start:.6}")),
            ]);
        }
        let child = command
            .arg("-i")
            .arg(&self.path)
            .args(["-vf", "showinfo"])
            .args([
                "-an", "-sn", "-dn", "-vsync", "0", "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| map_spawn(&self.tools.ffmpeg, error))?;
        let mut child = child;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| VideoError::Spawn("ffmpeg stdout was not piped".into()))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| VideoError::Spawn("ffmpeg stderr was not piped".into()))?;
        let (timestamp_tx, timestamp_rx) = mpsc::sync_channel(64);
        let stderr_reader = std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                if let Some(timestamp) = parse_showinfo_timestamp(&line)
                    && timestamp_tx.send(timestamp).is_err()
                {
                    break;
                }
            }
        });
        self.child = Some(child);
        self.stdout = Some(stdout);
        self.timestamps = Some(timestamp_rx);
        self.stderr_reader = Some(stderr_reader);
        self.start_time = decode_start;
        self.pending = None;
        self.current = None;
        Ok(())
    }

    fn read_frame(&mut self) -> Result<Option<VideoFrame>, VideoError> {
        let expected = frame_byte_len(self.info.width, self.info.height)?;
        let Some(stdout) = self.stdout.as_mut() else {
            return Ok(None);
        };
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(expected)
            .map_err(|error| VideoError::Decode(format!("frame allocation failed: {error}")))?;
        rgba.resize(expected, 0);
        match stdout.read(&mut rgba[..1]) {
            Ok(0) => {
                self.close_child();
                Ok(None)
            }
            Ok(_) => {
                stdout.read_exact(&mut rgba[1..]).map_err(|error| {
                    VideoError::Decode(format!("truncated RGBA frame: {error}"))
                })?;
                let timestamps = self
                    .timestamps
                    .as_ref()
                    .ok_or_else(|| VideoError::Decode("missing FFmpeg timestamp stream".into()))?;
                let timestamp = self.start_time
                    + timestamps
                        .recv_timeout(Duration::from_secs(5))
                        .map_err(|error| {
                            VideoError::Decode(format!("waiting for frame timestamp: {error}"))
                        })?;
                Ok(Some(VideoFrame {
                    width: self.info.width,
                    height: self.info.height,
                    timestamp,
                    rgba,
                }))
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => self.read_frame(),
            Err(error) => Err(VideoError::Decode(error.to_string())),
        }
    }

    fn close_child(&mut self) {
        self.stdout = None;
        self.timestamps = None;
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(reader) = self.stderr_reader.take() {
            let _ = reader.join();
        }
    }
}

fn parse_showinfo_timestamp(line: &str) -> Option<f64> {
    if !line.contains(" n:") {
        return None;
    }
    let value = line
        .split_whitespace()
        .find_map(|field| field.strip_prefix("pts_time:"))?;
    let timestamp = value.parse::<f64>().ok()?;
    timestamp.is_finite().then_some(timestamp)
}

impl Drop for VideoDecoder {
    fn drop(&mut self) {
        self.close_child();
    }
}

fn probe(path: &Path, tools: &VideoToolchain) -> Result<VideoInfo, VideoError> {
    let mut command = Command::new(&tools.ffprobe);
    command
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height,avg_frame_rate:format=duration",
            "-of",
            "default=noprint_wrappers=1",
        ])
        .arg(path)
        .stdin(Stdio::null());
    let output =
        run_bounded_probe(&mut command, 64 * 1024, Duration::from_secs(10)).map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                map_spawn(&tools.ffprobe, error)
            } else {
                VideoError::Probe(error.to_string())
            }
        })?;
    if !output.status.success() {
        return Err(VideoError::Probe(format!(
            "ffprobe exited with status {}",
            output.status
        )));
    }
    let output = String::from_utf8_lossy(&output.stdout);
    let fields = output
        .lines()
        .filter_map(|line| line.split_once('='))
        .collect::<std::collections::HashMap<_, _>>();
    let parse_u32 = |key| fields.get(key).and_then(|value| value.parse::<u32>().ok());
    let width = parse_u32("width")
        .ok_or_else(|| VideoError::InvalidMetadata("missing video width".into()))?;
    let height = parse_u32("height")
        .ok_or_else(|| VideoError::InvalidMetadata("missing video height".into()))?;
    let fps = fields
        .get("avg_frame_rate")
        .and_then(|value| parse_rate(value))
        .filter(|rate| rate.is_finite() && *rate > 0.0)
        .unwrap_or(25.0);
    let duration_seconds = fields
        .get("duration")
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value >= 0.0);
    frame_byte_len(width, height)?;
    Ok(VideoInfo {
        width,
        height,
        frames_per_second: fps,
        duration_seconds,
    })
}

/// Run a short metadata command with bounded stdout and a hard wall-clock
/// deadline. Stdout is drained on a reader thread so a full pipe cannot stall
/// the child while the caller waits; only `max_stdout + 1` bytes are retained.
pub(crate) fn run_bounded_probe(
    command: &mut Command,
    max_stdout: usize,
    timeout: Duration,
) -> io::Result<Output> {
    let retained_limit = max_stdout
        .checked_add(1)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "stdout limit overflow"))?;
    let deadline = std::time::Instant::now()
        .checked_add(timeout)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "probe timeout overflow"))?;
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command.spawn()?;
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(io::Error::new(
            io::ErrorKind::BrokenPipe,
            "probe stdout was not piped",
        ));
    };
    let (sender, receiver) = mpsc::sync_channel(1);
    let reader = std::thread::Builder::new()
        .name("media-probe-stdout".into())
        .spawn(move || {
            let result = (|| {
                let mut output = Vec::new();
                output.try_reserve_exact(retained_limit).map_err(|error| {
                    io::Error::other(format!("cannot reserve probe output: {error}"))
                })?;
                let mut reader = BufReader::new(stdout);
                let mut buffer = [0_u8; 8192];
                loop {
                    let count = reader.read(&mut buffer)?;
                    if count == 0 {
                        break;
                    }
                    let retained = count.min(retained_limit.saturating_sub(output.len()));
                    output.extend_from_slice(&buffer[..retained]);
                }
                Ok(output)
            })();
            let _ = sender.send(result);
        });
    let _reader = match reader {
        Ok(reader) => reader,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
    };

    let mut collected = None;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        }
        match receiver.try_recv() {
            Ok(Err(error)) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
            Ok(Ok(output)) => collected = Some(output),
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(io::Error::other("probe stdout reader stopped"));
            }
        }
        let now = std::time::Instant::now();
        if now >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "metadata probe exceeded its time limit",
            ));
        }
        std::thread::sleep((deadline - now).min(Duration::from_millis(10)));
    };
    let remaining = deadline.saturating_duration_since(std::time::Instant::now());
    let stdout = if let Some(output) = collected {
        output
    } else {
        receiver.recv_timeout(remaining).map_err(|error| {
            let _ = child.kill();
            let _ = child.wait();
            match error {
                mpsc::RecvTimeoutError::Timeout => io::Error::new(
                    io::ErrorKind::TimedOut,
                    "timed out reading metadata probe output",
                ),
                mpsc::RecvTimeoutError::Disconnected => {
                    io::Error::other("probe stdout reader stopped")
                }
            }
        })??
    };
    if stdout.len() > max_stdout {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "metadata probe output exceeded its size limit",
        ));
    }
    Ok(Output {
        status,
        stdout,
        stderr: Vec::new(),
    })
}

fn parse_rate(value: &str) -> Option<f64> {
    if let Some((numerator, denominator)) = value.split_once('/') {
        let numerator = numerator.parse::<f64>().ok()?;
        let denominator = denominator.parse::<f64>().ok()?;
        (denominator != 0.0).then_some(numerator / denominator)
    } else {
        value.parse().ok()
    }
}

fn frame_byte_len(width: u32, height: u32) -> Result<usize, VideoError> {
    const MAX_FRAME_BYTES: u64 = 256 * 1024 * 1024;
    let length = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|pixels| pixels.checked_mul(4))
        .and_then(|bytes| usize::try_from(bytes).ok());
    length
        .filter(|length| *length > 0 && (*length as u64) <= MAX_FRAME_BYTES)
        .ok_or_else(|| {
            VideoError::InvalidMetadata(
                "frame dimensions are zero or exceed the 256 MiB frame limit".into(),
            )
        })
}

fn map_spawn(executable: &OsString, error: io::Error) -> VideoError {
    let message = format!("{}: {error}", PathBuf::from(executable).display());
    if error.kind() == io::ErrorKind::NotFound {
        VideoError::Unavailable(message)
    } else {
        VideoError::Spawn(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    #[test]
    fn resolves_override_then_packaged_tool_then_path_without_cwd_search() {
        let root = std::env::temp_dir().join(format!(
            "performous-tool-resolution-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let app = root.join("app with spaces");
        let tools = app.join("tools");
        let path_dir = root.join("path");
        let cwd = root.join("cwd");
        std::fs::create_dir_all(&tools).expect("create bundled tools directory");
        std::fs::create_dir_all(&path_dir).expect("create PATH directory");
        std::fs::create_dir_all(&cwd).expect("create working directory");
        let executable = app.join("performous.exe");
        let bundled = tools.join("ffprobe.exe");
        let on_path = path_dir.join("ffprobe.exe");
        let in_cwd = cwd.join("ffprobe.exe");
        for file in [&bundled, &on_path, &in_cwd] {
            File::create(file).expect("create tool stand-in");
        }

        assert_eq!(
            resolve_tool_from(
                "ffprobe.exe",
                Some(std::ffi::OsStr::new("C:/custom/ffprobe.exe")),
                Some(&executable),
                Some(path_dir.as_os_str())
            ),
            PathBuf::from("C:/custom/ffprobe.exe")
        );
        assert_eq!(
            resolve_tool_from(
                "ffprobe.exe",
                None,
                Some(&executable),
                Some(path_dir.as_os_str())
            ),
            bundled
        );
        std::fs::remove_file(&bundled).expect("remove bundled stand-in");
        assert_eq!(
            resolve_tool_from(
                "ffprobe.exe",
                None,
                Some(&executable),
                Some(path_dir.as_os_str())
            ),
            on_path
        );
        assert_ne!(
            resolve_tool_from("ffprobe.exe", None, Some(&executable), None),
            in_cwd
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn parses_common_frame_rate_forms() {
        assert_eq!(parse_rate("30000/1001"), Some(30000.0 / 1001.0));
        assert_eq!(parse_rate("25"), Some(25.0));
        assert_eq!(parse_rate("0/0"), None);
    }

    #[test]
    fn rejects_dimensions_that_overflow_frame_size() {
        assert!(frame_byte_len(1920, 1080).is_ok());
        assert!(frame_byte_len(u32::MAX, u32::MAX).is_err());
        assert!(frame_byte_len(0, 10).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn bounded_probe_times_out_and_reaps_child() {
        let start = std::time::Instant::now();
        let error = run_bounded_probe(
            Command::new("sh").arg("-c").arg("exec sleep 5"),
            1024,
            Duration::from_millis(50),
        )
        .expect_err("probe should hit its deadline");
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[cfg(unix)]
    #[test]
    fn bounded_probe_rejects_excess_output() {
        let error = run_bounded_probe(
            Command::new("sh").arg("-c").arg("printf '0123456789'"),
            4,
            Duration::from_secs(1),
        )
        .expect_err("probe output should exceed its limit");
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn missing_ffprobe_is_reported_as_optional_backend_unavailable() {
        let path = std::env::temp_dir().join("performous-video-empty-test-file");
        File::create(&path).expect("create empty test file");
        let tools = VideoToolchain {
            ffmpeg: OsString::from("ffmpeg"),
            ffprobe: OsString::from("performous-missing-ffprobe-for-test"),
        };
        assert!(matches!(
            VideoDecoder::open_with_tools(&path, tools),
            Err(VideoError::Unavailable(_))
        ));
        let _ = std::fs::remove_file(path);
    }

    #[cfg(unix)]
    #[test]
    fn subprocess_decoder_delivers_timestamped_rgba_and_restarts_on_backward_seek() {
        use std::os::unix::fs::PermissionsExt;

        let unique = format!("performous-video-test-{}", std::process::id());
        let dir = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&dir).expect("create video test directory");
        let input = dir.join("input.mkv");
        File::create(&input).expect("create input placeholder");
        let ffprobe = dir.join("ffprobe");
        std::fs::write(
            &ffprobe,
            "#!/bin/sh\nprintf 'width=2\\nheight=1\\navg_frame_rate=2/1\\nduration=2.0\\n'\n",
        )
        .expect("write ffprobe stand-in");
        let ffmpeg = dir.join("ffmpeg");
        std::fs::write(
            &ffmpeg,
            "#!/bin/sh\ni=0\nfor timestamp in 0 0.5 1 1.5; do\n  printf '[Parsed_showinfo_0 @ 0x0] n: %s pts_time:%s\\n' \"$i\" \"$timestamp\" >&2\n  dd if=/dev/zero bs=8 count=1 2>/dev/null\n  i=$((i + 1))\ndone\n",
        )
        .expect("write ffmpeg stand-in");
        for executable in [&ffprobe, &ffmpeg] {
            let mut permissions = std::fs::metadata(executable)
                .expect("read tool metadata")
                .permissions();
            permissions.set_mode(0o755);
            std::fs::set_permissions(executable, permissions).expect("make tool executable");
        }
        let tools = VideoToolchain {
            ffmpeg: ffmpeg.into_os_string(),
            ffprobe: ffprobe.into_os_string(),
        };
        let mut decoder = VideoDecoder::open_with_tools(&input, tools).expect("open mock video");
        let frame = decoder
            .frame_at(0.6)
            .expect("decode forward")
            .expect("frame available");
        assert_eq!(frame.timestamp, 0.5);
        assert_eq!(frame.rgba, vec![0; 8]);
        let frame = decoder
            .frame_at(0.1)
            .expect("seek backward")
            .expect("frame available");
        assert_eq!(frame.timestamp, 0.0);
        drop(decoder);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn parses_ffmpeg_showinfo_pts() {
        assert_eq!(
            parse_showinfo_timestamp(
                "[Parsed_showinfo_0 @ 0x0] n: 12 pts: 375 pts_time:0.375 pos: 100"
            ),
            Some(0.375)
        );
        assert_eq!(
            parse_showinfo_timestamp("configuration pts_time:0.000000"),
            None
        );
    }

    #[test]
    fn real_ffmpeg_vfr_smoke_test_when_tools_are_installed() {
        let available = ["ffmpeg", "ffprobe"].into_iter().all(|tool| {
            Command::new(tool)
                .arg("-version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
        });
        if !available {
            return;
        }
        let path =
            std::env::temp_dir().join(format!("performous-video-vfr-{}.mkv", std::process::id()));
        let status = Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=c=red:s=16x16:r=8:d=1",
                "-vf",
                "select='eq(n,0)+eq(n,1)+eq(n,3)+eq(n,7)'",
                "-fps_mode",
                "vfr",
                "-c:v",
                "ffv1",
                "-y",
            ])
            .arg(&path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .expect("run installed ffmpeg");
        assert!(
            status.success(),
            "ffmpeg could not generate the smoke-test clip"
        );
        let mut decoder = VideoDecoder::open(&path).expect("open FFmpeg generated clip");
        assert_eq!((decoder.info().width, decoder.info().height), (16, 16));
        let frame = decoder
            .frame_at(0.3)
            .expect("decode VFR frame")
            .expect("frame available");
        assert!(
            (frame.timestamp - 0.125).abs() < 0.02,
            "expected preceding VFR frame at 0.125 seconds, got {}",
            frame.timestamp
        );
        assert_eq!(frame.rgba.len(), 16 * 16 * 4);
        decoder.seek(0.7).expect("seek VFR clip");
        let frame = decoder
            .frame_at(0.7)
            .expect("decode after seek")
            .expect("frame available after seek");
        assert!(
            (frame.timestamp - 0.375).abs() < 0.02,
            "expected absolute post-seek timestamp 0.375 seconds, got {}",
            frame.timestamp
        );
        let _ = std::fs::remove_file(path);
    }
}
