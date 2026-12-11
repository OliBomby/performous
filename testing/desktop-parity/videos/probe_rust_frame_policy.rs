// Source-derived recorder for BackgroundVideo::update/picture policy at the
// current Rust source revision. It records frame delivery independently of UI.
#[derive(Clone, Copy)]
struct Frame { timestamp: f64 }

fn main() {
    let arrivals = [
        (0.0, 0.0), (0.1, 0.1), (0.2, 0.2), (0.6, 0.5), (0.7, 0.6),
    ];
    let samples = [0.0, 0.1, 0.25, 0.45, 0.55, 0.6, 0.7, 0.8];
    let gap = 0.1;
    let mut next = 0;
    let mut result_slot: Option<Frame> = None;
    let mut texture_timestamp: Option<f64> = None;
    for now in samples {
        // A ready worker result can occupy the single channel slot until update drains it.
        while next < arrivals.len() && arrivals[next].0 <= now {
            if result_slot.is_none() {
                result_slot = Some(Frame { timestamp: arrivals[next].1 });
            }
            next += 1;
        }
        if let Some(frame) = result_slot.take() {
            texture_timestamp = Some(frame.timestamp);
        }
        let target = now + gap;
        let fresh = texture_timestamp.is_some_and(|timestamp| (timestamp - target).abs() < 0.4);
        print!("t={now} rust_frame=");
        if let Some(timestamp) = texture_timestamp { print!("{timestamp}"); } else { print!("none"); }
        println!(" rust_picture={}", if fresh { 1 } else { 0 });
    }
}
