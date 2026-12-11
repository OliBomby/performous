#![forbid(unsafe_code)]

mod app;
mod audio_devices;
mod background_video;
mod browser;
mod camera_background;
mod catalog;
mod controllers;
mod desktop;
mod loading;
mod lyric_lifecycle;
mod performance;
mod settings;
mod song_background;
mod theme;
mod transport;
mod video_alpha;
mod video_queue;
mod view;
mod view_instrument;

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use desktop::window::{Conf, Icon};
use performous::songs::SongLibrary;
use settings::{Directories, Settings};

const HELP: &str = "\
Generic options
  -h, --help                         Print this message.
  -v, --version                      Display version number.
  --songlist <path>                  Save a list of songs in the specified folder.

Configuration options
  --audio <device>                   Select audio playback or microphone devices.
  --audiohelp                        List available audio devices.
  --jstest                           Display controller events.

Any arguments without a switch are interpreted as song folders.";

#[derive(Default)]
struct Arguments {
    folders: Vec<PathBuf>,
    song_list: Option<PathBuf>,
    audio_help: bool,
    audio: Vec<String>,
    joystick_test: bool,
    #[cfg(feature = "desktop-smoke")]
    desktop_smoke: bool,
}

impl Arguments {
    fn parse() -> Result<Option<Self>, String> {
        let mut input = std::env::args_os().skip(1);
        let mut options = Self::default();
        let mut positional = false;
        while let Some(argument) = input.next() {
            if positional {
                options.folders.push(argument.into());
                continue;
            }
            let value =
                |input: &mut std::iter::Skip<std::env::ArgsOs>| -> Result<OsString, String> {
                    input.next().ok_or_else(|| {
                        format!("Missing argument for {}", argument.to_string_lossy())
                    })
                };
            match argument.to_str() {
                Some("--") => positional = true,
                Some("--help" | "-h" | "--?" | "-?") => {
                    println!("{HELP}");
                    return Ok(None);
                }
                Some("--version" | "-v") => {
                    println!("Performous {}", env!("CARGO_PKG_VERSION"));
                    return Ok(None);
                }
                Some("--audiohelp") => options.audio_help = true,
                Some("--audio") => options.audio.push(
                    value(&mut input)?
                        .into_string()
                        .map_err(|_| "Invalid audio device argument")?,
                ),
                Some(option) if option.starts_with("--audio=") => {
                    options.audio.push(option[8..].into())
                }
                Some("--jstest") => options.joystick_test = true,
                #[cfg(feature = "desktop-smoke")]
                Some("--desktop-smoke") => options.desktop_smoke = true,
                Some("--songdir") => options.folders.push(value(&mut input)?.into()),
                Some("--songlist") => options.song_list = Some(value(&mut input)?.into()),
                Some(option) if option.starts_with("--songdir=") => {
                    options.folders.push(option[10..].into())
                }
                Some(option) if option.starts_with("--songlist=") => {
                    options.song_list = Some(option[11..].into())
                }
                Some(option) if option.starts_with('-') => {
                    return Err(format!("Unrecognized option {option}\n{HELP}"));
                }
                _ => options.folders.push(argument.into()),
            }
        }
        Ok(Some(options))
    }
}

fn main() -> ExitCode {
    if let Err(error) = run() {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn run() -> Result<(), String> {
    let Some(arguments) = Arguments::parse()? else {
        return Ok(());
    };
    if arguments.audio_help {
        use cpal::traits::{DeviceTrait, HostTrait};
        let host = cpal::default_host();
        println!("{} audio devices", host.id().name());
        if let Ok(devices) = host.devices() {
            for device in devices {
                let name = device.name().unwrap_or_else(|_| "(unknown)".into());
                let input = device.default_input_config().is_ok();
                let output = device.default_output_config().is_ok();
                println!("{name} (input: {input}, output: {output})");
            }
        }
        return Ok(());
    }

    let directories = Directories::discover()?;
    let mut settings = Settings::load(&directories)?;
    if !arguments.audio.is_empty() {
        settings.set_list("audio/devices", arguments.audio);
    }
    #[cfg(feature = "desktop-smoke")]
    let desktop_smoke = arguments.desktop_smoke;
    let mut folders = directories.song_paths(&settings);
    #[cfg(feature = "desktop-smoke")]
    if desktop_smoke {
        if arguments.folders.is_empty() || arguments.joystick_test || arguments.song_list.is_some()
        {
            return Err("--desktop-smoke requires a folder with a playable song".into());
        }
        folders.clear();
    }
    folders.extend(arguments.folders);
    if let Some(output) = arguments.song_list {
        std::fs::create_dir_all(&output).map_err(|error| error.to_string())?;
        let mut library = SongLibrary::discover(folders);
        library
            .songs
            .sort_by_cached_key(|song| (song.artist.to_lowercase(), song.title.to_lowercase()));
        let mut xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<songlist size=\"{}\">\n",
            library.songs.len()
        );
        let covers = output.join("covers");
        std::fs::create_dir_all(&covers).map_err(|error| error.to_string())?;
        for (index, song) in library.songs.iter().enumerate() {
            let artist = quick_xml::escape::escape(&song.artist);
            let title = quick_xml::escape::escape(&song.title);
            let artist_collation = quick_xml::escape::escape(song.artist.to_lowercase());
            let title_collation = quick_xml::escape::escape(song.title.to_lowercase());
            xml.push_str(&format!(
                "  <song num=\"{}\"><collate><artist>{artist_collation}</artist><title>{title_collation}</title></collate><artist>{artist}</artist><title>{title}</title>",
                index + 1,
            ));
            if let Some(cover) = &song.cover
                && let Some(extension) = cover.extension()
            {
                let mut name = std::ffi::OsString::from(format!("{}.", index + 1));
                name.push(extension);
                let destination = covers.join(name);
                if std::fs::copy(cover, &destination).is_ok() {
                    let path = quick_xml::escape::escape(destination.to_string_lossy());
                    xml.push_str(&format!("<cover>{path}</cover>"));
                }
            }
            xml.push_str("</song>\n");
        }
        xml.push_str("</songlist>\n");
        std::fs::write(output.join("songlist.xml"), xml).map_err(|error| error.to_string())?;
        return Ok(());
    }

    let icon_directory = directories.share.join("themes/default");
    let icon = || -> Option<Icon> {
        let read = |name| {
            Some(
                image::open(icon_directory.join(name))
                    .ok()?
                    .into_rgba8()
                    .into_raw(),
            )
        };
        Some(Icon {
            small: read("icon16x16.png")?.try_into().ok()?,
            medium: read("icon32x32.png")?.try_into().ok()?,
            big: read("icon64x64.png")?.try_into().ok()?,
        })
    };
    let config = Conf {
        window_title: "Performous".into(),
        window_width: (settings.number("graphic/window_width") as i32).clamp(640, 4096),
        window_height: (settings.number("graphic/window_height") as i32).clamp(360, 2160),
        fullscreen: !arguments.joystick_test && settings.enabled("graphic/fullscreen"),
        high_dpi: settings.enabled("graphic/highdpi"),
        window_resizable: true,
        icon: icon(),
    };
    app::run(
        config,
        directories,
        settings,
        folders,
        arguments.joystick_test,
        #[cfg(feature = "desktop-smoke")]
        desktop_smoke,
    )
}
