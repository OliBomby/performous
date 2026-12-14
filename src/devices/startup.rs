use super::{
    Streams, backend,
    ffi::{Device, Routing, StreamHost},
    parse,
};
use crate::{
    logging::{
        ffi::{Level, System},
        record,
    },
    settings::ffi::Field,
};
use std::pin::Pin;

fn report(level: Level, message: String) {
    record(System::AUDIO, level, message.as_bytes());
}

fn assignment_report(device: &Device, routing: &Routing, outputs: i32) -> String {
    let mut message = format!(
        "Using audio device: {}; channels assigned:",
        device.description()
    );
    if !routing.mics.is_empty() {
        message.push_str(&format!(" input={}", routing.mics.len()));
        if outputs > 0 {
            message.push(',');
        }
    }
    if outputs > 0 {
        message.push_str(&format!(" output={outputs}"));
    }
    message
}

fn start_one(
    mut host: Pin<&mut StreamHost>,
    streams: &mut Streams,
    selected: &str,
    rule: &str,
    limit: usize,
) -> Result<(), String> {
    let request = parse(rule)?;
    let devices = host
        .as_mut()
        .available(backend(selected)?)
        .map_err(|e| e.to_string())?;
    if request.name.is_empty() {
        let (channels, direction) = if request.inputs != 0 {
            (request.inputs, "input")
        } else {
            (request.outputs, "output")
        };
        report(
            Level::Info,
            format!(
                "Device string empty; will look for a device with at least {channels} {direction} channels."
            ),
        );
    } else {
        report(
            Level::Debug,
            format!("Will try to find device matching dev: {}", request.name),
        );
    }
    let Some(device) = devices.get(request.select(&devices)) else {
        report(
            Level::Warning,
            format!("Audio device={rule}, exception=No such device."),
        );
        return Ok(());
    };
    report(
        Level::Info,
        format!(
            "Found: {}, in: {}, out: {}.",
            device.name, device.inputs, device.outputs
        ),
    );
    if device.outputs < request.outputs {
        return Err("Device doesn't have enough output channels".into());
    }
    // A failed open allows a later rule to claim these channels. Once open,
    // the stream and its assignments survive even if PortAudio fails to start.
    host.as_mut()
        .open_stream(&request, device.index)
        .map_err(|e| e.to_string())?;
    let routing = streams.route(&request, limit);
    host.as_mut().connect(&routing).map_err(|e| e.to_string())?;
    report(
        Level::Info,
        assignment_report(device, &routing, request.outputs),
    );
    host.start_stream().map_err(|e| e.to_string())
}

pub(super) fn start_streams(
    mut host: Pin<&mut StreamHost>,
    selected: &str,
    rules: &[Field],
    limit: usize,
) {
    let mut streams = Streams::default();
    for field in rules {
        let result = std::str::from_utf8(&field.bytes)
            .map_err(|e| e.to_string())
            .and_then(|line| start_one(host.as_mut(), &mut streams, selected, line, limit));
        if let Err(error) = result {
            let rule = String::from_utf8_lossy(&field.bytes);
            report(
                Level::Error,
                format!("Audio device={rule}, exception={error}"),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::ffi::{Mic, Routing};

    #[test]
    fn report_lists_only_channels_assigned_to_the_stream() {
        let device = Device {
            name: "USB".into(),
            inputs: 3,
            outputs: 2,
            ..Default::default()
        };
        let mut routing = Routing {
            playback: false,
            mics: Vec::new(),
        };
        assert_eq!(
            assignment_report(&device, &routing, 2),
            "Using audio device: USB (3 in, 2 out); channels assigned: output=2"
        );
        routing.mics.push(Mic {
            channel: 2,
            name: "red".into(),
        });
        assert_eq!(
            assignment_report(&device, &routing, 2),
            "Using audio device: USB (3 in, 2 out); channels assigned: input=1, output=2"
        );
        assert_eq!(
            assignment_report(&device, &routing, 0),
            "Using audio device: USB (3 in, 2 out); channels assigned: input=1"
        );
    }
}
