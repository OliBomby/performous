pub mod render;
pub mod window;

pub mod prelude {
    pub use super::render::*;
    pub use super::window::{
        KeyCode, get_char_pressed, get_frame_time, get_time, is_key_down, is_key_pressed,
        is_key_pressed_with_any_modifier, is_key_pressed_with_modifier, is_key_released,
        is_quit_requested, set_fullscreen,
    };
}
