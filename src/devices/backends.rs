//! The settings menu sorts and deduplicates backend names. The diagnostic
//! tree retains PortAudio's enumeration order and its unfiltered counts.
use super::{
    enumerate,
    ffi::{Device, Discovery},
};
use std::fmt::Write;

#[derive(Default)]
struct Backend {
    index: i32,
    name: String,
    count: i32,
    devices: Vec<Device>,
}

pub(super) fn detect(host: &Discovery, backend: i32) -> Result<Vec<Device>, String> {
    let preferred = crate::platform::defaults().backend;
    let selected = if backend == 1337 { preferred } else { backend };
    let mut api = host.lookup(selected);
    if api.missing {
        api = host.lookup(preferred);
    }
    let count = host
        .describe(api.index, false)
        .map_err(|e| e.to_string())?
        .count;
    let mut devices = Vec::new();
    for local in 0..count {
        let mut device = host.device(api.index, local).map_err(|e| e.to_string())?;
        if !device.name.is_empty() {
            device.id = local;
            devices.push(device);
        }
    }
    Ok(enumerate(devices))
}

fn discover(host: &Discovery, include_devices: bool) -> Result<Vec<Backend>, String> {
    let count = host.api_count();
    if count <= 0 {
        return Err("No suitable audio backends found.".into());
    }
    let mut rows = Vec::new();
    for index in 0..count {
        let api = host.describe(index, true).map_err(|e| e.to_string())?;
        if api.count < 1 {
            continue;
        }
        rows.push(Backend {
            index,
            name: api.name,
            count: api.count,
            devices: if include_devices {
                detect(host, api.kind)?
            } else {
                Vec::new()
            },
        });
    }
    Ok(rows)
}

pub(super) fn discover_names(host: &Discovery) -> Result<Vec<String>, String> {
    Ok(backend_names(discover(host, false)?))
}

pub(super) fn discover_report(host: &Discovery) -> Result<String, String> {
    Ok(backend_report(&discover(host, true)?))
}

fn backend_names(backends: Vec<Backend>) -> Vec<String> {
    let mut names: Vec<_> = backends.into_iter().map(|b| b.name).collect();
    names.sort_unstable();
    names.dedup();
    names
}

fn backend_report(backends: &[Backend]) -> String {
    const BRANCH: &str = "             └---";
    let mut text = String::from("PortAudio backends:\n");
    for b in backends {
        writeln!(
            text,
            "{BRANCH}#{}: {} ({} devices):",
            b.index, b.name, b.count
        )
        .unwrap();
        for d in &b.devices {
            writeln!(text, "      {BRANCH}#{}: {}", d.id, d.description()).unwrap();
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_preserves_native_indices_and_menu_merges_duplicate_labels() {
        let backends = vec![
            Backend {
                index: 1,
                name: "MME".into(),
                count: 4,
                devices: vec![
                    Device {
                        id: 2,
                        name: "Mic".into(),
                        inputs: 2,
                        ..Device::default()
                    },
                    Device {
                        id: 3,
                        name: "USB".into(),
                        inputs: 1,
                        outputs: 2,
                        ..Device::default()
                    },
                ],
            },
            Backend {
                index: 3,
                name: "ASIO".into(),
                count: 1,
                ..Backend::default()
            },
            Backend {
                index: 4,
                name: "MME".into(),
                count: 1,
                ..Backend::default()
            },
        ];
        assert_eq!(
            backend_report(&backends),
            concat!(
                "PortAudio backends:\n",
                "             └---#1: MME (4 devices):\n",
                "                   └---#2: Mic (2 in)\n",
                "                   └---#3: USB (1 in, 2 out)\n",
                "             └---#3: ASIO (1 devices):\n",
                "             └---#4: MME (1 devices):\n"
            )
        );
        assert_eq!(backend_names(backends), ["ASIO", "MME"]);
        assert_eq!(backend_report(&[]), "PortAudio backends:\n");
    }
}
