//! Execute the production decoder against a placeholder media file while the
//! shipped FFmpeg executables are absent from PATH.

#[path = "../../../rust/src/video.rs"]
mod video;

use std::{fs, path::PathBuf, time::SystemTime};

fn main() {
    let unique = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .expect("clock before Unix epoch")
        .as_nanos();
    let path: PathBuf = std::env::temp_dir().join(format!("performous-video-probe-{unique}.mp4"));
    fs::write(&path, b"placeholder clip; ffprobe should be attempted before parsing it")
        .expect("write placeholder clip");

    let result = video::VideoDecoder::open(&path);
    let _ = fs::remove_file(&path);
    match result {
        Err(video::VideoError::Unavailable(message)) => {
            println!("EXPECTED RED: production VideoDecoder cannot open {}: {message}", path.display());
        }
        Err(error) => panic!("expected missing FFmpeg tool, got {error}"),
        Ok(_) => panic!("expected FFmpeg tool absence to prevent video open"),
    }
}
