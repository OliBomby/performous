//! Shader stages in compilation order, theme source expansion and driver logs.
mod program;
use crate::assets::read_file;
use ffi::{Source, Stage};
pub use program::{Programs, programs};
use std::io;

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "shaders")]
pub mod ffi {
    #[derive(Debug, PartialEq, Eq)]
    enum Stage {
        Geometry,
        Vertex,
        Fragment,
    }
    struct Source {
        program: String,
        file: String,
        defines: String,
        stage: Stage,
    }
    #[derive(Debug, Default)]
    struct Handles {
        color: u32,
        texture: u32,
        object: u32,
        dance: u32,
    }

    struct Buffers {
        array: u32,
        vertices: u32,
        uniforms: u32,
    }

    // SAFETY: the renderer owns this driver and uses it on the GL thread.
    // Uploads copy bytes before returning. Driver calls retain no borrows.
    unsafe extern "C++" {
        include!("shaderhost.hh");
        include!("performous-core/src/display.rs.h");
        #[namespace = "display"]
        type Uniforms = crate::display::ffi::Uniforms;
        #[namespace = "display"]
        type VertexLayout = crate::display::ffi::VertexLayout;
        type Driver;
        fn create_buffers(self: &Driver, layout: &VertexLayout) -> Result<Buffers>;
        fn delete_buffers(self: &Driver, buffers: &Buffers);
        include!("performous-core/src/assets.rs.h");
        #[namespace = "assets"]
        type Installation = crate::assets::Installation;
        fn error(self: &Driver) -> u32;
        fn new_stage(self: &Driver, kind: u32) -> u32;
        fn upload(self: &Driver, id: u32, bytes: &[u8]) -> Result<()>;
        fn compile(self: &Driver, id: u32);
        fn compiled(self: &Driver, id: u32) -> bool;
        fn new_program(self: &Driver) -> u32;
        fn attach(self: &Driver, program: u32, stage: u32);
        fn link(self: &Driver, program: u32);
        fn detach(self: &Driver, program: u32, stage: u32);
        fn linked(self: &Driver, id: u32) -> bool;
        fn info_size(self: &Driver, id: u32, stage: bool) -> i32;
        fn read_info(self: &Driver, id: u32, stage: bool, bytes: &mut [u8]) -> i32;
        fn activate(self: &Driver, program: u32);
        fn bind_uniforms(self: &Driver, buffer: u32);
        fn bind_block(
            self: &Driver,
            program: u32,
            buffer: u32,
            name: &str,
            slot: u32,
            offset: usize,
            size: usize,
        ) -> Result<()>;
        fn location(self: &Driver, program: u32, name: &str) -> Result<i32>;
        fn delete_stage(self: &Driver, id: u32);
        fn delete_program(self: &Driver, id: u32);
    }

    extern "Rust" {
        type Programs;
        fn programs(driver: UniquePtr<Driver>) -> Result<Box<Programs>>;
        fn build(
            self: &mut Programs,
            stereo: bool,
            blocks: &Uniforms,
            assets: &Installation,
            theme: &str,
        ) -> Result<Handles>;
        fn reset(self: &mut Programs);
        fn uniform(self: &mut Programs, program: &str, name: &str) -> Result<i32>;
    }
}

const TEXTURE: &str = "#define ENABLE_TEXTURING\n#define ENABLE_VERTEX_COLOR\n";
const PROGRAMS: [(&str, &str, &str); 4] = [
    (
        "color",
        "shaders/core.vert",
        "#define ENABLE_VERTEX_COLOR\n",
    ),
    ("texture", "shaders/core.vert", TEXTURE),
    ("3dobject", "shaders/core.vert", "#define ENABLE_LIGHTING\n"),
    ("dancenote", "shaders/dancenote.vert", TEXTURE),
];

pub fn sources(stereo: bool) -> Vec<Source> {
    let mut list = Vec::with_capacity(if stereo { 12 } else { 8 });
    if stereo {
        // Geometry is compiled for all programs before any program defines are set.
        for (program, _, _) in PROGRAMS {
            list.push(Source {
                program: program.into(),
                file: "shaders/stereo3d.geom".into(),
                defines: String::new(),
                stage: Stage::Geometry,
            });
        }
    }
    for (program, vertex, defines) in PROGRAMS {
        for (file, stage) in [
            (vertex, Stage::Vertex),
            ("shaders/core.frag", Stage::Fragment),
        ] {
            list.push(Source {
                program: program.into(),
                file: file.into(),
                defines: defines.into(),
                stage,
            });
        }
    }
    list
}

impl Source {
    /// Pass a NUL-terminated buffer to glShaderSource, preserving non-UTF-8
    /// bytes in comments. As in the original loader, only the first marker changes.
    pub fn read(&self, path: &[u8]) -> io::Result<Vec<u8>> {
        let mut bytes = read_file(path)?;
        if let Some(end) = bytes.iter().position(|&b| b == 0) {
            bytes.truncate(end);
        }
        const MARKER: &[u8] = b"//DEFINES";
        bytes
            .try_reserve(self.defines.len() + 1)
            .map_err(io::Error::other)?;
        if !self.defines.is_empty()
            && let Some(start) = bytes.windows(MARKER.len()).position(|w| w == MARKER)
        {
            bytes.splice(start..start + MARKER.len(), self.defines.bytes());
        }
        bytes.push(0);
        Ok(bytes)
    }
}

pub fn diagnostic(program: &str, text: &[u8], indent: &str) -> String {
    // Older Radeon drivers report a prefix of this message on successful links.
    const SUCCESS: &[u8] =
        b"Vertex shader(s) linked, fragment shader(s) linked, geometry shader(s) linked.";
    if SUCCESS.starts_with(text) {
        return String::new();
    }
    let text = String::from_utf8_lossy(text);
    let mut message = format!("Shader={program}: ");
    for (index, line) in text.split_inclusive('\n').enumerate() {
        if index > 0 {
            message.push_str(indent);
        }
        message.push_str(line);
    }
    message
}
