extern crate self as performous;

pub mod audio {
    #[derive(Clone, Debug)]
    pub struct AudioDeviceInfo {
        pub name: String,
        pub input_channels: usize,
        pub output_channels: usize,
    }
}

#[allow(dead_code)]
#[path = "../../../../rust/src/audio_devices.rs"]
mod audio_devices;

use audio::{AudioDeviceInfo};
use audio_devices::{AudioDeviceModel, MICROPHONE_COLORS};

fn device(name: &str, inputs: usize) -> AudioDeviceInfo {
    AudioDeviceInfo { name: name.into(), input_channels: inputs, output_channels: 0 }
}

fn main() {
    // CPAL reports the default input config here. Any separately advertised
    // wider supported config is deliberately not substituted by the model.
    let default_two = AudioDeviceModel::from_config(
        vec![device("Pulse multi4_mics", 2)],
        &["dev=\"Pulse multi4_mics\" mics=blue,red".into()],
    );
    let two = default_two.microphone_assignments();
    assert_eq!(two.iter().map(|a| a.color).collect::<Vec<_>>(), ["blue", "red"]);
    assert_eq!(two.iter().map(|a| a.channel).collect::<Vec<_>>(), [0, 1]);

    // Restoring four requested mic IDs against a two-channel default config
    // retains only the first two valid color routes, in color order.
    let restored = AudioDeviceModel::from_config(
        vec![device("Pulse multi4_mics", 2)],
        &["dev=\"Pulse multi4_mics\" mics=blue,red,green,yellow".into()],
    );
    assert_eq!(restored.microphone_assignments().iter().map(|a| a.color).collect::<Vec<_>>(), ["blue", "red"]);

    // With two devices, assignments consume each device's channels in color
    // order and route the third role to the next compatible row.
    let mut multiple = AudioDeviceModel::new(vec![device("Default two", 2), device("Wide four", 4)]);
    for _ in 0..3 {
        multiple.move_route(1);
        if multiple.selected_column() < MICROPHONE_COLORS.len() - 1 {
            multiple.move_column(1);
        }
    }
    let assignments = multiple.microphone_assignments();
    assert_eq!(assignments.iter().map(|a| (a.color, a.device, a.channel)).collect::<Vec<_>>(), [("blue", 0, 0), ("red", 0, 1), ("green", 1, 0)]);
    println!("default2_routes={:?}", two.iter().map(|a| (a.color, a.channel)).collect::<Vec<_>>());
    println!("request4_on_default2_routes={:?}", restored.microphone_assignments().iter().map(|a| (a.color, a.channel)).collect::<Vec<_>>());
    println!("ordered_multi_device={:?}", assignments.iter().map(|a| (a.color, a.device, a.channel)).collect::<Vec<_>>());
}
