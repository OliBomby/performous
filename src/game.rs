//! Global screen transitions, shortcuts, loading progress and notifications.
use crate::{animation::Animation, input::ffi::NavButton};
use cxx::UniquePtr;
mod events;
mod frames;
pub(crate) use frames::run;

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "desktop")]
pub mod ffi {
    extern "C++" {
        include!("performous-core/src/textures.rs.h");
        #[namespace = "textures"]
        type Vertex = crate::textures::ffi::Vertex;
        include!("screen.hh");
        #[namespace = ""]
        type Screen;
        include!("performous-core/src/input.rs.h");
        #[namespace = "input"]
        type Action = crate::input::ffi::Action;
        #[namespace = "input"]
        type Claim = crate::input::ffi::Claim;
    }
    #[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
    struct Slot {
        present: bool,
        index: usize,
    }
    #[derive(Debug, PartialEq, Eq)]
    enum Key {
        Forward,
        Fullscreen,
        Handled,
    }
    #[derive(Debug, Default)]
    struct PlatformInput {
        present: bool,
        kind: u32,
        code: u32,
        modifiers: u16,
        shortcut: u16,
        text: [u8; 32],
    }
    struct Navigation {
        present: bool,
        action: Action,
    }
    /// The text borrows the current input buffer only during screen dispatch.
    #[derive(Debug)]
    struct ScreenInput<'a> {
        action: Key,
        pressed: bool,
        typed: bool,
        code: u32,
        modified: bool,
        alt: bool,
        shift: bool,
        backspace: bool,
        text: &'a [u8],
    }
    #[derive(Debug, Default)]
    struct Volume {
        direction: i32,
        music: bool,
    }
    #[derive(Debug, Default)]
    struct Loading {
        count: usize,
        centers: [f32; 21],
        radius: f32,
        alpha: f32,
    }
    #[derive(Debug, Default)]
    struct Flash {
        visible: bool,
        alpha: f32,
    }
    #[derive(Debug)]
    struct DialogLayout {
        height: f32,
        right: f32,
        top: f32,
        text_right: f32,
        text_top: f32,
    }
    #[repr(u8)]
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum LoadStep {
        Samples,
        Screens,
        Enter,
        Complete,
    }
    #[repr(u8)]
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum ScreenKind {
        Intro,
        Songs,
        Sing,
        Practice,
        AudioDevices,
        Paths,
        Players,
        Playlist,
    }
    #[repr(u8)]
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum FrameOp {
        Draw,
        Sync,
        Swap,
        Prepare,
        ShowFps,
        WaitUntil,
        Events,
    }
    // SAFETY: run owns the pinned host on the SDL thread, from startup
    // through the last save. Only that thread accesses the desktop during
    // input, with the browser locked. The runtime borrow ends before any
    // further callback. No callback retains a Rust borrow.
    unsafe extern "C++" {
        include!("framehost.hh");
        type FrameHost;
        fn steady_ticks() -> i64;
        fn loading(self: Pin<&mut FrameHost>, step: LoadStep, progress: f32);
        fn load_sample(self: Pin<&mut FrameHost>, name: &str, file: &str);
        fn make_screen(self: Pin<&mut FrameHost>, kind: ScreenKind) -> UniquePtr<Screen>;
        fn leave_screen(self: Pin<&mut FrameHost>, index: usize);
        fn enter_screen(self: Pin<&mut FrameHost>, index: usize);
        fn screenshot(self: Pin<&mut FrameHost>) -> Result<()>;
        fn screenshot_notice(self: Pin<&mut FrameHost>, saved: bool);
        fn ready(self: Pin<&mut FrameHost>);
        fn save(self: Pin<&mut FrameHost>);
        fn finished(self: &FrameHost) -> bool;
        fn begin_frame(self: Pin<&mut FrameHost>) -> bool;
        fn perform(self: Pin<&mut FrameHost>, op: FrameOp, value: i64) -> bool;
        fn runtime(self: Pin<&mut FrameHost>) -> &mut Desktop;
        fn poll_input(self: Pin<&mut FrameHost>, keys_only: bool) -> Result<PlatformInput>;
        fn forward(self: Pin<&mut FrameHost>, input: &ScreenInput) -> Result<()>;
        fn fullscreen(self: Pin<&mut FrameHost>) -> Result<()>;
        fn next_action(self: Pin<&mut FrameHost>) -> Navigation;
        fn adjust_volume(self: Pin<&mut FrameHost>, volume: Volume) -> Result<()>;
        fn navigate(self: Pin<&mut FrameHost>, action: &Action) -> Result<()>;
        fn resize(self: Pin<&mut FrameHost>) -> Result<()>;
        fn frame_error(self: Pin<&mut FrameHost>, message: &str);
        fn end_frame(self: Pin<&mut FrameHost>);
        fn log_profile(self: &FrameHost, report: &str);
    }

    impl UniquePtr<FrameHost> {}

    extern "Rust" {
        type Notification;
        fn notification() -> Box<Notification>;
        fn layout(self: &mut Notification) -> DialogLayout;

        type Desktop;
        fn desktop() -> Box<Desktop>;
        fn screen(self: &Desktop, index: usize) -> &UniquePtr<Screen>;
        fn find(self: &Desktop, name: &str) -> Result<usize>;
        fn activate(self: &mut Desktop, name: &str) -> Result<()>;
        fn current_screen(self: &Desktop) -> &UniquePtr<Screen>;
        fn finish(self: &mut Desktop);
        fn finished(self: &Desktop) -> bool;
        fn classify(
            self: &mut Desktop,
            kind: u32,
            code: u32,
            modifiers: u16,
            shortcut: u16,
            event: &mut ScreenInput,
        );
        fn show_logo(self: &mut Desktop, show: bool);
        fn logo_y(self: &Desktop) -> f32;
        fn loading(self: &mut Desktop, message: &str, progress: f32) -> String;
        fn loading_vertices(self: &Desktop) -> &[Vertex];
        fn loading_alpha(self: &Desktop) -> f32;
        fn flash(self: &mut Desktop, fade_in: f32, hold: f32, fade_out: f32);
        fn message(self: &mut Desktop) -> Flash;
        fn dialog(self: &mut Desktop);
        fn dialog_expired(self: &Desktop) -> bool;
        fn next_practice_sample(claim: &mut Claim) -> &'static str;
    }
}
use ffi::*;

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

struct RegisteredScreen {
    name: String,
    view: UniquePtr<Screen>,
}

pub struct Desktop {
    screens: Vec<RegisteredScreen>,
    no_screen: UniquePtr<Screen>,
    pending: Option<usize>,
    active: Option<usize>,
    finished: bool,
    screenshot: bool,
    progress: f32,
    markers: Vec<Vertex>,
    popup: Animation,
    fade_in: f64,
    fade_out: f64,
    logo: Animation,
    dialog: Animation,
}

pub fn desktop() -> Box<Desktop> {
    Box::new(Desktop {
        screens: Vec::new(),
        no_screen: UniquePtr::null(),
        pending: None,
        active: None,
        finished: false,
        screenshot: false,
        progress: 0.0,
        markers: Vec::with_capacity(21 * 6),
        popup: Animation::new(0.0, 1.0),
        fade_in: 0.0,
        fade_out: 0.0,
        logo: Animation::new(0.0, 0.5),
        dialog: Animation::new(0.0, 1.0),
    })
}

impl From<Option<usize>> for Slot {
    fn from(index: Option<usize>) -> Self {
        Self {
            present: index.is_some(),
            index: index.unwrap_or_default(),
        }
    }
}

impl Desktop {
    pub fn register_screen(&mut self, name: String, view: UniquePtr<Screen>) -> bool {
        if self.screens.iter().any(|entry| entry.name == name) {
            return false;
        }
        self.screens.push(RegisteredScreen { name, view });
        true
    }

    // Look up the owner only long enough for the native caller to borrow
    // the screen. Callbacks can then request transitions on this desktop.
    pub fn screen(&self, index: usize) -> &UniquePtr<Screen> {
        self.screens
            .get(index)
            .map_or(&self.no_screen, |entry| &entry.view)
    }

    pub fn current_screen(&self) -> &UniquePtr<Screen> {
        self.active
            .map_or(&self.no_screen, |index| self.screen(index))
    }

    pub fn find(&self, name: &str) -> Result<usize, String> {
        self.screens
            .iter()
            .position(|entry| entry.name == name)
            .ok_or_else(|| format!("Screen {name} does not exist"))
    }

    pub fn activate(&mut self, name: &str) -> Result<(), String> {
        self.pending = Some(self.find(name)?);
        Ok(())
    }

    // Consume a request before exit/enter callbacks. Either callback may
    // schedule the next transition without replacing the one in progress.
    pub fn next_screen(&mut self) -> Slot {
        self.pending.take().into()
    }
    pub fn current(&self) -> Slot {
        self.active.into()
    }
    pub fn entered(&mut self, screen: Slot) {
        self.active = (screen.present && screen.index < self.screens.len()).then_some(screen.index);
    }

    pub fn finish(&mut self) {
        self.finished = true;
    }
    pub fn finished(&self) -> bool {
        self.finished
    }

    fn classify(
        &mut self,
        kind: u32,
        code: u32,
        modifiers: u16,
        shortcut: u16,
        event: &mut ScreenInput<'_>,
    ) {
        *event = self.screen_input(kind, code, modifiers, shortcut, event.text);
    }

    /// Controllers see every event first. Screens still receive releases,
    /// pointer motion and quit events so any activity can cancel auto-join.
    pub fn screen_input<'a>(
        &mut self,
        kind: u32,
        code: u32,
        modifiers: u16,
        shortcut: u16,
        text: &'a [u8],
    ) -> ScreenInput<'a> {
        const QUIT: u32 = 0x100;
        const KEY_DOWN: u32 = 0x300;
        const TEXT_INPUT: u32 = 0x303;
        if kind == QUIT {
            self.finish();
        }
        let pressed = kind == KEY_DOWN;
        let typed = kind == TEXT_INPUT;
        ScreenInput {
            action: if pressed {
                self.key(code, modifiers, shortcut)
            } else {
                Key::Forward
            },
            pressed,
            typed,
            code: if pressed { code } else { 0 },
            modified: pressed && modifiers & shortcut != 0,
            alt: pressed && modifiers & 0x300 != 0,
            shift: pressed && modifiers & 3 != 0,
            backspace: pressed && code == 42,
            text: if typed { text } else { &[] },
        }
    }

    fn key(&mut self, code: u32, modifiers: u16, shortcut: u16) -> Key {
        const CTRL: u16 = 0xc0;
        const ALT: u16 = 0x300;
        const GUI: u16 = 0xc00;
        match code {
            40 | 88 if modifiers & ALT != 0 => Key::Fullscreen,
            9 if modifiers & CTRL != 0 && modifiers & GUI != 0 => Key::Fullscreen,
            68 => Key::Fullscreen,
            70 | 69 if code == 70 || modifiers & shortcut != 0 => {
                self.screenshot = true;
                Key::Handled
            }
            61 if modifiers & ALT != 0 => {
                self.finish();
                Key::Handled
            }
            _ => Key::Forward,
        }
    }

    pub fn take_screenshot(&mut self) -> bool {
        std::mem::take(&mut self.screenshot)
    }

    pub fn volume(&self, button: NavButton) -> Volume {
        let direction = match button {
            NavButton::VOLUME_UP => 1,
            NavButton::VOLUME_DOWN => -1,
            _ => return Volume::default(),
        };
        let screen = self
            .active
            .and_then(|i| self.screens.get(i))
            .map(|entry| entry.name.as_str());
        Volume {
            direction,
            music: matches!(screen, Some("Sing" | "Practice")),
        }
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

const DRUMS: [&str; 5] = [
    "drum bass",
    "drum snare",
    "drum hi-hat",
    "drum tom1",
    "drum cymbal",
];

const GUITAR_MISSES: [&str; 6] = [
    "guitar fail1",
    "guitar fail2",
    "guitar fail3",
    "guitar fail4",
    "guitar fail5",
    "guitar fail6",
];

pub fn miss_sample(drums: bool, fret: u32) -> &'static str {
    let names: &[&str] = if drums { &DRUMS } else { &GUITAR_MISSES };
    names[fret as usize % names.len()]
}

pub fn next_practice_sample(claim: &mut crate::input::ffi::Claim) -> &'static str {
    while let Some(event) = claim.events.next_event() {
        let sample = practice_sample(claim.device, event.button, event.value);
        if !sample.is_empty() {
            return sample;
        }
    }
    ""
}

pub fn practice_sample(
    device: crate::input::ffi::DevType,
    button: u32,
    value: f64,
) -> &'static str {
    if device == crate::input::ffi::DevType::DRUMS && value != 0.0 {
        miss_sample(true, button & 0xff)
    } else {
        ""
    }
}

pub struct Sample {
    pub name: String,
    pub filename: String,
}

pub fn samples() -> Vec<Sample> {
    let mut list = Vec::with_capacity(12);
    for name in DRUMS {
        list.push(Sample {
            name: name.into(),
            filename: format!("sounds/{}.ogg", name.replace(' ', "_")),
        });
    }
    for name in GUITAR_MISSES {
        list.push(Sample {
            name: name.into(),
            filename: format!("sounds/{}.ogg", name.replace(' ', "_")),
        });
    }
    list.push(Sample {
        name: "notice.ogg".into(),
        filename: "notice.ogg".into(),
    });
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::WALL;

    #[test]
    fn practice_keeps_drum_hit_order_and_consumes_releases() {
        use crate::input::{self, ffi::DevType};
        let mut event = input::joystick_button(7, 0, true, 0);
        let mut claim = Claim {
            source: event.source,
            device: DevType::DRUMS,
            events: input::queue(),
        };
        for (button, value) in [(0, 1.), (0, 0.), (0x201, 0.25), (0x201, 0.)] {
            event.button = button;
            event.value = value;
            claim.events.push(event);
        }
        assert_eq!(next_practice_sample(&mut claim), "drum bass");
        assert_eq!(next_practice_sample(&mut claim), "drum snare");
        assert_eq!(next_practice_sample(&mut claim), "");
        assert!(claim.events.next_event().is_none());
        claim.device = DevType::GUITAR;
        event.value = 1.;
        claim.events.push(event);
        assert_eq!(next_practice_sample(&mut claim), "");
        assert!(claim.events.next_event().is_none());
    }

    #[test]
    fn screen_requests_survive_exit_and_enter_callbacks() {
        let mut game = desktop();
        assert!(game.register_screen("Songs".into(), UniquePtr::null()));
        assert!(game.register_screen("Sing".into(), UniquePtr::null()));
        assert!(!game.register_screen("Sing".into(), UniquePtr::null()));
        game.activate("Sing").unwrap();
        assert!(game.activate("Unknown").is_err());
        let next = game.next_screen();
        assert!(next.present);
        assert_eq!(next.index, 1);
        assert!(!game.current().present);
        game.activate("Songs").unwrap();
        game.entered(next);
        assert_eq!(game.current(), next);
        assert!(std::ptr::eq(game.current_screen(), game.screen(next.index)));
        assert!(game.volume(NavButton::VOLUME_DOWN).music);
        let pending = game.next_screen();
        assert!(pending.present);
        game.entered(Slot::default());
        assert!(!game.current().present);
        game.entered(pending);
        assert!(!game.volume(NavButton::VOLUME_UP).music);
        assert!(!game.next_screen().present);
    }

    #[test]
    fn duplicate_screen_keeps_the_first_owner_and_slot() {
        let mut game = desktop();
        assert!(game.register_screen("Songs".into(), UniquePtr::null()));
        let first = std::ptr::from_ref(game.screen(0));
        assert!(!game.register_screen("Songs".into(), UniquePtr::null()));
        assert_eq!(
            first,
            std::ptr::from_ref(game.screen(game.find("Songs").unwrap()))
        );
        assert!(game.register_screen("Practice".into(), UniquePtr::null()));
        assert_eq!(game.find("Practice").unwrap(), 1);
        assert!(std::ptr::eq(game.screen(2), game.current_screen()));
    }

    #[test]
    fn shortcuts_coalesce_screenshots_and_preserve_unhandled_keys() {
        let mut game = desktop();
        for (code, mods) in [(40, 0x100), (88, 0x200), (9, 0x440), (68, 0)] {
            assert_eq!(game.key(code, mods, 0xc0), Key::Fullscreen);
        }
        assert_eq!(game.key(9, 0x40, 0xc0), Key::Forward);
        assert_eq!(game.key(69, 0, 0xc0), Key::Forward);
        assert!(!game.take_screenshot());
        assert_eq!(game.key(69, 0x40, 0xc0), Key::Handled);
        assert_eq!(game.key(70, 0, 0xc0), Key::Handled);
        assert!(game.take_screenshot());
        assert!(!game.take_screenshot());
        assert!(!game.finished());
        assert_eq!(game.key(61, 0x100, 0xc0), Key::Handled);
        assert!(game.finished());
    }

    #[test]
    fn dialog_enters_holds_leaves_and_restarts_at_the_top() {
        WALL.set(0);
        let mut panel = notification();
        let top = -0.10_f32 + 0.11;
        assert_eq!(panel.layout().top, top - 1.0);
        WALL.set(250_000_000);
        let layout = panel.layout();
        assert_eq!(layout.top, top - 0.75);
        assert_eq!(layout.text_top, 0.08_f32 - 0.10 + 0.11 - 0.75);
        for second in 1..=7 {
            WALL.set(second * 1_000_000_000);
            assert_eq!(panel.layout().top, top);
        }
        WALL.set(7_500_000_000);
        assert_eq!(panel.layout().top, top - 0.5);
        assert_eq!(notification().layout().top, top - 1.0);
        WALL.set(10_000_000_000);
        assert_eq!(panel.layout().top, top - 1.0);
    }

    #[test]
    fn flash_logo_and_dialog_use_the_same_animation_clock() {
        WALL.set(0);
        let mut game = desktop();
        game.flash(0.5, 0.5, 1.0);
        game.show_logo(true);
        game.dialog();
        assert!(!game.message().visible);
        WALL.set(250_000_000);
        assert_eq!(game.message().alpha, 0.5);
        WALL.set(1_000_000_000);
        assert_eq!(game.message().alpha, 1.0);
        assert_eq!(game.logo_y(), -0.1 + 0.11 * 0.5);
        assert!(!game.dialog_expired());
        WALL.set(1_500_000_000);
        assert_eq!(game.message().alpha, 0.5);
        WALL.set(2_000_000_000);
        assert_eq!(game.message().alpha, 0.0);
        assert!(!game.message().visible);
        for second in 2..10 {
            WALL.set(second * 1_000_000_000);
            assert!(!game.dialog_expired());
        }
        WALL.set(10_000_000_000);
        assert!(game.dialog_expired());
    }

    #[test]
    fn progress_includes_both_endpoints_and_samples_are_registered() {
        let mut game = desktop();
        assert_eq!(game.loading("Loading", 0.125), "Loading 13%");
        assert_eq!(game.loading_bar().count, 3);
        assert_eq!(game.loading_vertices().len(), 18);
        game.loading("Done", 1.0);
        let bar = game.loading_bar();
        assert_eq!(game.loading_vertices().len(), 126);
        for (x, group) in bar
            .centers
            .iter()
            .zip(game.loading_vertices().chunks_exact(6))
        {
            let r = bar.radius;
            let old = crate::textures::solid(x - r, r, x + r, -r);
            for (next, i) in group.iter().zip([0, 1, 2, 2, 1, 3]) {
                assert_eq!(next.position, old.vertices[i].position);
            }
        }
        assert_eq!(bar.count, 21);
        assert_eq!(bar.centers[0], -0.3);
        assert_eq!(bar.alpha, 1.0);
        assert_eq!(samples().len(), 12);
    }
    #[test]
    fn screen_input_borrows_typed_bytes_and_separates_global_shortcuts() {
        let mut game = desktop();
        let text = "歌é".as_bytes();
        let typed = game.screen_input(0x303, 42, 0xffff, 0xC0, text);
        assert!(typed.typed);
        assert!(!typed.pressed && !typed.backspace && !typed.modified);
        assert_eq!(typed.text.as_ptr(), text.as_ptr());
        assert_eq!(typed.text, text);
        let back = game.screen_input(0x300, 42, 0x903, 0xc00, text);
        assert!(back.pressed && back.backspace && back.shift && back.modified && back.alt);
        assert_eq!(back.action, Key::Forward);
        assert!(back.text.is_empty() && !back.typed);
        let release = game.screen_input(0x301, 42, 0x903, 0xc00, text);
        assert!(!release.pressed && !release.backspace && !release.typed);
        assert_eq!(release.action, Key::Forward);
        assert_eq!(
            game.screen_input(0x300, 40, 0x100, 0xc0, &[]).action,
            Key::Fullscreen
        );
        assert_eq!(
            game.screen_input(0x300, 69, 0x80, 0xc0, &[]).action,
            Key::Handled
        );
        assert!(game.take_screenshot());
        assert_eq!(game.screen_input(0x100, 0, 0, 0, &[]).action, Key::Forward);
        assert!(game.finished());
    }
}
