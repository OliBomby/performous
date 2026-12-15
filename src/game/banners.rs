//! A dialog has its own slide clock. Flash text and the loading indicator
//! share the fade clock and are painted underneath any open dialog.
use super::{Animation, UniquePtr, ffi::*};

/// A replacement dialog starts its own slide once its assets have loaded.
/// The separate desktop timeout still runs from the original dialog request.
pub struct Notification {
    slide: Animation,
    phase: Phase,
}

enum Phase {
    Enter,
    Hold,
    Leave,
}

pub fn notification() -> Box<Notification> {
    let slide = Animation::new(0.0, 1.0);
    slide.value.set(1.0);
    Box::new(Notification {
        slide,
        phase: Phase::Enter,
    })
}

impl Notification {
    pub fn layout(&mut self) -> DialogLayout {
        let offset = match self.phase {
            Phase::Enter => {
                let position = (1.0 - (1.0 - self.slide.get())) as f32;
                // The original samples the clock again for the transition.
                if self.slide.get() == 0.0 {
                    self.phase = Phase::Hold;
                    self.slide.value.set(6.0);
                }
                position
            }
            Phase::Hold => {
                if self.slide.get() == 0.0 {
                    self.phase = Phase::Leave;
                    self.slide.value.set(1.0);
                }
                0.0
            }
            Phase::Leave => (1.0 - self.slide.get()) as f32,
        };
        DialogLayout {
            height: 0.15,
            right: 0.5,
            top: -0.10 + 0.11 - offset,
            text_right: 0.35,
            text_top: 0.08 - 0.10 + 0.11 - offset,
        }
    }
}

struct Dialog {
    text: Vec<u8>,
    motion: Box<Notification>,
    view: UniquePtr<DialogView>,
}

pub struct Banners {
    panel: Option<Dialog>,
    painter: UniquePtr<BannerPainter>,
    text: Vec<u8>,
    progress: f32,
    markers: Vec<Vertex>,
    popup: Animation,
    fade_in: f64,
    fade_out: f64,
    logo: Animation,
    dialog: Animation,
}

pub fn banners(painter: UniquePtr<BannerPainter>) -> Box<Banners> {
    Box::new(Banners {
        panel: None,
        painter,
        text: Vec::new(),
        progress: 0.0,
        markers: Vec::with_capacity(21 * 6),
        popup: Animation::new(0.0, 1.0),
        fade_in: 0.0,
        fade_out: 0.0,
        logo: Animation::new(0.0, 0.5),
        dialog: Animation::new(0.0, 1.0),
    })
}

impl Banners {
    pub fn flash_message(&mut self, text: &[u8], fade_in: f32, hold: f32, fade_out: f32) {
        self.text.clear();
        self.text.extend_from_slice(text);
        self.flash(fade_in, hold, fade_out);
    }

    pub fn load_message(&mut self, message: &str, progress: f32) {
        self.text = self.loading(message, progress).into_bytes();
        self.flash(0., 0.5, 0.2);
    }

    pub fn open_dialog(&mut self, text: &[u8]) -> Result<(), cxx::Exception> {
        self.dialog();
        let text = text.to_vec();
        let view = self.painter.open()?;
        self.panel = Some(Dialog {
            text,
            view,
            motion: notification(),
        });
        Ok(())
    }

    pub fn close_dialog(&mut self) -> bool {
        self.panel.take().is_some()
    }

    pub fn dialog_open(&self) -> bool {
        self.panel.is_some()
    }

    pub fn draw(&mut self, layer: Layer) -> Result<(), cxx::Exception> {
        if layer != Layer::Notifications {
            let y = self.logo_y();
            self.painter.pin_mut().logo(y)?;
        }
        let flash = self.message();
        if flash.visible {
            self.painter.pin_mut().flash(&self.text, flash.alpha)?;
        }
        if let Some(dialog) = &mut self.panel {
            dialog
                .view
                .pin_mut()
                .paint(&dialog.text, &dialog.motion.layout())?;
            if self.dialog_expired() {
                self.close_dialog();
            }
        }
        if layer == Layer::Loading {
            let alpha = self.loading_alpha();
            self.painter.pin_mut().progress(&self.markers, alpha)?;
        }
        Ok(())
    }

    pub fn show_logo(&mut self, show: bool) {
        self.logo.target = f64::from(show);
    }
    pub fn logo_y(&self) -> f32 {
        let x = self.logo.get().clamp(0.0, 1.0);
        -0.1 + 0.11 * (x * x * (3.0 - 2.0 * x)) as f32
    }

    pub fn loading(&mut self, message: &str, progress: f32) -> String {
        self.progress = progress;
        let bar = self.loading_bar();
        self.markers.clear();
        let r = bar.radius;
        for x in &bar.centers[..bar.count] {
            let square = crate::textures::solid(x - r, r, x + r, -r);
            crate::textures::append_quad(&mut self.markers, square.vertices);
        }
        format!("{message} {}%", (progress * 100.0).round() as i32)
    }

    pub fn loading_vertices(&self) -> &[Vertex] {
        &self.markers
    }

    pub fn loading_alpha(&self) -> f32 {
        (self.progress + 1.) * 0.5
    }

    pub fn loading_bar(&self) -> Loading {
        const WIDTH: f32 = 0.3;
        const SPACING: f32 = 0.01;
        const SIZE: f32 = (2.0 * WIDTH - 19.0 * SPACING) / 20.0;
        let mut bar = Loading {
            radius: SIZE / 2.0,
            alpha: self.loading_alpha(),
            ..Default::default()
        };
        // The native progress loop includes both endpoints.
        for (i, x) in bar.centers.iter_mut().enumerate() {
            if i as f32 <= self.progress * 20.0 {
                *x = -WIDTH + i as f32 * (SIZE + SPACING);
                bar.count += 1;
            }
        }
        bar
    }

    pub fn flash(&mut self, fade_in: f32, hold: f32, fade_out: f32) {
        self.fade_in = f64::from(fade_in);
        self.fade_out = f64::from(fade_out);
        self.popup.target = f64::from(fade_in + hold + fade_out);
        self.popup.value.set(0.0);
    }

    pub fn message(&mut self) -> Flash {
        let time = self.popup.get();
        if time == 0.0 {
            return Flash::default();
        }
        let remaining = self.popup.target - time;
        let alpha = if time <= self.fade_in {
            time / self.fade_in
        } else if time >= self.popup.target - self.fade_out {
            if time >= self.popup.target {
                self.popup.step(0.0);
            }
            if self.fade_out == 0.0 {
                0.0
            } else {
                remaining / self.fade_out
            }
        } else {
            1.0
        };
        Flash {
            visible: true,
            alpha: alpha as f32,
        }
    }

    pub fn dialog(&mut self) {
        self.dialog.value.set(10.0);
    }
    pub fn dialog_expired(&self) -> bool {
        self.dialog.get() == 0.0
    }
}

#[test]
fn loading_replaces_flash_bytes_and_timing_without_altering_dialog_state() {
    let mut hud = banners(cxx::UniquePtr::null());
    hud.flash_message(b"old\xff", 1., 2., 3.);
    assert_eq!(hud.text, b"old\xff");
    hud.load_message("Song", 0.125);
    assert_eq!(hud.text, b"Song 13%");
    assert_eq!(hud.fade_in, 0.);
    assert_eq!(hud.fade_out, f64::from(0.2f32));
    assert!(!hud.close_dialog());
}
