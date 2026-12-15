//! Draw vocal staff layers in order with one wave texture binding for all
//! microphones on the same part.
use super::{
    Graph,
    ffi::{Painter, Rank, SingerPosition, StaffFrame, Strip, Style, Texture, WaveMesh, Window},
    graph,
    skins::{SingerLabels, singer_labels},
};
use crate::{
    charts::ffi::VocalPart,
    display::{self, ffi::Layer},
    playback::Singers,
    sing::ffi::VocalFrame,
    textures::{
        ffi::{Layout, Uv},
        rectangle,
    },
};
use cxx::SharedPtr;
use std::pin::Pin;

type DrawResult = Result<(), Box<dyn std::error::Error>>;

pub(crate) struct VocalArt {
    labels: SingerLabels,
    icon: SharedPtr<Texture>,
    graph: Box<Graph>,
    mesh: WaveMesh,
    art: StaffArt,
}

struct StaffArt {
    lines: SharedPtr<Texture>,
    wave: SharedPtr<Texture>,
    star: SharedPtr<Texture>,
    glow: SharedPtr<Texture>,
    note: SharedPtr<Texture>,
    highlight: SharedPtr<Texture>,
    freestyle: SharedPtr<Texture>,
    freestyle_highlight: SharedPtr<Texture>,
    gold: SharedPtr<Texture>,
    gold_highlight: SharedPtr<Texture>,
}

impl VocalArt {
    pub fn load(
        painter: &Painter,
        part: &mut VocalPart,
        mode: u32,
    ) -> crate::graph::AssetResult<Self> {
        let art = StaffArt {
            lines: painter.image("notelines.svg")?,
            wave: painter.image("wave.svg")?,
            star: painter.image("star.svg")?,
            glow: painter.image("star_glow.svg")?,
            note: painter.image("notebar.svg")?,
            highlight: painter.image("notebar_hi.svg")?,
            freestyle: painter.image("notebarfs.svg")?,
            freestyle_highlight: painter.image("notebarfs_hi.svg")?,
            gold: painter.image("notebargold.svg")?,
            gold_highlight: painter.image("notebargold_hi.svg")?,
        };
        Ok(Self {
            art,
            graph: graph(part, mode),
            mesh: WaveMesh::default(),
            labels: singer_labels(painter)?,
            icon: painter.image("sing_pbox.svg")?,
        })
    }

    pub fn staff(
        &mut self,
        painter: &Painter,
        window: Pin<&mut Window>,
        part: &VocalPart,
        singers: &Singers,
        frame: &VocalFrame,
        position: SingerPosition,
    ) -> DrawResult {
        self.graph.prepare(
            part,
            frame.scene.time,
            position,
            frame.difficulty,
            painter.area(&self.art.freestyle).aspect,
        )?;
        let staff = self.graph.frame();
        if staff.alpha == 0. {
            return Ok(());
        }
        painter.alpha(window, staff.alpha, |mut window| {
            self.art.notes(painter, window.as_mut(), staff)?;
            if frame.pitch && !part.line.notes.is_empty() {
                let mesh = &mut self.mesh;
                mesh.vertices.clear();
                mesh.strips.clear();
                for &index in singers.wave_order() {
                    let wave = singers.wave(index);
                    if wave.name == part.name {
                        staff.view.append_wave(
                            &part.line.notes,
                            &wave.pitch,
                            part.tuning,
                            staff.wave_width,
                            wave.color,
                            mesh,
                        );
                    }
                }
                painter.strips(
                    window.as_mut(),
                    &self.art.wave,
                    &mesh.vertices,
                    &mesh.strips,
                )?;
            }
            self.art.stars(painter, window, staff)
        })?;
        Ok(())
    }

    pub fn score(
        &mut self,
        painter: &Painter,
        mut window: Pin<&mut Window>,
        singers: &mut Singers,
        name: &str,
        position: SingerPosition,
    ) -> DrawResult {
        singers.prepare_scores(name, position);
        for row in singers.score_rows() {
            let slot = row.slot;
            let color = row.color;
            let layout = &row.layout;
            let score = &mut self.labels.scores[slot];
            score.prepare(painter, row.text.as_bytes())?;
            let mut area = painter.area(&self.icon);
            layout.place_score(&mut area, score.area());
            painter.tinted(window.as_mut(), color, |mut window| {
                painter.image_at(window.as_mut(), &self.icon, &area)?;
                score.draw_simple(painter, window)
            })?;
            if let Some(key) = rank_text(layout.rank) {
                let rank = &mut self.labels.ranks[slot];
                rank.prepare(painter, painter.translate(key)?.as_bytes())?;
                layout.place_rank(rank.area());
                let mut tint = color;
                tint.a = layout.rank_alpha;
                painter.tinted(window.as_mut(), tint, |window| {
                    rank.draw_simple(painter, window)
                })?;
            }
        }
        Ok(())
    }
}

fn rank_text(rank: Rank) -> Option<&'static str> {
    match rank {
        Rank::Perfect => Some("Perfect"),
        Rank::Excellent => Some("Excellent"),
        Rank::Great => Some("Great"),
        Rank::Good => Some("Good"),
        Rank::Ok => Some("OK"),
        _ => None,
    }
}

impl Painter {
    fn quad(
        &self,
        window: Pin<&mut Window>,
        image: &Texture,
        area: Layout,
        uv: Uv,
    ) -> Result<(), cxx::Exception> {
        self.paint_quad(
            window,
            image,
            &area.quad(self.screen_height(), uv, false, &[]),
        )
    }
}

impl StaffArt {
    fn notes(
        &self,
        painter: &Painter,
        mut window: Pin<&mut Window>,
        frame: &StaffFrame,
    ) -> Result<(), cxx::Exception> {
        painter.quad(
            window.as_mut(),
            &self.lines,
            rectangle(frame.x, frame.y, frame.width, frame.height),
            Uv {
                top: frame.texture_top,
                bottom: frame.texture_bottom,
                ..Uv::FULL
            },
        )?;
        for item in &frame.bars {
            if item.style == Style::Freestyle {
                let strip = &item.strip;
                let area = rectangle(strip.x, strip.y, strip.width, strip.height);
                let mut paint = |texture: &Texture, offset: f32| {
                    let right = offset + area.aspect / painter.area(texture).aspect;
                    painter.quad(
                        window.as_mut(),
                        texture,
                        area,
                        Uv {
                            left: offset,
                            right,
                            ..Uv::FULL
                        },
                    )
                };
                paint(&self.freestyle, strip.offset)?;
                if item.power > 0. {
                    paint(
                        &self.freestyle_highlight,
                        crate::platform::random::draw().unit() as f32,
                    )?;
                }
                continue;
            }
            let (base, highlight) = if item.style == Style::Golden {
                (&self.gold, &self.gold_highlight)
            } else {
                (&self.note, &self.highlight)
            };
            let vertices = &item.bar.vertices;
            let strip = [Strip {
                first: 0,
                count: vertices.len(),
            }];
            painter.strips(window.as_mut(), base, vertices, &strip)?;
            if item.power > 0. {
                painter.alpha(window.as_mut(), item.power, |window| {
                    painter.strips(window, highlight, vertices, &strip)
                })?;
            }
        }
        Ok(())
    }

    fn stars(
        &self,
        painter: &Painter,
        mut window: Pin<&mut Window>,
        frame: &StaffFrame,
    ) -> Result<(), cxx::Exception> {
        for award in &frame.stars {
            let star = &award.star;
            let transform = display::star_transform(star.x, star.y, star.rotation);
            painter.transformed(window.as_mut(), Layer::Model, &transform, |mut window| {
                let size = star.zoom * 1.2;
                painter.tinted(window.as_mut(), award.color, |window| {
                    painter.quad(window, &self.glow, rectangle(0., 0., size, size), Uv::FULL)
                })?;
                painter.quad(
                    window,
                    &self.star,
                    rectangle(0., 0., star.zoom, star.zoom),
                    Uv::FULL,
                )
            })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        charts::ffi::SungNote,
        graph::{
            ffi::{Pitch, WaveMesh},
            project,
        },
        vocals::ffi::StarColor,
    };

    #[test]
    fn pitch_strips_do_not_join_across_microphones() {
        let view = project(0.06, 72., 60., 0.5, 0., 0.);
        let notes = [SungNote {
            pitch: 69.,
            end: 1.,
            kind: b':',
            ..Default::default()
        }];
        let pitch = [Pitch {
            frequency: 440.,
            db: -20.,
        }; 6];
        let mut mesh = WaveMesh::default();
        for r in [0.2, 0.8] {
            view.append_wave(
                &notes,
                &pitch,
                440.,
                0.5,
                StarColor {
                    r,
                    g: 0.,
                    b: 1.,
                    a: 1.,
                },
                &mut mesh,
            );
        }
        assert_eq!(mesh.strips.len(), 2);
        let first = &mesh.strips[0];
        let second = &mesh.strips[1];
        assert_eq!(first.first + first.count, second.first);
        assert_eq!(second.first + second.count, mesh.vertices.len());
        assert_eq!(mesh.vertices[first.first].color[0], 0.2);
        assert_eq!(mesh.vertices[second.first].color[0], 0.8);
    }
}
