//! CPU composition and depth disparity rules for desktop stereo output.

use std::cell::{Cell, RefCell};

/// Available software stereo output layouts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StereoMode {
    RedCyan,
    GreenMagenta,
    OverUnder,
}

/// One of the two rendered eye views.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StereoEye {
    Left,
    Right,
}

/// Whether a scene contains geometry whose eye position depends on depth.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StereoSceneDepth {
    /// The scene contains only 2D layers; both eye images are identical.
    Flat2d,
    /// The scene contains cover or far-plane transforms with eye disparity.
    HasDepth,
}

/// A known HDMI frame-packed over/under output geometry from the C++ window path.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FramePackedLayout {
    pub eye_height: usize,
    pub gap: usize,
}

/// Match the two exact physical resolutions handled by the original window code.
pub fn frame_packed_over_under_layout(width: usize, height: usize) -> Option<FramePackedLayout> {
    match (width, height) {
        (1280, 1470) => Some(FramePackedLayout {
            eye_height: 720,
            gap: 30,
        }),
        (1920, 2205) => Some(FramePackedLayout {
            eye_height: 1080,
            gap: 45,
        }),
        _ => None,
    }
}

/// Stereo settings normalized for the renderer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StereoSettings {
    pub enabled: bool,
    pub mode: StereoMode,
    /// C++ separation factor, normally in `0.0..=0.1`.
    pub separation: f32,
    pub fullscreen: bool,
}

impl StereoSettings {
    /// Whether this output can use the configured stereo layout.
    pub fn active(self) -> bool {
        self.enabled && (self.mode != StereoMode::OverUnder || self.fullscreen)
    }
}

impl StereoEye {
    /// Horizontal clip-space adjustment used by the original geometry shader.
    pub fn clip_space_x_offset(self, clip_z: f32, separation: f32) -> f32 {
        let eye_sign = match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        };
        eye_sign * separation * (clip_z - 1.3)
    }
}

#[derive(Clone, Copy)]
struct EyeFrame {
    eye: StereoEye,
    separation: f32,
    frame_width: f32,
}

thread_local! {
    static EYE_FRAME: Cell<Option<EyeFrame>> = const { Cell::new(None) };
    static STEREO_BUFFERS: RefCell<StereoBuffers> = const { RefCell::new(StereoBuffers::new()) };
}

struct StereoBuffers {
    left: Vec<u32>,
}

impl StereoBuffers {
    const fn new() -> Self {
        Self { left: Vec::new() }
    }
}

/// Draw one scene eye while exposing stereo projection to depth-aware geometry.
pub fn with_eye<T>(
    eye: StereoEye,
    separation: f32,
    frame_width: f32,
    draw: impl FnOnce() -> T,
) -> T {
    let previous = EYE_FRAME.with(|state| {
        state.replace(Some(EyeFrame {
            eye,
            separation: separation.max(0.0),
            frame_width: frame_width.max(0.0),
        }))
    });
    struct Restore(Option<EyeFrame>);
    impl Drop for Restore {
        fn drop(&mut self) {
            EYE_FRAME.with(|state| state.set(self.0));
        }
    }
    let _restore = Restore(previous);
    draw()
}

/// Return horizontal pixel disparity for a geometry point at its original world Z.
///
/// The constants match `ViewTrans` and the C++ geometry shader's clip-space
/// zero plane. Objects on the screen plane have effectively zero disparity.
pub fn world_z_disparity_pixels(world_z: f32) -> f32 {
    EYE_FRAME.with(|state| {
        let Some(frame) = state.get() else {
            return 0.0;
        };
        let clip_w = 1.5 - world_z;
        if !clip_w.is_finite() || clip_w.abs() < f32::EPSILON {
            return 0.0;
        }
        let near = 0.1_f32;
        let far = 110.0_f32;
        let clip_z = (far + near) / (far - near) * clip_w - 2.0 * far * near / (far - near);
        frame.eye.clip_space_x_offset(clip_z, frame.separation) / clip_w * frame.frame_width * 0.5
    })
}

/// Return the normalized horizontal shift and scale for the C++ far-plane background.
pub fn far_plane_transform() -> (f32, f32) {
    EYE_FRAME.with(|state| {
        let Some(frame) = state.get() else {
            return (0.0, 1.0);
        };
        let offset = world_z_disparity_pixels(109.9) / frame.frame_width.max(1.0);
        (offset, 1.0 + 2.0 * frame.separation)
    })
}

/// Render and compose a stereo frame using reusable eye/output buffers.
///
/// The draw callback receives `None` for mono rendering or an eye for each
/// stereo pass. Framebuffer hooks are called only for active stereo output.
pub fn render_frame(
    settings: StereoSettings,
    width: usize,
    height: usize,
    scene_depth: StereoSceneDepth,
    mut draw: impl FnMut(Option<StereoEye>),
    mut snapshot_into: impl FnMut(&mut Vec<u32>),
    mut compose_current: impl FnMut(Option<&[u32]>, StereoMode, usize, usize) -> Result<(), String>,
) -> Result<(), String> {
    if !settings.active() {
        draw(None);
        report_stereo_layout(settings, false);
        return Ok(());
    }
    STEREO_BUFFERS.with_borrow_mut(|buffers| {
        let pixel_count = checked_pixel_count(width, height).map_err(str::to_owned)?;
        let needs_left_eye =
            scene_depth == StereoSceneDepth::HasDepth || settings.mode == StereoMode::OverUnder;
        if needs_left_eye && buffers.left.len() < pixel_count {
            buffers
                .left
                .try_reserve_exact(pixel_count - buffers.left.len())
                .map_err(|error| format!("unable to reserve stereo eye buffer: {error}"))?;
        }
        if scene_depth == StereoSceneDepth::Flat2d {
            draw(None);
            if settings.mode == StereoMode::OverUnder {
                snapshot_into(&mut buffers.left);
                compose_current(Some(&buffers.left), settings.mode, width, height)?;
            } else {
                compose_current(None, settings.mode, width, height)?;
            }
            report_stereo_layout(settings, true);
            return Ok(());
        }
        let render_eye = |eye,
                          target: &mut Vec<u32>,
                          draw: &mut dyn FnMut(Option<StereoEye>),
                          snapshot: &mut dyn FnMut(&mut Vec<u32>)| {
            with_eye(eye, settings.separation, width as f32, || draw(Some(eye)));
            snapshot(target);
        };
        render_eye(
            StereoEye::Left,
            &mut buffers.left,
            &mut draw,
            &mut snapshot_into,
        );
        with_eye(StereoEye::Right, settings.separation, width as f32, || {
            draw(Some(StereoEye::Right));
        });
        compose_current(Some(&buffers.left), settings.mode, width, height)?;
        report_stereo_layout(settings, true);
        Ok(())
    })
}

#[cfg(feature = "desktop-smoke")]
fn report_stereo_layout(settings: StereoSettings, active: bool) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static REPORTED: AtomicBool = AtomicBool::new(false);
    if !REPORTED.swap(true, Ordering::Relaxed) {
        let mode = match settings.mode {
            StereoMode::RedCyan => "red-cyan",
            StereoMode::GreenMagenta => "green-magenta",
            StereoMode::OverUnder => "over-under",
        };
        println!(
            "Stereo output: {} ({mode})",
            if active {
                "active"
            } else {
                "inactive; mono fallback"
            }
        );
    }
}

#[cfg(not(feature = "desktop-smoke"))]
fn report_stereo_layout(_: StereoSettings, _: bool) {}

/// Compose two `0x00RRGGBB` eye buffers into a stereo output frame.
///
/// Anaglyph modes use the original 50% saturation color matrices. Over/under
/// places the left eye in the top half and the right eye in the bottom half.
pub fn compose(
    width: usize,
    height: usize,
    left: &[u32],
    right: &[u32],
    mode: StereoMode,
    output: &mut Vec<u32>,
) -> Result<(), &'static str> {
    let pixel_count = checked_pixel_count(width, height)?;
    if left.len() != pixel_count || right.len() != pixel_count {
        return Err("stereo eye buffer dimensions do not match");
    }
    output.resize(pixel_count, 0);
    output.copy_from_slice(right);
    compose_in_place(width, height, left, output, mode)
}

/// Composite a left eye into an already rendered right eye in place.
pub fn compose_in_place(
    width: usize,
    height: usize,
    left: &[u32],
    right: &mut [u32],
    mode: StereoMode,
) -> Result<(), &'static str> {
    let pixel_count = checked_pixel_count(width, height)?;
    if left.len() != pixel_count || right.len() != pixel_count {
        return Err("stereo eye buffer dimensions do not match");
    }
    match mode {
        StereoMode::RedCyan => {
            for (output, &left) in right.iter_mut().zip(left) {
                *output = anaglyph_pixel(left, *output, [true, false, false], [false, true, true]);
            }
        }
        StereoMode::GreenMagenta => {
            for (output, &left) in right.iter_mut().zip(left) {
                *output = anaglyph_pixel(left, *output, [false, true, false], [true, false, true]);
            }
        }
        StereoMode::OverUnder => {
            let top_height = height.div_ceil(2);
            let bottom_height = height - top_height;
            for y in (0..bottom_height).rev() {
                let source_y = sample_row(y, bottom_height, height);
                let source_start = source_y * width;
                let destination_start = (top_height + y) * width;
                right.copy_within(source_start..source_start + width, destination_start);
            }
            for y in 0..top_height {
                let source_y = sample_row(y, top_height, height);
                copy_resampled_row(right, left, width, y, source_y);
            }
        }
    }
    Ok(())
}

/// Apply identical-eye anaglyph composition in place without storing a second eye.
pub fn compose_identical_anaglyph_in_place(
    width: usize,
    height: usize,
    pixels: &mut [u32],
    mode: StereoMode,
) -> Result<(), &'static str> {
    let pixel_count = checked_pixel_count(width, height)?;
    if pixels.len() != pixel_count {
        return Err("eye buffer dimensions do not match");
    }
    if mode == StereoMode::OverUnder {
        return Err("over/under needs an eye snapshot");
    }
    for pixel in pixels {
        let rgb = unpack(*pixel);
        *pixel = pack(
            filter_channel(rgb, 0),
            filter_channel(rgb, 1),
            filter_channel(rgb, 2),
        );
    }
    Ok(())
}

/// Place full-size eyes in the C++ frame-packed over/under bands in place.
pub fn compose_frame_packed_over_under_in_place(
    width: usize,
    output_height: usize,
    eye_height: usize,
    gap: usize,
    left: &[u32],
    output: &mut [u32],
) -> Result<(), &'static str> {
    let eye_pixels = width
        .checked_mul(eye_height)
        .ok_or("packed eye dimensions overflow")?;
    let output_pixels = checked_pixel_count(width, output_height)?;
    let Some(required_height) = eye_height
        .checked_mul(2)
        .and_then(|height| height.checked_add(gap))
    else {
        return Err("packed output dimensions overflow");
    };
    if left.len() != eye_pixels || output.len() != output_pixels {
        return Err("packed eye/output buffer dimensions do not match");
    }
    if required_height != output_height {
        return Err("packed output must exactly contain both eyes and the gap");
    }

    let right_start = (eye_height + gap) * width;
    output.copy_within(0..eye_pixels, right_start);
    output[..eye_pixels].copy_from_slice(left);
    output[eye_pixels..right_start].fill(0);
    Ok(())
}

fn checked_pixel_count(width: usize, height: usize) -> Result<usize, &'static str> {
    width
        .checked_mul(height)
        .ok_or("stereo frame dimensions overflow")
}

fn anaglyph_pixel(
    left: u32,
    right: u32,
    left_channels: [bool; 3],
    right_channels: [bool; 3],
) -> u32 {
    let left = unpack(left);
    let right = unpack(right);
    let channel = |index: usize| {
        let left_value = if left_channels[index] {
            filter_channel(left, index)
        } else {
            0
        };
        let right_value = if right_channels[index] {
            filter_channel(right, index)
        } else {
            0
        };
        left_value.saturating_add(right_value)
    };
    pack(channel(0), channel(1), channel(2))
}

fn filter_channel(rgb: [u8; 3], selected: usize) -> u8 {
    let selected_value = u16::from(rgb[selected]) * 4;
    let other_values = rgb
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != selected)
        .map(|(_, value)| u16::from(*value))
        .sum::<u16>();
    ((selected_value + other_values + 3) / 6).min(255) as u8
}

fn unpack(pixel: u32) -> [u8; 3] {
    let [_, red, green, blue] = pixel.to_be_bytes();
    [red, green, blue]
}

fn pack(red: u8, green: u8, blue: u8) -> u32 {
    u32::from_be_bytes([0, red, green, blue])
}

fn sample_row(destination_y: usize, destination_height: usize, source_height: usize) -> usize {
    if destination_height <= 1 || source_height <= 1 {
        return 0;
    }
    ((destination_y as f32 + 0.5) * source_height as f32 / destination_height as f32)
        .floor()
        .min((source_height - 1) as f32) as usize
}

fn copy_resampled_row(
    output: &mut [u32],
    source: &[u32],
    width: usize,
    destination_y: usize,
    source_y: usize,
) {
    let source_start = source_y * width;
    let destination_start = destination_y * width;
    output[destination_start..destination_start + width]
        .copy_from_slice(&source[source_start..source_start + width]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[test]
    fn anaglyph_filters_apply_original_saturation_matrices() {
        let left = [0x00ff_0000];
        let right = [0x0000_00ff];
        let mut output = Vec::new();
        compose(1, 1, &left, &right, StereoMode::RedCyan, &mut output).unwrap();
        assert_eq!(output, [0x00aa_2baa]);

        compose(1, 1, &left, &right, StereoMode::GreenMagenta, &mut output).unwrap();
        assert_eq!(output, [0x002b_2baa]);
    }

    #[test]
    fn over_under_rescales_each_eye_into_its_half() {
        let left = [1, 2, 3, 4, 5, 6, 7, 8];
        let right = [11, 12, 13, 14, 15, 16, 17, 18];
        let mut output = Vec::new();
        compose(2, 4, &left, &right, StereoMode::OverUnder, &mut output).unwrap();
        assert_eq!(output, [3, 4, 7, 8, 13, 14, 17, 18]);

        let left = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        let right = [11, 12, 13, 14, 15, 16, 17, 18, 19, 20];
        let mut copied_output = Vec::new();
        compose(
            2,
            5,
            &left,
            &right,
            StereoMode::OverUnder,
            &mut copied_output,
        )
        .unwrap();
        let mut in_place = right.to_vec();
        compose_in_place(2, 5, &left, &mut in_place, StereoMode::OverUnder).unwrap();
        assert_eq!(in_place, copied_output);
    }

    #[test]
    fn frame_packed_layouts_match_cxx_eye_sizes_and_gap_rows() {
        assert_eq!(
            frame_packed_over_under_layout(1280, 1470),
            Some(FramePackedLayout {
                eye_height: 720,
                gap: 30,
            })
        );
        assert_eq!(
            frame_packed_over_under_layout(1920, 2205),
            Some(FramePackedLayout {
                eye_height: 1080,
                gap: 45,
            })
        );
        assert_eq!(frame_packed_over_under_layout(1280, 1471), None);
        assert_eq!(frame_packed_over_under_layout(1920, 1080), None);

        let left = [1, 2, 3, 4, 5, 6];
        let mut output = [11, 12, 13, 14, 15, 16, 99, 99, 99, 99, 99, 99, 99, 99];
        compose_frame_packed_over_under_in_place(2, 7, 3, 1, &left, &mut output).unwrap();
        assert_eq!(output, [1, 2, 3, 4, 5, 6, 0, 0, 11, 12, 13, 14, 15, 16]);
    }

    #[test]
    fn over_under_is_disabled_in_windowed_mode() {
        assert!(
            !StereoSettings {
                enabled: true,
                mode: StereoMode::OverUnder,
                separation: 0.05,
                fullscreen: false,
            }
            .active()
        );
    }

    #[test]
    fn mono_frame_uses_single_draw_without_capturing_or_replacing() {
        let draws = Cell::new(0);
        let settings = StereoSettings {
            enabled: false,
            mode: StereoMode::RedCyan,
            separation: 0.05,
            fullscreen: true,
        };
        render_frame(
            settings,
            1,
            1,
            StereoSceneDepth::Flat2d,
            |_| draws.set(draws.get() + 1),
            |_| panic!("mono render must not snapshot"),
            |_, _, _, _| panic!("mono render must not compose the frame"),
        )
        .unwrap();
        assert_eq!(draws.get(), 1);
    }

    #[test]
    fn stereo_frame_draws_each_eye_and_composites_into_the_presented_frame() {
        let draw_count = Cell::new(0);
        let eye_frame = Cell::new(0x00ff_0000);
        let mut right = vec![0x0000_00ff];
        let settings = StereoSettings {
            enabled: true,
            mode: StereoMode::RedCyan,
            separation: 0.05,
            fullscreen: true,
        };
        render_frame(
            settings,
            1,
            1,
            StereoSceneDepth::HasDepth,
            |_| {
                eye_frame.set(if draw_count.get() == 0 {
                    0x00ff_0000
                } else {
                    0x0000_00ff
                });
                draw_count.set(draw_count.get() + 1);
            },
            |snapshot| snapshot.resize(1, eye_frame.get()),
            |left, mode, width, height| {
                compose_in_place(width, height, left.unwrap(), &mut right, mode)
                    .map_err(str::to_owned)
            },
        )
        .unwrap();
        assert_eq!(draw_count.get(), 2);
        assert_eq!(right, [0x00aa_2baa]);
    }

    #[test]
    fn flat_scenes_match_two_eye_composition_for_all_modes_and_odd_sizes() {
        for height in [4, 5] {
            let width = 3;
            let source: Vec<_> = (0..width * height)
                .map(|index| 0xff00_0000 | (index as u32 * 0x0007_0b0d))
                .collect();
            for mode in [
                StereoMode::RedCyan,
                StereoMode::GreenMagenta,
                StereoMode::OverUnder,
            ] {
                let settings = StereoSettings {
                    enabled: true,
                    mode,
                    separation: 0.05,
                    fullscreen: true,
                };
                let draws = Cell::new(0);
                let snapshots = Cell::new(0);
                let right = RefCell::new(Vec::new());
                render_frame(
                    settings,
                    width,
                    height,
                    StereoSceneDepth::Flat2d,
                    |_| {
                        draws.set(draws.get() + 1);
                        right.borrow_mut().clone_from(&source);
                    },
                    |snapshot| {
                        snapshots.set(snapshots.get() + 1);
                        snapshot.clone_from(&right.borrow());
                    },
                    |left, mode, width, height| {
                        let mut right = right.borrow_mut();
                        if let Some(left) = left {
                            compose_in_place(width, height, left, &mut right, mode)
                                .map_err(str::to_owned)
                        } else {
                            compose_identical_anaglyph_in_place(width, height, &mut right, mode)
                                .map_err(str::to_owned)
                        }
                    },
                )
                .unwrap();
                let mut dual_eye = Vec::new();
                compose(width, height, &source, &source, mode, &mut dual_eye).unwrap();
                assert_eq!(
                    right.into_inner(),
                    dual_eye,
                    "mode={mode:?}, height={height}"
                );
                assert_eq!(draws.get(), 1, "flat {mode:?} scene should draw once");
                assert_eq!(
                    snapshots.get(),
                    usize::from(mode == StereoMode::OverUnder),
                    "flat {mode:?} snapshot count"
                );
            }
        }
    }

    #[test]
    fn eye_disparities_follow_the_original_sign_and_zero_plane() {
        assert_eq!(StereoEye::Left.clip_space_x_offset(1.3, 0.05), 0.0);
        assert!(StereoEye::Left.clip_space_x_offset(0.0, 0.05) > 0.0);
        assert!(StereoEye::Right.clip_space_x_offset(0.0, 0.05) < 0.0);
        assert_eq!(world_z_disparity_pixels(-0.5), 0.0);
        let left = with_eye(StereoEye::Left, 0.05, 1280.0, || {
            world_z_disparity_pixels(-0.5)
        });
        let right = with_eye(StereoEye::Right, 0.05, 1280.0, || {
            world_z_disparity_pixels(-0.5)
        });
        assert!(left < 0.0);
        assert_eq!(left, -right);
    }
}
