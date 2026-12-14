//! The render thread drains completed scoring ticks in microphone order.
//! Players refer to the chosen part by index. Several can sing the same part.
use super::ffi::{ScoreRow, SingerResult, Wave};
use crate::animation::Animation;
use crate::charts::ffi::VocalParts;
use crate::graph::{
    ffi::{Pitch, SingerPosition},
    score_layout,
};
use crate::scores::{active, ffi::Category};
use crate::vocals::{
    Session,
    ffi::{Feedback, StarColor, Updates},
};

struct Player {
    part: usize,
    wave: Wave,
    feedback: Feedback,
    flash: Animation,
}

impl Player {
    fn score(&self) -> u32 {
        (10000.0 * self.feedback.score) as u32
    }
}

#[derive(Default)]
pub struct Singers {
    players: Vec<Player>,
    order: Vec<usize>,
    rows: Vec<ScoreRow>,
    updates: Updates,
}

pub fn singers() -> Box<Singers> {
    Box::default()
}

impl Singers {
    pub fn clear(&mut self) {
        self.players.clear();
        self.order.clear();
        self.rows.clear();
        self.updates = Updates::default();
    }

    pub fn join(
        &mut self,
        session: &mut Session,
        vocals: &mut VocalParts,
        part: u16,
        color: StarColor,
    ) -> f64 {
        let part = usize::from(part);
        let track = vocals.at_index(part);
        track.highlights.reset_power(track.line.notes.len());
        session.add_voice(&track.line.notes, track.factor, track.end);
        self.order.push(self.players.len());
        self.players.push(Player {
            part,
            wave: Wave {
                color,
                name: track.name.clone(),
                pitch: Vec::new(),
            },
            feedback: Feedback {
                score: 0.,
                previous_line: -1.,
                flash: false,
                activity: 0,
            },
            flash: Animation::new(0.0, 2.0),
        });
        track.tuning
    }

    pub fn present(&mut self, session: &Session, vocals: &mut VocalParts) {
        session.receive(&mut self.updates);
        let mut begin = 0;
        for frame in &self.updates.frames {
            let player = &mut self.players[frame.player];
            player.wave.pitch.push(Pitch {
                frequency: frame.frequency,
                db: frame.db,
            });
            player.feedback = frame.feedback;
            if frame.feedback.flash {
                player.flash.value.set(1.);
            }
            vocals.at_index(player.part).highlights.apply(
                &self.updates.lights[begin..frame.light_end],
                player.wave.color,
            );
            begin = frame.light_end;
        }
        if !self.updates.frames.is_empty() {
            self.sort_waves();
        }
    }

    fn sort_waves(&mut self) {
        // Match a stable sort from microphone order even after a lead change.
        let players = &self.players;
        self.order.sort_unstable_by(|&a, &b| {
            players[a]
                .feedback
                .score
                .partial_cmp(&players[b].feedback.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.cmp(&b))
        });
    }

    pub fn wave_order(&self) -> &[usize] {
        &self.order
    }

    pub fn wave(&self, player: usize) -> &Wave {
        &self.players[player].wave
    }

    pub fn prepare_scores(&mut self, name: &str, position: SingerPosition) {
        use std::fmt::Write;
        let mut active = 0;
        for (index, player) in self.players.iter().enumerate() {
            if name != player.wave.name || player.feedback.activity == 0 {
                continue;
            }
            let mut color = player.wave.color;
            color.a = (f64::from(player.feedback.activity) / 300.) as f32;
            let layout = score_layout(
                position,
                self.players.len(),
                active,
                player.feedback.previous_line,
                player.flash.get(),
            );
            let slot = index % 4;
            if let Some(row) = self.rows.get_mut(active) {
                row.slot = slot;
                row.color = color;
                row.layout = layout;
                row.text.clear();
                write!(row.text, "{:04}", player.score()).expect("writing to a String");
            } else {
                self.rows.push(ScoreRow {
                    slot,
                    color,
                    layout,
                    text: format!("{:04}", player.score()),
                });
            }
            active += 1;
        }
        self.rows.truncate(active);
    }

    pub fn score_rows(&self) -> &[ScoreRow] {
        &self.rows
    }

    pub fn finish(&mut self) -> Vec<SingerResult> {
        self.players
            .retain(|p| active(p.score(), Category::Singing));
        self.order.clear();
        self.order.extend(0..self.players.len());
        self.sort_waves();
        self.players
            .iter()
            .map(|p| SingerResult {
                score: p.score(),
                color: p.wave.color,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        charts::{ffi::SungNote, vocal_part, vocal_parts},
        vocals::{ffi::Reading, new_session},
    };

    #[test]
    fn shared_parts_keep_mic_order_for_equal_scores_and_stars() {
        let mut parts = vocal_parts(0);
        let mut lead = vocal_part("Vocals", "Écho");
        lead.end = 0.02;
        lead.factor = 50.;
        lead.line.notes.push(SungNote {
            pitch: 60.,
            end: 0.02,
            kind: b':',
            ..Default::default()
        });
        parts.insert(lead);
        let mut session = new_session();
        let mut players = singers();
        let red = StarColor {
            r: 1.,
            g: 0.,
            b: 0.,
            a: 1.,
        };
        let blue = StarColor {
            r: 0.,
            g: 0.,
            b: 1.,
            a: 1.,
        };
        let green = StarColor {
            r: 0.,
            g: 1.,
            b: 0.,
            a: 1.,
        };
        for color in [red, green, blue] {
            players.join(&mut session, &mut parts, 0, color);
        }
        let hit = Reading {
            detected: true,
            pitch: 60.,
            frequency: 261.63,
            db: -15.,
        };
        let miss = Reading {
            pitch: 64.,
            frequency: 329.63,
            ..hit
        };
        for _ in 0..2 {
            session.record(&[hit, miss, hit], 0);
        }
        players.present(&session, &mut parts);
        assert_eq!(players.wave_order(), [1, 0, 2]);
        assert_eq!(parts.tracks[0].highlights.notes[0].stars, [red, blue]);
        assert_eq!(players.wave(1).pitch[1].frequency, 329.63);
        players.prepare_scores("Écho", SingerPosition::Full);
        let rows = players.score_rows();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].text, "10000");
        assert_eq!(rows[1].text, "0000");
        assert_eq!(rows[2].slot, 2);
        players.prepare_scores("Other", SingerPosition::Full);
        assert!(players.score_rows().is_empty());
        let results = players.finish();
        assert_eq!(results.len(), 2);
        assert_eq!(results[1].color, blue);
        assert_eq!(players.wave_order(), [0, 1]);
        players.clear();
        assert!(players.wave_order().is_empty());
    }
}
