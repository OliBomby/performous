//! Between-song screen. Menu labels describe a single queue snapshot.
//! Deferred edits take effect after drawing the old menu and before covers.
use super::{
    List, covers,
    ffi::{ArtUpdate, Caption, Choice, NavButton, NavMenu, Schedule, ScreenHost, Update},
};
use crate::settings::ffi::Item;
use std::pin::Pin;

type ScreenResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

impl ScreenHost {
    fn timeout(&self) -> Result<u32, String> {
        self.settings()
            .read("game/playlist_screen_timeout", Item::count)
            .map(u32::from)
    }

    fn open_camera(self: Pin<&mut Self>, art: &mut super::Art) -> ScreenResult<bool> {
        if !self.settings().read("graphic/webcam", Item::flag)? || !self.camera_enabled() {
            return Ok(false);
        }
        self.update(art, ArtUpdate::Camera)?;
        Ok(true)
    }
}

fn labels(choice: Choice) -> (&'static str, &'static str) {
    match choice {
        Choice::Continue => ("Continue", "Continue playing"),
        Choice::Add => ("Add songs", "Open the song browser to add more songs"),
        Choice::Shuffle => ("Shuffle", "Randomize the order of the playlist"),
        Choice::Clear => ("Clear and exit", "Remove all the songs from the list"),
        Choice::Start => ("Continue", "Start the song already!"),
        Choice::PlayFirst => (
            "Play first",
            "Ignore the playlist's order and play this song first",
        ),
        Choice::Remove => ("Remove", "Remove this song from the list"),
        Choice::MoveUp => ("Move up", "Move this song up the list"),
        Choice::MoveDown => ("Move down", "Move this song down the list"),
        Choice::Back => ("Back", "Back to playlist viewer"),
        _ => ("", ""),
    }
}

fn play_next(mut host: Pin<&mut ScreenHost>) -> Result<bool, cxx::Exception> {
    if !host.has_stage()? {
        return Ok(false);
    }
    let mut next = host.queue().take(0);
    if next.is_null() {
        let songs = host.as_mut().reset_filter()?;
        let Some(song) = songs.playlist_song(crate::platform::random::index) else {
            host.activate("Songs")?;
            return Ok(false);
        };
        next = song;
    }
    host.as_mut().playing().select_song(next);
    host.activate("Sing")?;
    Ok(true)
}

impl List {
    pub fn start(&mut self, mut host: Pin<&mut ScreenHost>, art: &mut super::Art) -> ScreenResult {
        host.as_mut().progress("Initializing webcam...", 0.1)?;
        crate::textures::camera_available(host.as_mut().open_camera(art));
        host.as_mut().pause()?;
        if self.enter(
            host.timeout()?,
            host.settings().read("game/autoplay", Item::flag)?,
            host.queue().empty(),
        ) {
            // Activation is deferred until the next screen transition.
            host.as_mut().activate("Songs")?;
        }
        host.as_mut().progress("Loading song timestamps...", 0.2)?;
        self.refresh(&host)?;
        host.update(art, ArtUpdate::Graphics)?;
        Ok(())
    }

    pub fn leave(&mut self, mut host: Pin<&mut ScreenHost>, art: &mut super::Art) -> ScreenResult {
        self.clear();
        host.as_mut().update(art, ArtUpdate::ReleaseTheme)?;
        host.as_mut().pause()?;
        host.update(art, ArtUpdate::ReleaseSources)?;
        Ok(())
    }

    fn refresh(&mut self, host: &ScreenHost) -> ScreenResult {
        self.rebuild(screen_titles(host)?);
        Ok(())
    }

    pub fn dispatch(
        &mut self,
        mut host: Pin<&mut ScreenHost>,
        button: NavButton,
        axis: NavMenu,
    ) -> ScreenResult {
        let selection = host.queue().dispatch(self, button, axis);
        match selection.update {
            Update::Pause => host.pause()?,
            Update::Show => {
                self.captions.clear();
                for i in 0..self.choices().len() {
                    let (name, comment) = labels(self.choices()[i]);
                    self.captions.push(Caption {
                        name: host.translate(name)?,
                        comment: host.translate(comment)?,
                    });
                }
            }
            Update::PlayNext => {
                play_next(host)?;
            }
            Update::Play => {
                host.as_mut().playing().select_song(selection.song);
                host.activate("Sing")?;
            }
            Update::Shuffle | Update::Rebuild => {
                if selection.update == Update::Shuffle {
                    host.queue().shuffle()?;
                }
                self.refresh(&host)?;
            }
            Update::Browse => host.activate("Songs")?,
            _ => {}
        }
        Ok(())
    }

    pub fn draw(
        &mut self,
        host: Pin<&mut ScreenHost>,
        art: &mut super::Art,
        painter: &super::ffi::Painter,
        window: Pin<&mut super::ffi::Window>,
        choices: &mut crate::assets::Backgrounds,
    ) -> ScreenResult {
        self.present(&mut Canvas {
            host,
            art,
            painter,
            window,
            choices,
        })
    }

    fn present(&mut self, scene: &mut impl Presentation) -> ScreenResult {
        scene.paint(Layer::Background)?;
        // A successful advance draws the last frame of the outgoing screen.
        if self.expired() && !scene.advance()? {
            return Ok(());
        }
        scene.paint(Layer::Camera)?;
        scene.paint(Layer::Menu(&super::ffi::MenuFrame {
            layout: self.layout(),
            titles: self.titles(),
            captions: if self.choices().is_empty() {
                &[]
            } else {
                &self.captions
            },
            selected: self.selected() as usize,
        }))?;
        if scene.queue().take_edit() {
            self.rebuild(scene.titles()?);
        }
        let songs = scene.queue().snapshot();
        scene.paint(Layer::Covers(&songs, covers(songs.items.len())))
    }
}

fn titles(
    queue: &super::Queue,
    timeout: u32,
    duration: impl Fn(&cxx::SharedPtr<super::ffi::Chart>) -> Result<f64, cxx::Exception>,
    translate: impl Fn(&str) -> Result<String, cxx::Exception>,
) -> ScreenResult<Vec<String>> {
    let songs = queue.snapshot();
    let mut schedule = Schedule::default();
    let mut titles = Vec::with_capacity(songs.items.len() + 1);
    for (i, entry) in songs.items.iter().enumerate() {
        let duration = duration(&entry.song)?;
        let info = &entry.song.info;
        let caption = schedule.caption(i as u32 + 1, &info.artist, &info.title, duration, timeout);
        titles.push(translate(&caption)?);
    }
    titles.push(translate("View more options")?);
    Ok(titles)
}

fn screen_titles(host: &ScreenHost) -> ScreenResult<Vec<String>> {
    titles(
        host.queue(),
        host.timeout()?,
        |song| host.duration(song),
        |s| host.translate(s),
    )
}

enum Layer<'a> {
    Background,
    Camera,
    Menu(&'a super::ffi::MenuFrame<'a>),
    Covers(&'a super::ffi::Snapshot, super::Covers),
}

trait Presentation {
    fn queue(&self) -> &super::Queue;
    fn advance(&mut self) -> Result<bool, cxx::Exception>;
    fn titles(&self) -> ScreenResult<Vec<String>>;
    fn paint(&mut self, layer: Layer<'_>) -> ScreenResult;
}

struct Canvas<'a> {
    host: Pin<&'a mut ScreenHost>,
    art: &'a mut super::Art,
    painter: &'a super::ffi::Painter,
    window: Pin<&'a mut super::ffi::Window>,
    choices: &'a mut crate::assets::Backgrounds,
}

impl Presentation for Canvas<'_> {
    fn queue(&self) -> &super::Queue {
        self.host.queue()
    }
    fn advance(&mut self) -> Result<bool, cxx::Exception> {
        play_next(self.host.as_mut())
    }
    fn titles(&self) -> ScreenResult<Vec<String>> {
        screen_titles(&self.host)
    }

    fn paint(&mut self, layer: Layer<'_>) -> ScreenResult {
        let window = self.window.as_mut();
        let painter = self.painter;
        match layer {
            Layer::Background => self.art.background(painter, window, self.choices),
            Layer::Camera => self.art.webcam(painter, window),
            Layer::Menu(menu) => self.art.menu(painter, window, menu),
            Layer::Covers(songs, positions) => self.art.covers(painter, window, songs, &positions),
        }
    }
}

#[test]
fn the_two_continue_options_have_distinct_help_text() {
    assert_eq!(labels(Choice::Continue), ("Continue", "Continue playing"));
    assert_eq!(
        labels(Choice::Start),
        ("Continue", "Start the song already!")
    );
}

#[test]
fn cover_stack_only_draws_the_front_nine_in_back_to_front_order() {
    let positions = super::covers(12);
    let indices: Vec<_> = positions.layers().map(|(index, _)| index).collect();
    assert_eq!(indices, [8, 7, 6, 5, 4, 3, 2, 1, 0]);
    assert!(super::covers(0).layers().next().is_none());
}

#[test]
fn edits_change_covers_one_frame_before_the_titles() {
    struct Frame {
        queue: Box<super::Queue>,
        log: Vec<String>,
    }
    impl Frame {
        fn add(&self, title: &str) {
            let mut song = crate::library::empty_chart(0);
            song.info.artist = "artist".into();
            song.info.title = title.into();
            self.queue.push(cxx::SharedPtr::new(song));
        }
    }
    impl Presentation for Frame {
        fn queue(&self) -> &super::Queue {
            &self.queue
        }
        fn advance(&mut self) -> Result<bool, cxx::Exception> {
            self.log.push("advance".into());
            Ok(false)
        }
        fn titles(&self) -> ScreenResult<Vec<String>> {
            titles(self.queue(), 5, |_| Ok(3.75), |label| Ok(label.to_owned()))
        }
        fn paint(&mut self, layer: Layer<'_>) -> ScreenResult {
            match layer {
                Layer::Background => self.log.push("background".into()),
                Layer::Camera => self.log.push("camera".into()),
                Layer::Menu(frame) => {
                    for row in frame.layout.rows.iter().take(frame.layout.count) {
                        self.log
                            .push(frame.titles[row.index].split("  ").next().unwrap().into());
                    }
                }
                Layer::Covers(songs, positions) => {
                    assert_eq!(positions.count, songs.items.len());
                    self.log.push(format!("covers {}", positions.count));
                }
            }
            Ok(())
        }
    }
    let mut scene = Frame {
        queue: super::new_queue(),
        log: Vec::new(),
    };
    let mut viewer = super::list();
    scene.add("first");
    scene.add("second");
    viewer.enter(5, false, false);
    viewer.rebuild(scene.titles().unwrap());
    scene.add("third");
    scene.queue.notify_edit();
    viewer.present(&mut scene).unwrap();
    assert_eq!(
        scene.log,
        [
            "background",
            "camera",
            "#1: artist - first +00:00:00",
            "#2: artist - second +00:00:08",
            "View more options",
            "covers 3"
        ]
    );
    scene.log.clear();
    viewer.present(&mut scene).unwrap();
    assert_eq!(
        scene.log,
        [
            "background",
            "camera",
            "#1: artist - first +00:00:00",
            "#2: artist - second +00:00:08",
            "#3: artist - third +00:00:17",
            "View more options",
            "covers 3"
        ]
    );
    scene.log.clear();
    viewer.enter(0, true, true);
    viewer.present(&mut scene).unwrap();
    assert_eq!(scene.log, ["background", "advance"]);
}
