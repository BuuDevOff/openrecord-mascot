use std::io::Cursor;

use openrecord_plugin_kit::protocol::media::read_payload;
use openrecord_plugin_kit::protocol::{
    read_frame, write_frame, HostMessage, Input, Outcome, PluginMessage, PROTOCOL_VERSION,
};

use super::*;

const FRAME: u64 = 16_667;

/// What a host says, written ahead: the plugin asks for its settings first,
/// then to watch the inputs, and each is answered in its place.
struct Host {
    bytes: Vec<u8>,
    replies: u64,
    asked: u64,
}

impl Host {
    fn new(granted: &[&str]) -> Self {
        let mut host = Self {
            bytes: Vec::new(),
            replies: 0,
            asked: 0,
        };
        host.say(&HostMessage::Hello {
            protocol: PROTOCOL_VERSION,
            host_api: "0.1.4".into(),
            plugin_id: PLUGIN_ID.into(),
            granted: granted.iter().map(|&name| name.into()).collect(),
        });
        host.reply();
        host
    }

    fn say(&mut self, message: &HostMessage) {
        write_frame(&mut self.bytes, message).unwrap();
    }

    fn reply(&mut self) {
        self.replies += 1;
        let id = self.replies;
        self.say(&HostMessage::Reply {
            id,
            outcome: Outcome::Done,
        });
    }

    fn settings(&mut self, picture: u32, settings: &[(&str, &str)]) {
        let settings = settings.iter();
        self.say(&HostMessage::PictureSettings {
            picture,
            settings: settings
                .map(|(key, value)| ((*key).into(), (*value).into()))
                .collect(),
        });
    }

    fn draw(&mut self, picture: u32, frames: u64) {
        for _ in 0..frames {
            self.asked += 1;
            self.say(&HostMessage::DrawFrame {
                seq: self.asked,
                time_us: self.asked * FRAME,
                picture: Some(picture),
            });
        }
    }

    fn key(&mut self, code: &str, down: bool) {
        self.say(&HostMessage::Inputs {
            time_us: self.asked * FRAME,
            events: vec![Input::Key {
                code: code.into(),
                down,
            }],
        });
    }

    /// Run the plugin on all of it: its messages, and the pixels of its
    /// pictures by the number of the request.
    fn run(mut self) -> (Vec<PluginMessage>, BTreeMap<u64, Vec<u8>>, Vec<u8>) {
        self.say(&HostMessage::Shutdown {});
        let mut output = Vec::new();
        run(Cursor::new(self.bytes), &mut output, Path::new("nowhere")).unwrap();
        let mut written = Cursor::new(&output);
        let (mut messages, mut pictures) = (Vec::new(), BTreeMap::new());
        while let Some(message) = read_frame::<_, PluginMessage>(&mut written).unwrap() {
            if let PluginMessage::VideoFrame { seq, bytes, .. } = message {
                pictures.insert(seq, read_payload(&mut written, bytes).unwrap());
            }
            messages.push(message);
        }
        (messages, pictures, output)
    }
}

const ALL: [&str; 3] = ["video-source", "input-events", "notify"];
const STILL: [(&str, &str); 3] = [("blinks", "false"), ("sleep", "0"), ("size", "small")];

fn watches(messages: &[PluginMessage]) -> Vec<[bool; 3]> {
    let calls = messages.iter().filter_map(|message| match message {
        PluginMessage::Request {
            call:
                Call::WatchInputs {
                    keyboard,
                    mouse,
                    gamepads,
                },
            ..
        } => Some([*keyboard, *mouse, *gamepads]),
        _ => None,
    });
    calls.collect()
}

#[test]
fn one_picture_is_drawn_and_the_next_only_when_something_moves() {
    let mut host = Host::new(&ALL);
    host.settings(1, &STILL);
    host.reply();
    host.draw(1, 600);
    host.key("KeyA", true);
    host.draw(1, 60);
    host.key("KeyA", false);
    host.draw(1, 600);
    let (messages, pictures, _) = host.run();
    let drawn: Vec<u64> = pictures.keys().copied().collect();
    assert_eq!(drawn[0], 1);
    assert_eq!(drawn[1], 601, "nothing for ten seconds, then the key");
    let last = *drawn.last().unwrap();
    assert!(last < 900, "still again, at {last}");
    let still = messages
        .iter()
        .filter(|message| matches!(message, PluginMessage::NoFrame { .. }))
        .count();
    assert_eq!(still + pictures.len(), 1260, "each request has its answer");
    // Back to the first picture, to the pixel.
    assert!(pictures[&1] == pictures[&last]);
    assert_eq!(pictures[&1].len(), 400 * 300 * 4);
}

#[test]
fn no_key_is_written_and_two_keys_of_a_side_give_the_same_pictures() {
    let typed = |code: &str| {
        let mut host = Host::new(&ALL);
        host.settings(1, &STILL);
        host.reply();
        host.draw(1, 2);
        host.key(code, true);
        host.draw(1, 5);
        host.key(code, false);
        host.draw(1, 5);
        host.run().2
    };
    let (one, other) = (typed("KeyQ"), typed("KeyF"));
    assert!(one == other, "nothing the plugin says tells the key");
    assert!(!one.windows(4).any(|part| part == b"KeyQ"));
}

#[test]
fn only_what_the_sources_follow_is_watched() {
    let mut host = Host::new(&ALL);
    let no_mouse = [("mouse", "false"), ("gamepads", "false")];
    host.settings(1, &no_mouse);
    host.reply();
    host.settings(2, &no_mouse);
    host.settings(2, &[("gamepads", "false")]);
    host.reply();
    host.say(&HostMessage::EndPicture { picture: 2 });
    host.reply();
    host.say(&HostMessage::EndPicture { picture: 1 });
    host.reply();
    let (messages, ..) = host.run();
    assert_eq!(
        watches(&messages),
        [
            [true, false, false],
            [true, true, false],
            [true, false, false],
            [false, false, false],
        ]
    );
}

#[test]
fn without_the_permission_the_mascot_is_there_and_asks_for_nothing() {
    let mut host = Host::new(&["video-source"]);
    host.draw(0, 3);
    let (messages, pictures, _) = host.run();
    assert!(watches(&messages).is_empty());
    assert_eq!(pictures.len(), 1);
}

#[test]
fn paused_inputs_bring_it_to_rest() {
    let mut host = Host::new(&ALL);
    host.settings(1, &STILL);
    host.reply();
    host.draw(1, 1);
    host.key("KeyA", true);
    host.draw(1, 30);
    host.say(&HostMessage::InputsPaused { paused: true });
    host.draw(1, 600);
    let (_, pictures, _) = host.run();
    let (&last, picture) = pictures.last_key_value().unwrap();
    assert!(last < 400);
    assert!(*picture == pictures[&1], "as it was before the key");
}

#[test]
fn a_skin_that_cannot_be_used_is_said_once_and_the_moth_takes_its_place() {
    let mut host = Host::new(&ALL);
    let own = [
        STILL[0],
        STILL[1],
        STILL[2],
        ("skin", "own"),
        ("skin-file", "a.zip"),
    ];
    host.settings(1, &own);
    host.reply();
    host.draw(1, 1);
    host.reply();
    host.settings(1, &own);
    host.draw(1, 1);
    host.settings(2, &STILL);
    host.draw(2, 1);
    let (messages, pictures, _) = host.run();
    let said: Vec<_> = messages
        .iter()
        .filter_map(|message| match message {
            PluginMessage::Request {
                call: Call::Notify { text },
                ..
            } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        said,
        ["OR Mascot cannot use this skin: the file cannot be read"]
    );
    assert!(pictures[&1] == pictures[&3]);
}

#[test]
fn each_source_has_its_settings_and_sources_alike_share_what_is_drawn() {
    let mut rigs = Rigs::default();
    let settings = Settings::default();
    let (one, _) = rigs.of(&settings, Path::new("."));
    let (same, _) = rigs.of(&settings, Path::new("."));
    assert!(Rc::ptr_eq(&one, &same));
    let small = Settings {
        height: 300,
        ..settings
    };
    let (other, _) = rigs.of(&small, Path::new("."));
    assert!(!Rc::ptr_eq(&one, &other));
    // Gone with the last source that shows it.
    drop((one, same));
    rigs.of(&small, Path::new("."));
    assert_eq!(rigs.0.len(), 1);
}
