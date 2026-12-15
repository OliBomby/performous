//! Draw in the same order as the animated reads. In particular, sustain
//! tails sample the live audio clock individually and use the platform
//! random sequence shared with whammy and miss sounds.
use super::BandSession;
use crate::guitar::{
    TailRow, bar,
    ffi::{RenderedFret, Tint},
    fill_strip, fret_color, fret_x, fret_y, shake, tail, tail_strip,
};
use crate::{
    display::{
        self,
        ffi::{Layer, Matrix},
    },
    graph::ffi::Counters,
    instrument::{
        Artwork, Overlay, Tracks,
        art::DrawResult,
        ffi::{Band, BandInfo, NeckScene, Painter, Primitives, Texture, Vertex, Window},
    },
};
use cxx::SharedPtr;
use std::pin::Pin;

pub struct Neck {
    alternate: Option<Box<crate::textures::Prefetch>>,
    counters: Counters,
    board: SharedPtr<Texture>,
    fret: Vec<Vertex>,
    cap: Vec<Vertex>,
    glow: SharedPtr<Texture>,
    tap: SharedPtr<Texture>,
    power_flame: SharedPtr<Texture>,
    flame: SharedPtr<Texture>,
    fill: SharedPtr<Texture>,
    bright_tail: SharedPtr<Texture>,
    tail: SharedPtr<Texture>,
}

pub fn neck(
    painter: &Painter,
    tracks: &mut Tracks,
    band: &Band,
    slot: usize,
    drums: bool,
) -> Result<Box<Neck>, Box<dyn std::error::Error>> {
    let tail = painter.image("tail.svg")?;
    let bright_tail = painter.image("tail_glow.svg")?;
    let fill = painter.image("tail_drumfill.svg")?;
    let flame = painter.image("flame.svg")?;
    let power_flame = painter.image("flame_godmode.svg")?;
    let tap = painter.image("tap.svg")?;
    let glow = painter.image("neck_glow.svg")?;
    tracks.add_band(band);
    if !tracks.start(slot) {
        return Err(if drums {
            "No drum tracks found"
        } else {
            "No guitar tracks found"
        }
        .into());
    }
    let model = |name| -> Result<_, Box<dyn std::error::Error>> {
        let mut vertices = Vec::new();
        crate::textures::load_obj(&painter.theme_path(name)?, 1., &mut vertices)?;
        Ok(vertices)
    };
    Ok(Box::new(Neck {
        alternate: None,
        tail,
        bright_tail,
        fill,
        flame,
        power_flame,
        tap,
        glow,
        fret: model("fret.obj")?,
        cap: model("fret_tap.obj")?,
        board: SharedPtr::null(),
        counters: crate::graph::counters(painter)?,
    }))
}

impl Tint {
    fn tint_matrix(&self) -> Matrix {
        let [r, g, b, a] = self.channels;
        display::diagonal(a * r, a * g, a * b, a)
    }

    fn glow_matrix(&self) -> Matrix {
        let [r, g, b, a] = self.channels;
        display::diagonal(r, g, b, a)
    }
}

impl Neck {
    pub fn choose(&mut self, painter: &Painter, tracks: &Tracks) -> crate::graph::AssetResult<()> {
        self.board = painter.image(tracks.neck())?;
        self.alternate =
            crate::textures::prefetch_skin(painter.settings(), tracks.alternate_neck());
        Ok(())
    }

    pub fn has_skin(&self) -> bool {
        !self.board.is_null()
    }

    pub fn draw(
        &mut self,
        mut gpu: Pin<&mut Primitives>,
        window: Pin<&mut Window>,
        session: &mut BandSession,
        art: &mut Artwork,
        overlay: &mut Overlay,
        frame: NeckScene<'_>,
    ) -> DrawResult {
        let painter = frame.painter;
        let height = painter.screen_height();
        let view = display::projection(height, overlay.center(), 0., 0.75);
        painter.transformed(window, Layer::Frustum, &view, |mut window| {
            let jump = if session.game.drums() {
                session.effects.jump()
            } else {
                0.
            };
            let tilt = display::neck_transform(height, 1.4, overlay.neck_width(), jump);
            painter.transformed(window.as_mut(), Layer::Projection, &tilt, |window| {
                let mut pass = Pass {
                    painter,
                    window,
                    gpu: gpu.as_mut(),
                    skin: self,
                };
                session.draw_neck(&frame, &art.button, &mut pass)
            })?;

            let glow = session.effects.neck_glow();
            if glow.channels[3] > 0. {
                painter.transformed(
                    window.as_mut(),
                    Layer::Color,
                    &glow.glow_matrix(),
                    |window| {
                        let mut area = painter.area(&self.glow);
                        area.screen_bottom(0.)
                            .middle(0.)
                            .fixed_width(overlay.neck_width());
                        painter.image_at(window, &self.glow, &area)
                    },
                )?;
            }
            art.band_info(
                painter,
                window,
                session,
                overlay,
                &mut self.counters,
                BandInfo {
                    time: frame.time,
                    menu: frame.menu,
                },
            )
        })
    }
}

struct Pass<'a> {
    painter: &'a Painter,
    window: Pin<&'a mut Window>,
    gpu: Pin<&'a mut Primitives>,
    skin: &'a Neck,
}

impl Pass<'_> {
    fn bar(&mut self, color: Tint, vertices: &[Vertex]) -> Result<(), cxx::Exception> {
        self.painter.transformed(
            self.window.as_mut(),
            Layer::Color,
            &color.tint_matrix(),
            |window| {
                self.gpu.as_mut().solid(window)?;
                self.gpu.strip(vertices, false)?;
                self.gpu.as_mut().release();
                Ok(())
            },
        )
    }

    fn button(
        &mut self,
        button: &Texture,
        x: f32,
        y: f32,
        color: Tint,
        level: f32,
    ) -> Result<(), cxx::Exception> {
        let mut area = self.painter.area(button);
        area.center(y).middle(x);
        self.painter.transformed(
            self.window.as_mut(),
            Layer::Color,
            &color.tint_matrix(),
            |window| self.painter.image_at(window, button, &area),
        )?;
        let tap = display::diagonal(level, level, level, 1.);
        self.painter
            .transformed(self.window.as_mut(), Layer::Color, &tap, |window| {
                self.painter.image_at(window, &self.skin.tap, &area)
            })
    }

    fn model(
        &mut self,
        vertices: &[Vertex],
        x: f32,
        y: f32,
        scale: f32,
        color: Tint,
    ) -> Result<(), cxx::Exception> {
        self.painter.transformed(
            self.window.as_mut(),
            Layer::Color,
            &color.tint_matrix(),
            |window| {
                let transform = display::positioned(x, y, 0., scale);
                self.painter
                    .transformed(window, Layer::Model, &transform, |window| {
                        self.gpu.object(window, vertices)
                    })
            },
        )
    }
}

#[derive(Default)]
pub(super) struct Buffers {
    visible: Vec<RenderedFret>,
    strip: Vec<TailRow>,
    vertices: Vec<Vertex>,
}

fn pads(drums: bool) -> std::ops::Range<u32> {
    u32::from(drums)..5
}

// Unlike the cursor and notes, the drum fill is never mirrored.
fn fill_lane(fret: u32, drums: bool, rows: &[TailRow], vertices: &mut Vec<Vertex>) {
    tail_strip(
        fret_x(fret, drums, false),
        rows,
        fret_color(fret, drums),
        0.,
        vertices,
    );
}

impl BandSession {
    fn draw_neck(
        &mut self,
        frame: &NeckScene<'_>,
        button: &Texture,
        pass: &mut Pass<'_>,
    ) -> Result<(), cxx::Exception> {
        let (time, joining, menu, lefty) = (frame.time, frame.joining, frame.menu, frame.lefty);
        let skin = pass.skin;
        let drums = self.game.drums();
        let Buffers {
            visible,
            strip,
            vertices,
        } = &mut self.buffers;
        pass.gpu.as_mut().bind(pass.window.as_mut(), &skin.board)?;
        self.game.neck_strip(time, frame.beats, vertices);
        pass.gpu.strip(vertices, false)?;
        pass.gpu.as_mut().release();

        if !menu {
            let level = self.effects.brightness(0);
            bar(0., 0.01, vertices);
            pass.bar(
                Tint {
                    channels: [level, level, level, 1.],
                },
                vertices,
            )?;
            for fret in pads(drums) {
                let x = fret_x(fret, drums, lefty);
                let tap = self.effects.brightness(fret + u32::from(!drums));
                let color = self.game.fret_tint(fret, time);
                pass.button(button, x, fret_y(0.), color, tap)?;
            }
        }

        pass.gpu.as_mut().depth(true)?;
        let fill = self
            .effects
            .prepare_notes(&self.game, time, joining, visible);
        if fill.visible {
            fill_strip(fill.begin, fill.end, strip);
            for fret in pads(drums) {
                fill_lane(fret, drums, strip, vertices);
                pass.gpu.as_mut().bind(pass.window.as_mut(), &skin.fill)?;
                pass.gpu.strip(vertices, false)?;
                pass.gpu.as_mut().release();
            }
        }

        for note in visible {
            if note.kick {
                bar(note.begin, 0.015, vertices);
                pass.bar(note.color, vertices)?;
                continue;
            }
            let x = fret_x(note.fret, drums, lefty);
            let head = &note.head;
            let scale = if head.sustain {
                let image = if note.glow {
                    &skin.bright_tail
                } else {
                    &skin.tail
                };
                pass.gpu.as_mut().bind(pass.window.as_mut(), image)?;
                let now = frame.output.position();
                tail(head, note.glow, now, note.whammy, strip);
                shake(strip, || crate::platform::random::draw().centered());
                tail_strip(x, strip, note.color, note.whammy, vertices);
                pass.gpu.strip(vertices, true)?;
                1.
            } else {
                head.scale
            };
            // A sustain keeps its texture bound through the fret model.
            pass.model(&skin.fret, x, head.y, scale, note.color)?;
            if head.sustain {
                pass.gpu.as_mut().release();
            }
            if note.cap > 0. {
                let tint = Tint {
                    channels: [note.cap, note.cap, note.cap, note.cap_scale],
                };
                pass.model(&skin.cap, x, head.cap, note.cap_scale, tint)?;
            }
        }
        pass.gpu.as_mut().depth(false)?;

        for fret in 0..5 {
            let powered = !(drums && fret == 0) && self.game.starpower() > f64::from(0.01_f32);
            self.effects.flames(fret, drums, lefty, vertices);
            if !vertices.is_empty() {
                let image = if powered {
                    &skin.power_flame
                } else {
                    &skin.flame
                };
                pass.gpu.as_mut().bind(pass.window.as_mut(), image)?;
                pass.gpu.triangles(vertices)?;
                pass.gpu.as_mut().release();
            }
        }
        pass.gpu.as_mut().solid(pass.window.as_mut())?;
        self.effects.meter(vertices);
        pass.gpu.triangles(vertices)?;
        pass.gpu.as_mut().release();
        Ok(())
    }
}

#[test]
fn drum_fill_starts_after_the_kick_and_keeps_left_to_right_pad_colors() {
    let mut strip = vec![];
    let mut vertices = vec![];
    fill_strip(0., 1., &mut strip);
    let mut centers = vec![];
    for fret in pads(true) {
        fill_lane(fret, true, &strip, &mut vertices);
        centers.push((vertices[0].position[0] + vertices[1].position[0]) * 0.5);
        assert_eq!(
            &vertices[0].color[..3],
            &fret_color(fret, true).channels[..3]
        );
    }
    assert_eq!(centers, [-1.5, -0.5, 0.5, 1.5]);
    assert_eq!(pads(false).len(), 5);
}

#[test]
fn cap_opacity_scales_brightness_once_and_neck_glow_keeps_raw_channels() {
    let color = Tint {
        channels: [0.75, 0.75, 0.75, 0.5],
    };
    assert_eq!(
        color.tint_matrix().values,
        crate::display::diagonal(0.375, 0.375, 0.375, 0.5).values
    );
    assert_eq!(
        color.glow_matrix().values,
        crate::display::diagonal(0.75, 0.75, 0.75, 0.5).values
    );
}
