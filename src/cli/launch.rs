use super::{
    audio_usage,
    ffi::{Application, Argument, Options},
    parse, usage,
};
use crate::logging::{
    self,
    ffi::{Level, System},
};

use std::pin::Pin;

#[derive(Debug, PartialEq, Eq)]
enum Exit {
    Failure,
    Print(String),
}

fn early_exit(options: &Options, package: &str, version: &str) -> Option<Exit> {
    if options.failed {
        Some(Exit::Failure)
    } else if options.version {
        Some(Exit::Print(format!("{package} {version}\n")))
    } else if options.help {
        Some(Exit::Print(usage().to_owned()))
    } else {
        None
    }
}

fn feature_report(package: &str, version: &str, midi: bool, webcam: bool, server: bool) -> String {
    let state = |flag| if flag { "Enabled" } else { "Disabled" };
    format!(
        "{package} {version} starting...\n\
        {0}Internationalization:     Enabled.\n\
        {0}MIDI Hardware I/O:        {1}.\n\
        {0}Webcam support:           {2}.\n\
        {0}Webserver support:        {3}.\n",
        "             └---",
        state(midi),
        state(webcam),
        state(server)
    )
}

// Windows has already attached its console before parsing the arguments.
// PortAudio must precede configuration, and a failure still goes to stderr
// before the log redirect or any file initialization.
fn initialize(mut app: Pin<&mut Application>, level: &[u8]) -> Result<bool, cxx::Exception> {
    let upper =
        crate::encoding::map_case(app.codecs(), level, crate::encoding::ffi::Mapping::Upper)?;
    let console = logging::level(&upper);
    let audio = app.as_mut().initialize_audio();
    if audio.code != 0 {
        let message = format!("{} ({})\n", audio.message, audio.code);
        app.print(true, message.as_bytes());
        return Ok(false);
    }
    app.as_mut().bootstrap_paths();
    app.as_mut().start_logging(console);
    app.finish_platform();
    Ok(true)
}

pub(super) fn launch(
    mut app: Pin<&mut Application>,
    args: Vec<Argument>,
    package: &str,
    version: &str,
) -> Result<bool, Box<dyn std::error::Error>> {
    let options = parse(args);
    if !options.diagnostic.is_empty() {
        app.as_mut().print(true, &options.diagnostic);
    }
    if let Some(exit) = early_exit(&options, package, version) {
        return Ok(match exit {
            Exit::Failure => false,
            Exit::Print(message) => {
                app.as_mut().print(false, message.as_bytes());
                true
            }
        });
    }
    if !initialize(app.as_mut(), &options.log.bytes)? {
        return Ok(false);
    }
    let features = app.features();
    let report = feature_report(
        package,
        version,
        features.midi,
        features.webcam,
        features.server,
    );
    logging::record(System::LOGGER, Level::Notice, report.as_bytes());
    app.as_mut().configure();
    if options.audiohelp {
        let message = b"Starting the audio subsystem for audiohelp (errors printed on console may be ignored).";
        logging::record(System::LOGGER, Level::Notice, message);
        // Keep the probed streams open until stdout has flushed.
        let probe = app.as_mut().audio_probe();
        let _session = crate::devices::open_audio(probe.devices, probe.labels, probe.config)?;
        let mut report = crate::devices::discover_report(probe.devices)?;
        report.push_str(audio_usage());
        app.print(false, report.as_bytes());
        return Ok(true);
    }
    for (name, list) in [
        ("paths/songs", options.folders),
        ("audio/devices", options.devices),
    ] {
        if !list.is_empty() {
            let binding = app.settings().setting(name);
            let mut item = binding.edit();
            item.check_list()?;
            let fields = &mut item.value.text;
            fields.clear();
            fields.extend(
                list.into_iter()
                    .map(|arg| crate::settings::ffi::Field { bytes: arg.bytes }),
            );
        }
    }
    if options.jstest {
        let message = concat!(
            "Starting jstest input test utility.\n",
            "Joystick utility - Touch your joystick to see buttons here\n",
            "Hit ESC (window focused) to quit",
        );
        logging::record(System::CONTROLLERS, Level::Info, message.as_bytes());
        if let Err(error) = super::joystick::run(app) {
            logging::record(
                System::CONTROLLERS,
                Level::Error,
                format!("Caught error, exception={error}").as_bytes(),
            );
        }
    } else {
        logging::record(System::LOGGER, Level::Info, b"Loading assets...");
        {
            let mut catalog = app.as_mut().catalog()?;
            crate::settings::open_desktop_catalog(
                catalog.host.pin_mut(),
                &mut app.settings().setting("game/language").edit(),
                catalog.root.as_ref().map(cxx::CxxString::as_bytes),
            )?;
        }
        crate::game::run(app.open_game(&options.songlist.bytes))?;
    }
    logging::record(System::LOGGER, Level::Info, b"Exiting normally.");
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::argument;

    #[test]
    fn early_exits_do_not_create_audio_or_load_configuration() {
        for (args, expected) in [
            (
                vec!["--help", "--version", "--jstest"],
                Exit::Print("Game v\n".into()),
            ),
            (vec!["--help", "--audiohelp"], Exit::Print(usage().into())),
            (vec!["--audio", "-v"], Exit::Failure),
        ] {
            let options = parse(args.iter().map(|arg| argument(arg.as_bytes())).collect());
            assert_eq!(early_exit(&options, "Game", "v"), Some(expected));
        }
    }

    #[test]
    fn optional_features_keep_the_startup_log_alignment() {
        assert_eq!(
            feature_report("Performous", "1.3.1", true, false, true),
            "Performous 1.3.1 starting...\n             └---Internationalization:     Enabled.\n             └---MIDI Hardware I/O:        Enabled.\n             └---Webcam support:           Disabled.\n             └---Webserver support:        Enabled.\n"
        );
    }
}
