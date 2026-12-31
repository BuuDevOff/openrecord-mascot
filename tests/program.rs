//! The program itself, started as OpenRecord starts it and spoken to over
//! its pipes, by a host made of the kit's own messages. No key of this
//! computer is read: the inputs are made up.

use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use openrecord_plugin_kit::protocol::media::read_payload;
use openrecord_plugin_kit::protocol::settings::Setting;
use openrecord_plugin_kit::protocol::{
    read_frame, write_frame, Call, HostMessage, Input, Outcome, PluginMessage, PROTOCOL_VERSION,
};

struct Host {
    child: Child,
    input: ChildStdin,
    output: ChildStdout,
    folder: PathBuf,
    settings: Vec<Setting>,
    said: Vec<String>,
    watched: Option<[bool; 3]>,
    seq: u64,
}

impl Host {
    fn new(name: &str) -> Self {
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_openrecord-mascot"))
            .current_dir(&folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let output = child.stdout.take().unwrap();
        let mut host = Self {
            child,
            input,
            output,
            folder,
            settings: Vec::new(),
            said: Vec::new(),
            watched: None,
            seq: 0,
        };
        // Who the plugin is comes from its manifest, as in OpenRecord.
        let manifest: serde_json::Value =
            serde_json::from_str(include_str!("../plugin.json")).unwrap();
        let granted = manifest["capabilities"].as_array().unwrap().iter();
        host.say(&HostMessage::Hello {
            protocol: PROTOCOL_VERSION,
            host_api: "0.1.4".into(),
            plugin_id: manifest["id"].as_str().unwrap().into(),
            granted: granted.map(|one| one.as_str().unwrap().into()).collect(),
        });
        let Some(PluginMessage::Welcome {
            plugin_id,
            plugin_version,
            ..
        }) = host.hear()
        else {
            panic!("no welcome");
        };
        assert_eq!(plugin_id, manifest["id"]);
        assert_eq!(plugin_version, manifest["plugin_version"]);
        host.answer_a_request();
        assert!(!host.settings.is_empty());
        host
    }

    fn say(&mut self, message: &HostMessage) {
        write_frame(&mut self.input, message).unwrap();
    }

    fn hear(&mut self) -> Option<PluginMessage> {
        read_frame(&mut self.output).unwrap()
    }

    fn answer_a_request(&mut self) {
        let message = self.hear().expect("a request");
        self.answer(message);
    }

    fn answer(&mut self, message: PluginMessage) {
        let PluginMessage::Request { id, call } = message else {
            panic!("{message:?}");
        };
        assert!(call.is_well_formed());
        match call {
            Call::OfferSettings { settings } => self.settings = settings,
            Call::Notify { text } => self.said.push(text),
            Call::WatchInputs {
                keyboard,
                mouse,
                gamepads,
            } => self.watched = Some([keyboard, mouse, gamepads]),
            other => panic!("{other:?}"),
        }
        self.say(&HostMessage::Reply {
            id,
            outcome: Outcome::Done,
        });
    }

    fn set(&mut self, picture: u32, settings: &[(&str, &str)]) {
        let settings = settings.iter();
        self.say(&HostMessage::PictureSettings {
            picture,
            settings: settings
                .map(|(key, value)| ((*key).into(), (*value).into()))
                .collect(),
        });
    }

    /// Ask for a picture: its size and its pixels, or nothing new.
    fn draw(&mut self, picture: u32) -> Option<(u32, u32, Vec<u8>)> {
        self.seq += 1;
        self.say(&HostMessage::DrawFrame {
            seq: self.seq,
            time_us: self.seq * 16_667,
            picture: Some(picture),
        });
        loop {
            match self.hear().expect("an answer") {
                PluginMessage::VideoFrame {
                    seq,
                    width,
                    height,
                    bytes,
                } => {
                    assert_eq!(seq, self.seq);
                    let pixels = read_payload(&mut self.output, bytes).unwrap();
                    return Some((width, height, pixels));
                }
                PluginMessage::NoFrame { seq } => {
                    assert_eq!(seq, self.seq);
                    return None;
                }
                request => self.answer(request),
            }
        }
    }

    fn tell(&mut self, events: Vec<Input>) {
        self.say(&HostMessage::Inputs {
            time_us: self.seq * 16_667,
            events,
        });
    }

    fn stop(mut self) {
        self.say(&HostMessage::Shutdown {});
        assert_eq!(self.hear(), Some(PluginMessage::Goodbye {}));
        assert!(self.child.wait().unwrap().success());
        let left: Vec<_> = std::fs::read_dir(&self.folder).unwrap().collect();
        assert!(left.is_empty(), "the plugin writes no file: {left:?}");
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

#[test]
fn it_follows_what_it_is_told_and_costs_nothing_at_rest() {
    let mut host = Host::new("follows");
    host.set(1, &[("blinks", "false"), ("sleep", "0")]);
    let (width, height, rest) = host.draw(1).expect("a first picture");
    assert_eq!((width, height), (600, 450));
    assert_eq!(host.watched, Some([true, true, true]));
    assert!((0..300).all(|_| host.draw(1).is_none()));

    host.tell(vec![
        Input::Key {
            code: "KeyW".into(),
            down: true,
        },
        Input::Move { dx: 80, dy: -20 },
        Input::Button {
            button: 1,
            down: true,
        },
    ]);
    let moved = (0..20).filter_map(|_| host.draw(1)).last();
    assert!(moved.expect("pictures").2 != rest);
    host.say(&HostMessage::InputsPaused { paused: true });
    let last = (0..600).filter_map(|_| host.draw(1)).last();
    assert!(last.expect("pictures").2 == rest, "at rest again");
    assert!((0..300).all(|_| host.draw(1).is_none()));
    host.stop();
}

/// The skin of the guide, zipped as its author would.
fn simple_skin(to: &Path) {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/simple-skin");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(to).unwrap());
    for file in std::fs::read_dir(from).unwrap() {
        let file = file.unwrap();
        let name = format!("simple-skin/{}", file.file_name().to_str().unwrap());
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::copy(&mut std::fs::File::open(file.path()).unwrap(), &mut zip).unwrap();
    }
    zip.finish().unwrap();
}

#[test]
fn a_skin_of_the_user_is_worn_and_a_broken_one_is_said() {
    let mut host = Host::new("skins");
    let zip = host.folder.join("mine.zip");
    simple_skin(&zip);
    host.set(1, &[("skin", "own"), ("skin-file", "mine.zip")]);
    let (width, height, own) = host.draw(1).expect("a picture");
    assert_eq!((width, height), (600, 450));
    assert!(host.said.is_empty(), "{:?}", host.said);
    std::fs::write(&zip, b"not a zip").unwrap();
    host.set(
        2,
        &[
            ("skin", "own"),
            ("skin-file", "mine.zip"),
            ("size", "small"),
        ],
    );
    let (width, _, other) = host.draw(2).expect("a picture");
    assert_eq!(width, 400);
    assert!(own != other);
    // The notification comes after the picture.
    assert_eq!(host.draw(2), None);
    assert_eq!(
        host.said,
        ["OR Mascot cannot use this skin: the file is not a zip"]
    );
    std::fs::remove_file(zip).unwrap();
    host.stop();
}
