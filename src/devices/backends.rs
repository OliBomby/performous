//! The settings menu sorts and deduplicates backend names. The diagnostic
//! tree retains PortAudio's enumeration order and its unfiltered counts.
use super::ffi::Backend;
use std::fmt::Write;

pub(super) fn backend_names(backends: Vec<Backend>) -> Vec<String> {
    let mut names: Vec<_> = backends.into_iter().map(|b| b.name).collect();
    names.sort_unstable();
    names.dedup();
    names
}

pub(super) fn backend_report(backends: &[Backend]) -> String {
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
    use crate::devices::ffi::Device;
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
