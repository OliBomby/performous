//! Winit window/event loop with a safe software framebuffer presenter.
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::num::NonZeroU32;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{ElementState, Ime, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode as WinitKey, PhysicalKey};
#[cfg(target_os = "linux")]
use winit::platform::wayland::EventLoopBuilderExtWayland;
use winit::window::{Fullscreen, Icon as WinitIcon, Window, WindowAttributes, WindowId};

const FRAME_PERIOD: Duration = Duration::from_millis(10);

/// Icon data for the platform's small, medium and large window icon slots.
#[derive(Clone, Debug)]
pub struct Icon {
    pub small: [u8; 16 * 16 * 4],
    pub medium: [u8; 32 * 32 * 4],
    pub big: [u8; 64 * 64 * 4],
}

/// Window settings, independent from the renderer and event-loop implementation.
#[derive(Clone, Debug)]
pub struct Conf {
    pub window_title: String,
    pub window_width: i32,
    pub window_height: i32,
    pub fullscreen: bool,
    pub high_dpi: bool,
    pub window_resizable: bool,
    pub icon: Option<Icon>,
}
impl Default for Conf {
    fn default() -> Self {
        Self {
            window_title: "Performous".into(),
            window_width: 1280,
            window_height: 720,
            fullscreen: false,
            high_dpi: true,
            window_resizable: true,
            icon: None,
        }
    }
}

/// Physical keyboard keys consumed by the application.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyCode {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
    Key0,
    Key1,
    Key2,
    Key3,
    Key4,
    Key5,
    Key6,
    Key7,
    Key8,
    Key9,
    PrintScreen,
    Kp0,
    Kp1,
    Kp2,
    Kp3,
    Kp4,
    Kp5,
    Kp6,
    Kp7,
    Kp8,
    Kp9,
    KpEnter,
    Space,
    Enter,
    Escape,
    Tab,
    Backspace,
    Pause,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    LeftControl,
    RightControl,
    LeftAlt,
    RightAlt,
    LeftSuper,
    RightSuper,
    LeftShift,
    RightShift,
    Comma,
    Period,
    Slash,
    Backslash,
    Minus,
    Equal,
    LeftBracket,
    RightBracket,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
}

#[derive(Default)]
struct InputState {
    pressed: HashSet<KeyCode>,
    just_pressed: HashSet<KeyCode>,
    just_released: HashSet<KeyCode>,
    modifiers_at_press: HashMap<KeyCode, HashSet<KeyCode>>,
    chars: VecDeque<char>,
    quit_requested: bool,
}
impl InputState {
    fn press(&mut self, key: KeyCode) {
        if !self.just_pressed.contains(&key) {
            let modifiers = [
                KeyCode::LeftAlt,
                KeyCode::RightAlt,
                KeyCode::LeftControl,
                KeyCode::RightControl,
                KeyCode::LeftSuper,
                KeyCode::RightSuper,
                KeyCode::LeftShift,
                KeyCode::RightShift,
            ]
            .into_iter()
            .filter(|modifier| self.pressed.contains(modifier))
            .collect();
            self.modifiers_at_press.insert(key, modifiers);
        }
        self.pressed.insert(key);
        self.just_pressed.insert(key);
    }

    fn release(&mut self, key: KeyCode) {
        if self.pressed.remove(&key) {
            self.just_released.insert(key);
        }
    }

    fn end_frame(&mut self) {
        self.just_pressed.clear();
        self.just_released.clear();
        self.modifiers_at_press.clear();
    }

    fn is_pressed_with_modifier(&self, key: KeyCode, modifier: KeyCode) -> bool {
        self.just_pressed.contains(&key)
            && self
                .modifiers_at_press
                .get(&key)
                .is_some_and(|modifiers| modifiers.contains(&modifier))
    }

    fn is_pressed_with_any_modifier(&self, modifier: KeyCode) -> bool {
        self.just_pressed.iter().any(|key| {
            self.modifiers_at_press
                .get(key)
                .is_some_and(|modifiers| modifiers.contains(&modifier))
        })
    }
}
thread_local! {
    static INPUT: RefCell<InputState> = RefCell::new(InputState::default());
    static WINDOW_REF: RefCell<Option<Weak<Window>>> = const { RefCell::new(None) };
    static FULLSCREEN: Cell<bool> = const { Cell::new(false) };
    static BENCHMARK: Cell<bool> = const { Cell::new(false) };
    static TIME: Cell<f64> = const { Cell::new(0.0) };
    static FRAME_TIME: Cell<f32> = const { Cell::new(1.0 / 60.0) };
}

pub fn is_key_pressed(key: KeyCode) -> bool {
    INPUT.with(|input| input.borrow().just_pressed.contains(&key))
}
pub fn is_key_down(key: KeyCode) -> bool {
    INPUT.with(|input| input.borrow().pressed.contains(&key))
}
pub fn is_key_released(key: KeyCode) -> bool {
    INPUT.with(|input| input.borrow().just_released.contains(&key))
}
/// Returns true when `modifier` was held at the instant `key` was pressed.
pub fn is_key_pressed_with_modifier(key: KeyCode, modifier: KeyCode) -> bool {
    INPUT.with(|input| input.borrow().is_pressed_with_modifier(key, modifier))
}
/// Returns true when a key was pressed while `modifier` was held.
pub fn is_key_pressed_with_any_modifier(modifier: KeyCode) -> bool {
    INPUT.with(|input| input.borrow().is_pressed_with_any_modifier(modifier))
}
pub fn get_char_pressed() -> Option<char> {
    INPUT.with(|input| input.borrow_mut().chars.pop_front())
}
pub fn get_time() -> f64 {
    TIME.with(Cell::get)
}
pub fn get_frame_time() -> f32 {
    FRAME_TIME.with(Cell::get)
}
pub fn set_benchmark_mode(enabled: bool) {
    BENCHMARK.with(|mode| mode.set(enabled));
}

pub fn is_quit_requested() -> bool {
    INPUT.with(|input| input.borrow().quit_requested)
}

/// Request fullscreen or windowed presentation. The change is applied on the event-loop thread.
pub fn set_fullscreen(fullscreen: bool) {
    FULLSCREEN.with(|state| state.set(fullscreen));
    WINDOW_REF.with(|window| {
        if let Some(window) = window.borrow().as_ref().and_then(Weak::upgrade) {
            apply_fullscreen(&window, fullscreen);
        }
    });
}

fn apply_fullscreen(window: &Window, fullscreen: bool) {
    window.set_fullscreen(fullscreen.then(|| Fullscreen::Borderless(window.current_monitor())));
}

/// Run the native event loop. `frame` returns true to keep running; false exits cleanly.
pub fn run(
    config: Conf,
    initialize: impl FnOnce() + 'static,
    frame: impl FnMut() -> bool + 'static,
) -> Result<(), String> {
    let event_loop = create_event_loop()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    INPUT.with(|state| *state.borrow_mut() = InputState::default());
    FULLSCREEN.with(|state| state.set(config.fullscreen));
    set_benchmark_mode(false);
    let mut application = Application {
        config,
        initialize: Some(Box::new(initialize)),
        frame: Box::new(frame),
        window: None,
        context: None,
        surface: None,
        surface_size: None,
        started: Instant::now(),
        previous_frame: Instant::now(),
        benchmark: None,
        failure: None,
    };
    event_loop
        .run_app(&mut application)
        .map_err(|error| error.to_string())?;
    WINDOW_REF.with(|window| *window.borrow_mut() = None);
    application.failure.map_or(Ok(()), Err)
}

fn create_event_loop() -> Result<EventLoop<()>, String> {
    #[cfg(target_os = "linux")]
    {
        use std::env;

        if xkbcommon_dl::xkbcommon_option().is_none() {
            return Err("The Linux keyboard runtime library libxkbcommon.so is required".into());
        }

        let wayland_available = ["WAYLAND_DISPLAY", "WAYLAND_SOCKET"]
            .into_iter()
            .filter_map(|name| env::var(name).ok())
            .any(|value| !value.is_empty());
        let x11_available = env::var("DISPLAY").is_ok_and(|value| !value.is_empty());
        if x11_available
            && !wayland_available
            && xkbcommon_dl::x11::xkbcommon_x11_option().is_none()
        {
            return Err(
                "The Linux X11 keyboard runtime library libxkbcommon-x11.so is required".into(),
            );
        }

        let mut builder = EventLoop::builder();
        if wayland_available && xkbcommon_dl::x11::xkbcommon_x11_option().is_none() {
            builder.with_wayland();
        }
        builder.build().map_err(|error| error.to_string())
    }
    #[cfg(not(target_os = "linux"))]
    {
        EventLoop::new().map_err(|error| error.to_string())
    }
}

type InitFn = Box<dyn FnOnce()>;
type FrameFn = Box<dyn FnMut() -> bool>;
type SoftContext = Context<Arc<Window>>;
type SoftSurface = Surface<Arc<Window>, Arc<Window>>;

struct Application {
    config: Conf,
    initialize: Option<InitFn>,
    frame: FrameFn,
    window: Option<Arc<Window>>,
    context: Option<SoftContext>,
    surface: Option<SoftSurface>,
    surface_size: Option<PhysicalSize<u32>>,
    started: Instant,
    previous_frame: Instant,
    benchmark: Option<(Instant, usize)>,
    failure: Option<String>,
}
impl Application {
    fn fail(&mut self, event_loop: &ActiveEventLoop, error: impl ToString) {
        self.failure = Some(error.to_string());
        event_loop.exit();
    }

    fn create_surface(&mut self, window: Arc<Window>) -> Result<(), String> {
        let context = Context::new(Arc::clone(&window)).map_err(|error| error.to_string())?;
        let mut surface =
            Surface::new(&context, Arc::clone(&window)).map_err(|error| error.to_string())?;
        let size = window.inner_size();
        if let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        {
            surface
                .resize(width, height)
                .map_err(|error| error.to_string())?;
            super::render::resize_framebuffer(size.width, size.height)?;
            self.surface_size = Some(size);
        }
        self.context = Some(context);
        self.surface = Some(surface);
        self.window = Some(window);
        Ok(())
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        let Some(surface) = self.surface.as_mut() else {
            return;
        };
        let Some(window) = self.window.as_ref() else {
            return;
        };
        let size = window.inner_size();
        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            if is_quit_requested() {
                (self.frame)();
                event_loop.exit();
            }
            return;
        };
        if self.surface_size != Some(size) {
            if let Err(error) = surface.resize(width, height) {
                self.fail(event_loop, error);
                return;
            }
            if let Err(error) = super::render::resize_framebuffer(size.width, size.height) {
                self.fail(event_loop, error);
                return;
            }
            self.surface_size = Some(size);
        }
        let now = Instant::now();
        TIME.with(|time| time.set(now.duration_since(self.started).as_secs_f64()));
        FRAME_TIME.with(|time| time.set(now.duration_since(self.previous_frame).as_secs_f32()));
        self.previous_frame = now;
        let keep_running = (self.frame)();
        INPUT.with(|state| {
            let mut state = state.borrow_mut();
            state.end_frame();
        });
        if !keep_running {
            event_loop.exit();
            return;
        }
        let mut buffer = match surface.buffer_mut() {
            Ok(buffer) => buffer,
            Err(error) => {
                self.fail(event_loop, error);
                return;
            }
        };
        super::render::with_framebuffer(|pixels| {
            let count = buffer.len().min(pixels.len());
            buffer[..count].copy_from_slice(&pixels[..count]);
        });
        if let Err(error) = buffer.present() {
            self.fail(event_loop, error);
            return;
        }
        if BENCHMARK.with(Cell::get) {
            let (started, frames) = self.benchmark.get_or_insert((now, 0));
            *frames += 1;
            let elapsed = started.elapsed();
            if elapsed >= Duration::from_secs(1) {
                println!("{:.1} FPS", *frames as f64 / elapsed.as_secs_f64());
                self.benchmark = Some((Instant::now(), 0));
            }
        } else {
            self.benchmark = None;
        }
    }

    fn push_text(&self, text: &str) {
        INPUT.with(|input| {
            input
                .borrow_mut()
                .chars
                .extend(text.chars().filter(|ch| !ch.is_control()))
        });
    }
}
impl ApplicationHandler for Application {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let width = self.config.window_width.max(1) as u32;
        let height = self.config.window_height.max(1) as u32;
        let size: winit::dpi::Size = if self.config.high_dpi {
            LogicalSize::new(f64::from(width), f64::from(height)).into()
        } else {
            PhysicalSize::new(width, height).into()
        };
        let icon = self.config.icon.as_ref().and_then(to_window_icon);
        let attributes: WindowAttributes = Window::default_attributes()
            .with_title(&self.config.window_title)
            .with_inner_size(size)
            .with_resizable(self.config.window_resizable)
            .with_window_icon(icon)
            .with_fullscreen(
                self.config
                    .fullscreen
                    .then_some(Fullscreen::Borderless(None)),
            );
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                self.fail(event_loop, error);
                return;
            }
        };
        WINDOW_REF.with(|slot| *slot.borrow_mut() = Some(Arc::downgrade(&window)));
        if let Err(error) = self.create_surface(Arc::clone(&window)) {
            self.fail(event_loop, error);
            return;
        }
        if let Some(initialize) = self.initialize.take() {
            initialize();
        }
        window.request_redraw();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                INPUT.with(|input| input.borrow_mut().quit_requested = true);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::Resized(size) => {
                if let (Some(surface), Some(width), Some(height)) = (
                    &mut self.surface,
                    NonZeroU32::new(size.width),
                    NonZeroU32::new(size.height),
                ) {
                    if let Err(error) = surface.resize(width, height) {
                        self.fail(event_loop, error);
                        return;
                    }
                    if let Err(error) = super::render::resize_framebuffer(size.width, size.height) {
                        self.fail(event_loop, error);
                        return;
                    }
                    self.surface_size = Some(size);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key
                    && let Some(key) = map_key(code)
                {
                    INPUT.with(|input| {
                        let mut input = input.borrow_mut();
                        match event.state {
                            ElementState::Pressed => input.press(key),
                            ElementState::Released => input.release(key),
                        }
                    });
                }
                if event.state == ElementState::Pressed
                    && let Some(text) = event.text.as_ref()
                {
                    self.push_text(text);
                }
            }
            WindowEvent::Ime(Ime::Commit(text)) => self.push_text(&text),
            WindowEvent::Focused(false) => INPUT.with(|input| {
                let mut input = input.borrow_mut();
                let released: Vec<_> = input.pressed.drain().collect();
                input.just_released.extend(released);
                input.just_pressed.clear();
                input.modifiers_at_press.clear();
            }),
            WindowEvent::RedrawRequested => self.redraw(event_loop),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(window) = &self.window else {
            return;
        };
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }
        let next_frame = self.previous_frame + FRAME_PERIOD;
        if BENCHMARK.with(Cell::get) || Instant::now() >= next_frame {
            event_loop.set_control_flow(ControlFlow::Wait);
            window.request_redraw();
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(next_frame));
        }
    }
}

fn to_window_icon(icon: &Icon) -> Option<WinitIcon> {
    WinitIcon::from_rgba(icon.big.to_vec(), 64, 64).ok()
}

fn map_key(key: WinitKey) -> Option<KeyCode> {
    use KeyCode as K;
    use WinitKey as W;
    Some(match key {
        W::KeyA => K::A,
        W::KeyB => K::B,
        W::KeyC => K::C,
        W::KeyD => K::D,
        W::KeyE => K::E,
        W::KeyF => K::F,
        W::KeyG => K::G,
        W::KeyH => K::H,
        W::KeyI => K::I,
        W::KeyJ => K::J,
        W::KeyK => K::K,
        W::KeyL => K::L,
        W::KeyM => K::M,
        W::KeyN => K::N,
        W::KeyO => K::O,
        W::KeyP => K::P,
        W::KeyQ => K::Q,
        W::KeyR => K::R,
        W::KeyS => K::S,
        W::KeyT => K::T,
        W::KeyU => K::U,
        W::KeyV => K::V,
        W::KeyW => K::W,
        W::KeyX => K::X,
        W::KeyY => K::Y,
        W::KeyZ => K::Z,
        W::Digit0 => K::Key0,
        W::Digit1 => K::Key1,
        W::Digit2 => K::Key2,
        W::Digit3 => K::Key3,
        W::Digit4 => K::Key4,
        W::Digit5 => K::Key5,
        W::Digit6 => K::Key6,
        W::Digit7 => K::Key7,
        W::Digit8 => K::Key8,
        W::Digit9 => K::Key9,
        W::Numpad0 => K::Kp0,
        W::Numpad1 => K::Kp1,
        W::Numpad2 => K::Kp2,
        W::Numpad3 => K::Kp3,
        W::Numpad4 => K::Kp4,
        W::Numpad5 => K::Kp5,
        W::Numpad6 => K::Kp6,
        W::Numpad7 => K::Kp7,
        W::Numpad8 => K::Kp8,
        W::Numpad9 => K::Kp9,
        W::NumpadEnter => K::KpEnter,
        W::Space => K::Space,
        W::Enter => K::Enter,
        W::Escape => K::Escape,
        W::Tab => K::Tab,
        W::Backspace => K::Backspace,
        W::Pause => K::Pause,
        W::ArrowUp => K::Up,
        W::ArrowDown => K::Down,
        W::ArrowLeft => K::Left,
        W::ArrowRight => K::Right,
        W::Home => K::Home,
        W::End => K::End,
        W::PageUp => K::PageUp,
        W::PageDown => K::PageDown,
        W::ControlLeft => K::LeftControl,
        W::ControlRight => K::RightControl,
        W::AltLeft => K::LeftAlt,
        W::AltRight => K::RightAlt,
        W::SuperLeft => K::LeftSuper,
        W::SuperRight => K::RightSuper,
        W::ShiftLeft => K::LeftShift,
        W::ShiftRight => K::RightShift,
        W::Comma => K::Comma,
        W::Period => K::Period,
        W::Slash => K::Slash,
        W::Backslash => K::Backslash,
        W::Minus => K::Minus,
        W::Equal => K::Equal,
        W::BracketLeft => K::LeftBracket,
        W::BracketRight => K::RightBracket,
        W::F1 => K::F1,
        W::F2 => K::F2,
        W::F3 => K::F3,
        W::F4 => K::F4,
        W::F5 => K::F5,
        W::F6 => K::F6,
        W::F7 => K::F7,
        W::F8 => K::F8,
        W::F9 => K::F9,
        W::F10 => K::F10,
        W::F11 => K::F11,
        W::F12 => K::F12,
        W::PrintScreen => K::PrintScreen,
        _ => return None,
    })
}

#[cfg(test)]
mod input_tests {
    use super::{InputState, KeyCode};

    #[test]
    fn modifier_snapshot_survives_modifier_release_in_same_frame() {
        let mut input = InputState::default();
        input.press(KeyCode::LeftAlt);
        input.press(KeyCode::F4);
        input.release(KeyCode::F4);
        input.release(KeyCode::LeftAlt);

        assert!(input.is_pressed_with_modifier(KeyCode::F4, KeyCode::LeftAlt));
        assert!(input.is_pressed_with_any_modifier(KeyCode::LeftAlt));
        assert!(!input.pressed.contains(&KeyCode::LeftAlt));
    }

    #[test]
    fn held_modifier_is_remembered_across_frames() {
        let mut input = InputState::default();
        input.press(KeyCode::LeftControl);
        input.end_frame();
        assert!(input.pressed.contains(&KeyCode::LeftControl));

        input.press(KeyCode::S);
        input.release(KeyCode::S);
        input.release(KeyCode::LeftControl);

        assert!(input.is_pressed_with_modifier(KeyCode::S, KeyCode::LeftControl));
        assert!(input.is_pressed_with_any_modifier(KeyCode::LeftControl));
        input.end_frame();
        assert!(!input.is_pressed_with_modifier(KeyCode::S, KeyCode::LeftControl));
    }

    #[test]
    fn key_press_without_modifier_does_not_inherit_a_later_modifier() {
        let mut input = InputState::default();
        input.press(KeyCode::F4);
        input.press(KeyCode::LeftAlt);
        assert!(!input.is_pressed_with_modifier(KeyCode::F4, KeyCode::LeftAlt));
    }

    #[test]
    fn key_repeat_does_not_overwrite_the_initial_modifier_snapshot() {
        let mut input = InputState::default();
        input.press(KeyCode::LeftAlt);
        input.press(KeyCode::F4);
        input.release(KeyCode::LeftAlt);
        input.press(KeyCode::F4);
        assert!(input.is_pressed_with_modifier(KeyCode::F4, KeyCode::LeftAlt));
    }
}
