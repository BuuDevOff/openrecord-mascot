//! The conversation with OpenRecord: one mascot for each source that shows
//! the plugin, told what the user does, and drawn only when it moves.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;
use std::rc::{Rc, Weak};

use openrecord_plugin_kit::protocol::Call;
use openrecord_plugin_kit::sdk::{Draw, Event, PluginSession, SdkError};
use tiny_skia::Pixmap;

use crate::input;
use crate::motion::{Mascot, Pose};
use crate::rig::{straight, Chosen, Rig};
use crate::settings::{self, Settings, Wears};
use crate::skin::{BuiltIn, Refused, Skin};

/// The same as in `plugin.json`: OpenRecord checks.
pub const PLUGIN_ID: &str = "studio.openrecord.mascot";
const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");

/// One source of a scene.
struct Source {
    settings: Settings,
    mascot: Mascot,
    /// Drawn when the source is first asked for.
    rig: Option<Rc<Rig>>,
    /// The pose shown now: nothing is drawn again until it changes.
    shown: Option<Pose>,
}

impl Source {
    fn new(settings: Settings, now: u64, paused: bool) -> Self {
        let mut mascot = Mascot::new(settings.habits, now);
        mascot.pause(paused);
        Self {
            settings,
            mascot,
            rig: None,
            shown: None,
        }
    }

    fn set(&mut self, settings: Settings) {
        let same = |a: &Settings, b: &Settings| {
            (&a.wears, a.height, a.colors) == (&b.wears, b.height, b.colors)
        };
        if !same(&self.settings, &settings) {
            self.rig = None;
        }
        self.mascot.set_habits(settings.habits);
        self.settings = settings;
        self.shown = None;
    }
}

/// The drawn skins that a source shows, shared by those that show the same.
#[derive(Default)]
struct Rigs(Vec<(Wears, u32, Chosen, Weak<Rig>)>);

impl Rigs {
    /// The one of `settings`, and why it is not the user's when it cannot
    /// be.
    fn of(&mut self, settings: &Settings, folder: &Path) -> (Rc<Rig>, Option<Refused>) {
        self.0.retain(|(.., rig)| rig.strong_count() > 0);
        let known = self.0.iter().find_map(|(wears, height, colors, rig)| {
            let same =
                (wears, *height, *colors) == (&settings.wears, settings.height, settings.colors);
            same.then(|| rig.upgrade()).flatten()
        });
        if let Some(rig) = known {
            return (rig, None);
        }
        let draw = |skin: &Skin| Rig::new(skin, settings.height, &settings.colors);
        let built_in = |one: BuiltIn| draw(&one.skin()).expect("a skin of the plugin's own");
        let rig = match &settings.wears {
            Wears::BuiltIn(one) => built_in(*one),
            Wears::Own(file) => {
                match Skin::open(&folder.join(file)).and_then(|skin| draw(&skin)) {
                    Ok(rig) => rig,
                    // Not kept as the user's: it is tried again next time.
                    Err(refused) => return (Rc::new(built_in(BuiltIn::default())), Some(refused)),
                }
            }
        };
        let rig = Rc::new(rig);
        self.0.push((
            settings.wears.clone(),
            settings.height,
            settings.colors,
            Rc::downgrade(&rig),
        ));
        (rig, None)
    }
}

/// Everything the program keeps.
#[derive(Default)]
struct Stage {
    sources: BTreeMap<u32, Source>,
    rigs: Rigs,
    /// The pixels of the last picture: one of each is enough for all sources.
    canvas: Option<Pixmap>,
    pixels: Vec<u8>,
    paused: bool,
    /// The last time told by OpenRecord.
    now: u64,
    /// The keyboard, the mouse and the gamepads, when OpenRecord was asked
    /// to tell them.
    watched: [bool; 3],
    /// The last skin the user was told about.
    refused: Option<Wears>,
}

/// Speak with OpenRecord until it ends. The user's skins are in `folder`.
pub fn run<R: Read, W: Write>(input: R, output: W, folder: &Path) -> Result<(), SdkError> {
    let mut session = PluginSession::connect(input, output, PLUGIN_ID, PLUGIN_VERSION)?;
    session.offer_settings(settings::offered())?;
    let mut stage = Stage::default();
    loop {
        match session.next_event()? {
            Event::Inputs { time_us, events } => {
                stage.now = stage.now.max(time_us);
                // From here on there is a side and no key.
                for act in events.iter().filter_map(input::read) {
                    for source in stage.sources.values_mut() {
                        source.mascot.told(time_us, act);
                    }
                }
            }
            Event::InputsPaused(paused) => {
                stage.paused = paused;
                for source in stage.sources.values_mut() {
                    source.mascot.pause(paused);
                }
            }
            Event::PictureSettings { picture, settings } => {
                let settings = Settings::read(&settings);
                match stage.sources.get_mut(&picture) {
                    Some(source) => source.set(settings),
                    None => stage.add(picture, settings),
                }
                stage.watch(&mut session)?;
            }
            Event::PictureEnd(picture) => {
                stage.sources.remove(&picture);
                if stage.sources.is_empty() {
                    (stage.canvas, stage.pixels) = (None, Vec::new());
                }
                stage.watch(&mut session)?;
            }
            Event::Draw(asked) => {
                stage.now = stage.now.max(asked.time_us);
                if !stage.sources.contains_key(&asked.picture) {
                    stage.add(asked.picture, Settings::default());
                    stage.watch(&mut session)?;
                }
                stage.answer(&mut session, asked, folder)?;
            }
            Event::Shutdown | Event::Closed => return Ok(()),
            _ => {}
        }
    }
}

impl Stage {
    fn add(&mut self, picture: u32, settings: Settings) {
        let source = Source::new(settings, self.now, self.paused);
        self.sources.insert(picture, source);
    }

    /// Ask to be told what the sources follow, and nothing more.
    fn watch<R: Read, W: Write>(
        &mut self,
        session: &mut PluginSession<R, W>,
    ) -> Result<(), SdkError> {
        let mut wanted = [false; 3];
        for source in self.sources.values() {
            let habits = source.settings.habits;
            wanted[0] |= habits.keyboard;
            wanted[1] |= habits.mouse;
            wanted[2] |= habits.gamepads;
        }
        if wanted != self.watched && session.holds("input-events") {
            self.watched = wanted;
            session.watch_inputs(wanted[0], wanted[1], wanted[2])?;
        }
        Ok(())
    }

    /// Answer with the picture of a source, or that nothing moved.
    fn answer<R: Read, W: Write>(
        &mut self,
        session: &mut PluginSession<R, W>,
        asked: Draw,
        folder: &Path,
    ) -> Result<(), SdkError> {
        let Some(source) = self.sources.get_mut(&asked.picture) else {
            return session.no_frame(asked);
        };
        let mut refusal = None;
        let rig = match &source.rig {
            Some(rig) => Rc::clone(rig),
            None => {
                let (rig, refused) = self.rigs.of(&source.settings, folder);
                refusal = refused;
                source.rig = Some(Rc::clone(&rig));
                rig
            }
        };
        let pose = rig.seen(&source.mascot.at(asked.time_us));
        if source.shown == Some(pose) {
            return session.no_frame(asked);
        }
        let (width, height) = rig.size();
        let fits = |canvas: &Pixmap| (canvas.width(), canvas.height()) == (width, height);
        if !self.canvas.as_ref().is_some_and(fits) {
            self.canvas = Pixmap::new(width, height);
        }
        let Some(canvas) = &mut self.canvas else {
            return session.no_frame(asked);
        };
        rig.draw(&pose, canvas);
        straight(canvas, source.settings.mirror, &mut self.pixels);
        source.shown = Some(pose);
        session.frame(asked, width, height, &self.pixels)?;
        if let Some(refusal) = refusal {
            let wears = source.settings.wears.clone();
            if self.refused.as_ref() != Some(&wears) {
                self.refused = Some(wears);
                let text = format!("OR Mascot cannot use this skin: {refusal}");
                session.request(Call::Notify { text })?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
