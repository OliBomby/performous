//! Optional webcam capture through an isolated FFmpeg subprocess.
//!
//! This avoids native camera-library bindings in the application. FFmpeg must
//! be installed with the platform input module: V4L2 on Linux, AVFoundation on
//! macOS, or DirectShow on Windows. The OS camera driver is still required.

#[cfg(target_os = "linux")]
use std::{fs, path::Path};

use std::{
    io::{self, Read},
    path::PathBuf,
    process::{Child, ChildStdout, Command, Stdio},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub const FRAME_WIDTH: u32 = 640;
pub const FRAME_HEIGHT: u32 = 480;
const FRAME_RATE: u32 = 30;
const FRAME_QUEUE_SIZE: usize = 2;
const STARTUP_TIMEOUT: Duration = Duration::from_secs(5);

/// A camera as reported by the active FFmpeg input backend.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WebcamDevice {
    /// Opaque id accepted by [`Webcam::open_device`].
    pub id: String,
    /// Display name suitable for the camera picker.
    pub name: String,
}

/// One RGBA webcam frame. The timestamp is when the frame reached this process.
#[derive(Clone, Debug)]
pub struct CamFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub captured_at: Instant,
    pub sequence: u64,
}

#[derive(Debug)]
pub enum WebcamError {
    Unavailable(String),
    Unsupported(String),
    NoDevices,
    DeviceNotFound(String),
    Spawn(String),
    Capture(String),
}

impl std::fmt::Display for WebcamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(error) => write!(f, "webcam support unavailable: {error}"),
            Self::Unsupported(error) => write!(f, "webcam backend unsupported: {error}"),
            Self::NoDevices => write!(f, "no webcam devices were found"),
            Self::DeviceNotFound(device) => write!(f, "webcam device not found: {device}"),
            Self::Spawn(error) => write!(f, "could not start webcam capture: {error}"),
            Self::Capture(error) => write!(f, "webcam capture failed: {error}"),
        }
    }
}
impl std::error::Error for WebcamError {}

#[derive(Clone, Debug)]
enum CaptureBackend {
    V4l2(PathBuf),
    AvFoundation(usize),
    DirectShow(String),
}

/// Asynchronous, bounded webcam capture.
pub struct Webcam {
    device: WebcamDevice,
    child: Child,
    receiver: Receiver<CamFrame>,
    first_frame: Option<CamFrame>,
    worker: Option<JoinHandle<()>>,
    alive: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
}

impl Webcam {
    /// Whether FFmpeg is installed and exposes the current platform camera input.
    pub fn enabled() -> bool {
        static SUPPORTED: OnceLock<bool> = OnceLock::new();
        *SUPPORTED.get_or_init(|| {
            current_backend_name()
                .and_then(|backend| ffmpeg_has_backend(backend).ok())
                .unwrap_or(false)
        })
    }

    /// Discover cameras with the platform's FFmpeg input module.
    pub fn list_devices() -> Result<Vec<WebcamDevice>, WebcamError> {
        let backend = current_backend_name()
            .ok_or_else(|| WebcamError::Unsupported(std::env::consts::OS.to_owned()))?;
        if !ffmpeg_has_backend(backend)? {
            return Err(WebcamError::Unsupported(format!(
                "FFmpeg was not built with {backend} input support"
            )));
        }
        #[cfg(target_os = "linux")]
        {
            return list_v4l2_devices();
        }
        #[cfg(target_os = "macos")]
        {
            let output = Command::new(crate::video::resolve_tool("ffmpeg", "PERFORMOUS_FFMPEG"))
                .args([
                    "-hide_banner",
                    "-f",
                    "avfoundation",
                    "-list_devices",
                    "true",
                    "-i",
                    "",
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .output()
                .map_err(|error| map_spawn("ffmpeg", error))?;
            return Ok(parse_avfoundation_devices(&String::from_utf8_lossy(
                &output.stderr,
            )));
        }
        #[cfg(target_os = "windows")]
        {
            let output = Command::new(crate::video::resolve_tool("ffmpeg", "PERFORMOUS_FFMPEG"))
                .args([
                    "-hide_banner",
                    "-list_devices",
                    "true",
                    "-f",
                    "dshow",
                    "-i",
                    "dummy",
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .output()
                .map_err(|error| map_spawn("ffmpeg", error))?;
            return Ok(parse_directshow_devices(&String::from_utf8_lossy(
                &output.stderr,
            )));
        }
        #[allow(unreachable_code)]
        Err(WebcamError::Unsupported(std::env::consts::OS.to_owned()))
    }

    /// Open a camera by its position in [`Self::list_devices`].
    pub fn open(index: usize) -> Result<Self, WebcamError> {
        let device = Self::list_devices()?
            .get(index)
            .cloned()
            .ok_or_else(|| WebcamError::DeviceNotFound(index.to_string()))?;
        Self::open_device(device)
    }

    /// Open a camera selected from [`Self::list_devices`].
    pub fn open_device(device: WebcamDevice) -> Result<Self, WebcamError> {
        let backend = current_backend_name()
            .ok_or_else(|| WebcamError::Unsupported(std::env::consts::OS.to_owned()))?;
        if !ffmpeg_has_backend(backend)? {
            return Err(WebcamError::Unsupported(format!(
                "FFmpeg was not built with {backend} input support"
            )));
        }
        let input = backend_device(&device)?;
        let mut last_error = None;
        for request_vga in [true, false] {
            let command = capture_command(&input, request_vga);
            match Self::spawn_capture(command, device.clone(), FRAME_WIDTH, FRAME_HEIGHT) {
                Ok(webcam) => return Ok(webcam),
                Err(error) => last_error = Some(error),
            }
        }
        Err(last_error.unwrap_or_else(|| WebcamError::Capture("could not start camera".into())))
    }

    /// Whether the camera worker is still receiving frames from its child.
    pub fn is_open(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }

    /// Compatibility with the C++ camera's `is_good` state check.
    pub fn is_good(&self) -> bool {
        self.is_open() && !self.is_paused()
    }

    pub fn device(&self) -> &WebcamDevice {
        &self.device
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Acquire)
    }

    /// Pausing suppresses delivery while capture continues, so resuming does not
    /// wait for camera initialization again.
    pub fn pause(&self, paused: bool) {
        self.paused.store(paused, Ordering::Release);
    }

    /// Take the newest available frame and discard older queued frames.
    pub fn try_frame(&mut self) -> Option<CamFrame> {
        if self.is_paused() {
            return None;
        }
        let mut latest = self.first_frame.take();
        while let Ok(frame) = self.receiver.try_recv() {
            latest = Some(frame);
        }
        latest
    }

    fn spawn_capture(
        mut command: Command,
        device: WebcamDevice,
        width: u32,
        height: u32,
    ) -> Result<Self, WebcamError> {
        let frame_bytes = frame_bytes(width, height)?;
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| map_spawn("ffmpeg", error))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| WebcamError::Spawn("stdout was not piped".into()))?;
        let (sender, receiver) = mpsc::sync_channel(FRAME_QUEUE_SIZE);
        let alive = Arc::new(AtomicBool::new(true));
        let paused = Arc::new(AtomicBool::new(false));
        let worker_alive = Arc::clone(&alive);
        let worker_paused = Arc::clone(&paused);
        let worker = thread::spawn(move || {
            capture_frames(
                stdout,
                sender,
                frame_bytes,
                width,
                height,
                worker_alive,
                worker_paused,
            );
        });
        match receiver.recv_timeout(STARTUP_TIMEOUT) {
            Ok(first_frame) => Ok(Self {
                device,
                child,
                receiver,
                first_frame: Some(first_frame),
                worker: Some(worker),
                alive,
                paused,
            }),
            Err(error) => {
                alive.store(false, Ordering::Release);
                let _ = child.kill();
                let _ = child.wait();
                let _ = worker.join();
                Err(WebcamError::Capture(format!(
                    "camera produced no frame before timeout: {error}"
                )))
            }
        }
    }
}

impl Drop for Webcam {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Release);
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn capture_frames(
    mut stdout: ChildStdout,
    sender: SyncSender<CamFrame>,
    frame_bytes: usize,
    width: u32,
    height: u32,
    alive: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
) {
    let mut sequence = 0;
    while alive.load(Ordering::Acquire) {
        let mut rgba = Vec::new();
        if rgba.try_reserve_exact(frame_bytes).is_err() {
            break;
        }
        rgba.resize(frame_bytes, 0);
        if stdout.read_exact(&mut rgba).is_err() {
            break;
        }
        if !paused.load(Ordering::Acquire) {
            let frame = CamFrame {
                width,
                height,
                rgba,
                captured_at: Instant::now(),
                sequence,
            };
            let _ = sender.try_send(frame);
        }
        sequence = sequence.saturating_add(1);
    }
    alive.store(false, Ordering::Release);
}

fn frame_bytes(width: u32, height: u32) -> Result<usize, WebcamError> {
    let bytes = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|pixels| pixels.checked_mul(4))
        .and_then(|bytes| usize::try_from(bytes).ok());
    bytes
        .filter(|bytes| *bytes > 0 && *bytes <= 64 * 1024 * 1024)
        .ok_or_else(|| WebcamError::Capture("invalid frame dimensions".into()))
}

fn current_backend_name() -> Option<&'static str> {
    match std::env::consts::OS {
        "linux" => Some("video4linux2"),
        "macos" => Some("avfoundation"),
        "windows" => Some("dshow"),
        _ => None,
    }
}

fn ffmpeg_has_backend(backend: &str) -> Result<bool, WebcamError> {
    let output = Command::new(crate::video::resolve_tool("ffmpeg", "PERFORMOUS_FFMPEG"))
        .args(["-hide_banner", "-devices"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|error| map_spawn("ffmpeg", error))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    Ok(stdout.contains(backend) || stderr.contains(backend))
}

#[cfg(target_os = "linux")]
fn list_v4l2_devices() -> Result<Vec<WebcamDevice>, WebcamError> {
    let entries = fs::read_dir("/dev").map_err(|error| WebcamError::Capture(error.to_string()))?;
    let mut devices = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let file_name = entry.file_name();
            let name = file_name.to_str()?;
            let suffix = name.strip_prefix("video")?;
            let index = suffix.parse::<usize>().ok()?;
            let path = entry.path();
            let friendly = Path::new("/sys/class/video4linux").join(name).join("name");
            let display_name = fs::read_to_string(friendly)
                .ok()
                .map(|name| name.trim().to_owned())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| name.to_owned());
            Some((
                index,
                WebcamDevice {
                    id: path.to_string_lossy().into_owned(),
                    name: display_name,
                },
            ))
        })
        .collect::<Vec<_>>();
    devices.sort_by_key(|(index, _)| *index);
    Ok(devices.into_iter().map(|(_, device)| device).collect())
}

#[cfg(target_os = "macos")]
#[cfg(target_os = "macos")]
fn parse_avfoundation_devices(stderr: &str) -> Vec<WebcamDevice> {
    let mut in_video_section = false;
    let mut devices = Vec::new();
    for line in stderr.lines() {
        if line.contains("AVFoundation video devices:") {
            in_video_section = true;
            continue;
        }
        if line.contains("AVFoundation audio devices:") {
            break;
        }
        if !in_video_section {
            continue;
        }
        let Some((id, name)) = bracketed_index_name(line) else {
            continue;
        };
        devices.push(WebcamDevice { id, name });
    }
    devices
}

#[cfg(target_os = "windows")]
#[cfg(target_os = "windows")]
fn parse_directshow_devices(stderr: &str) -> Vec<WebcamDevice> {
    let mut in_video_section = false;
    let mut devices = Vec::new();
    for line in stderr.lines() {
        if line.contains("DirectShow video devices") {
            in_video_section = true;
            continue;
        }
        if line.contains("DirectShow audio devices") {
            break;
        }
        if !in_video_section {
            continue;
        }
        let Some(name) = quoted_name(line) else {
            continue;
        };
        if name.starts_with("@device_") {
            continue;
        }
        devices.push(WebcamDevice {
            id: name.clone(),
            name,
        });
    }
    devices
}

#[cfg(target_os = "macos")]
fn bracketed_index_name(line: &str) -> Option<(String, String)> {
    let start = line.find('[')? + 1;
    let end = start + line[start..].find(']')?;
    let id = line[start..end].trim().parse::<usize>().ok()?.to_string();
    let name = line[end + 1..].trim();
    (!name.is_empty()).then(|| (id, name.to_owned()))
}

#[cfg(target_os = "windows")]
fn quoted_name(line: &str) -> Option<String> {
    let start = line.find('"')? + 1;
    let end = start + line[start..].find('"')?;
    let name = line[start..end].to_owned();
    (!name.is_empty()).then_some(name)
}

fn backend_device(device: &WebcamDevice) -> Result<CaptureBackend, WebcamError> {
    match std::env::consts::OS {
        "linux" => Ok(CaptureBackend::V4l2(PathBuf::from(&device.id))),
        "macos" => {
            Ok(CaptureBackend::AvFoundation(device.id.parse().map_err(
                |_| WebcamError::DeviceNotFound(device.id.clone()),
            )?))
        }
        "windows" => Ok(CaptureBackend::DirectShow(device.id.clone())),
        os => Err(WebcamError::Unsupported(os.to_owned())),
    }
}

fn capture_command(input: &CaptureBackend, request_vga: bool) -> Command {
    let mut command = Command::new(crate::video::resolve_tool("ffmpeg", "PERFORMOUS_FFMPEG"));
    command.args(["-hide_banner", "-loglevel", "error", "-nostdin"]);
    match input {
        CaptureBackend::V4l2(path) => {
            command
                .args(["-f", "video4linux2", "-framerate"])
                .arg(FRAME_RATE.to_string());
            if request_vga {
                command.args(["-video_size", "640x480"]);
            }
            command.arg("-i").arg(path);
        }
        CaptureBackend::AvFoundation(index) => {
            command
                .args(["-f", "avfoundation", "-framerate"])
                .arg(FRAME_RATE.to_string());
            if request_vga {
                command.args(["-video_size", "640x480"]);
            }
            command.arg("-i").arg(format!("{index}:none"));
        }
        CaptureBackend::DirectShow(name) => {
            command
                .args(["-f", "dshow", "-framerate"])
                .arg(FRAME_RATE.to_string());
            if request_vga {
                command.args(["-video_size", "640x480"]);
            }
            command.arg("-i").arg(format!("video={name}"));
        }
    }
    command
        .args(["-vf", "scale=640:480:force_original_aspect_ratio=decrease,pad=640:480:(ow-iw)/2:(oh-ih)/2,format=rgba", "-r"])
        .arg(FRAME_RATE.to_string())
        .args(["-an", "-sn", "-dn", "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"]);
    command
}

fn map_spawn(executable: &str, error: io::Error) -> WebcamError {
    let message = format!("{executable}: {error}");
    if error.kind() == io::ErrorKind::NotFound {
        WebcamError::Unavailable(message)
    } else {
        WebcamError::Spawn(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_sizes_are_checked() {
        assert_eq!(
            frame_bytes(640, 480).expect("VGA frame size"),
            640 * 480 * 4
        );
        assert!(frame_bytes(0, 1).is_err());
        assert!(frame_bytes(u32::MAX, u32::MAX).is_err());
    }

    #[test]
    fn enabled_matches_the_active_ffmpeg_device_backend() {
        if !Command::new("ffmpeg")
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
        {
            return;
        }
        let expected = current_backend_name()
            .and_then(|backend| ffmpeg_has_backend(backend).ok())
            .unwrap_or(false);
        assert_eq!(Webcam::enabled(), expected);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn parses_only_avfoundation_video_devices() {
        let log = "[AVFoundation indev @ 0x0] AVFoundation video devices:\n[AVFoundation indev @ 0x0] [0] FaceTime HD Camera\n[AVFoundation indev @ 0x0] [2] USB Camera\n[AVFoundation indev @ 0x0] AVFoundation audio devices:\n[AVFoundation indev @ 0x0] [0] Built-in Microphone\n";
        let devices = parse_avfoundation_devices(log);
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[1].id, "2");
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn parses_directshow_device_names_but_skips_pnp_aliases() {
        let log = "[dshow @ 0x0] DirectShow video devices\n[dshow @ 0x0] \"USB Camera\"\n[dshow @ 0x0] \"@device_pnp_\\\\?\\\\camera\"\n[dshow @ 0x0] DirectShow audio devices\n";
        assert_eq!(parse_directshow_devices(log)[0].id, "USB Camera");
    }

    #[cfg(unix)]
    #[test]
    fn captures_rgba_frames_from_a_child_process() {
        let mut command = Command::new("sh");
        command.args(["-c", "dd if=/dev/zero bs=16 count=3 2>/dev/null"]);
        let device = WebcamDevice {
            id: "mock".into(),
            name: "mock".into(),
        };
        let mut webcam =
            Webcam::spawn_capture(command, device, 2, 2).expect("mock capture should start");
        let frame = webcam.try_frame().expect("capture should produce a frame");
        assert_eq!((frame.width, frame.height), (2, 2));
        assert_eq!(frame.rgba, vec![0; 16]);
        webcam.pause(true);
        assert!(webcam.try_frame().is_none());
    }

    #[test]
    fn ffmpeg_rgba_capture_smoke_test_when_tools_are_installed() {
        if !Command::new("ffmpeg")
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
        {
            return;
        }
        let mut command = Command::new("ffmpeg");
        command.args([
            "-v", "error", "-f", "lavfi", "-i", "color=c=red:s=16x16:r=3",
            "-vf", "scale=640:480:force_original_aspect_ratio=decrease,pad=640:480:(ow-iw)/2:(oh-ih)/2,format=rgba",
            "-frames:v", "2", "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1",
        ]);
        let device = WebcamDevice {
            id: "mock-ffmpeg".into(),
            name: "synthetic FFmpeg source".into(),
        };
        let mut webcam = Webcam::spawn_capture(command, device, FRAME_WIDTH, FRAME_HEIGHT)
            .expect("installed FFmpeg should produce RGBA frames");
        let frame = webcam
            .try_frame()
            .expect("synthetic source frame should be available");
        assert_eq!((frame.width, frame.height), (FRAME_WIDTH, FRAME_HEIGHT));
        assert_eq!(frame.rgba.len(), (FRAME_WIDTH * FRAME_HEIGHT * 4) as usize);
        let center = ((FRAME_HEIGHT / 2 * FRAME_WIDTH + FRAME_WIDTH / 2) * 4) as usize;
        assert!(
            frame.rgba[center] > 200 && frame.rgba[center + 1] < 30 && frame.rgba[center + 2] < 30
        );
    }
}
