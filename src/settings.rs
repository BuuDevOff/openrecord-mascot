//! What the user can set on each source that shows the mascot.

use std::collections::BTreeMap;

use openrecord_plugin_kit::protocol::settings::{Choice, Label, Setting};

use crate::color;
use crate::motion::{Habits, Hands};
use crate::rig::Chosen;
use crate::skin::BuiltIn;

/// Which skin a source wears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wears {
    BuiltIn(BuiltIn),
    /// A file of the user's, in the plugin's data folder.
    Own(String),
}

/// The settings of one source.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub wears: Wears,
    /// Of the picture, in pixels.
    pub height: u32,
    pub mirror: bool,
    /// The user's colours, for those they changed.
    pub colors: Chosen,
    pub habits: Habits,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            wears: Wears::BuiltIn(BuiltIn::Flicker),
            height: 450,
            mirror: false,
            colors: [None; 3],
            habits: Habits::default(),
        }
    }
}

impl Settings {
    /// Read what OpenRecord hands over: a value for each setting offered.
    #[must_use]
    pub fn read(values: &BTreeMap<String, String>) -> Self {
        let first = Self::default();
        let value = |key: &str| values.get(key).map_or("", String::as_str);
        let on = |key: &str| value(key) != "false";
        let number = |key: &str, least: f32, most: f32, first: f32| {
            let read = value(key).parse::<f32>().ok().filter(|n| n.is_finite());
            read.map_or(first, |n| n.clamp(least, most))
        };
        let own = value("own-colors") == "true";
        Self {
            wears: match value("skin") {
                "reel" => Wears::BuiltIn(BuiltIn::Reel),
                "own" if !value("skin-file").is_empty() => {
                    Wears::Own(value("skin-file").to_owned())
                }
                _ => first.wears,
            },
            height: match value("size") {
                "small" => 300,
                "large" => 900,
                _ => first.height,
            },
            mirror: value("mirror") == "true",
            colors: ["body", "accent", "desk"].map(|key| color::read(value(key)).filter(|_| own)),
            habits: Habits {
                hands: match value("hands") {
                    "crossed" => Hands::Crossed,
                    "turns" => Hands::Turns,
                    "left" => Hands::Left,
                    "right" => Hands::Right,
                    _ => Hands::Sides,
                },
                speed: number("speed", 0.5, 2.0, first.habits.speed),
                sleep_after: number("sleep", 0.0, 600.0, first.habits.sleep_after),
                blinks: on("blinks"),
                keyboard: on("keyboard"),
                mouse: on("mouse"),
                gamepads: on("gamepads"),
            },
        }
    }
}

/// A text in English and in French.
fn label(english: &str, french: &str) -> Label {
    Label::from([
        ("en".to_owned(), english.to_owned()),
        ("fr".to_owned(), french.to_owned()),
    ])
}

/// Its first option is the one chosen at first.
fn choice(key: &str, name: Label, options: &[(&str, &str, &str)]) -> Setting {
    Setting::Choice {
        key: key.to_owned(),
        label: name,
        default: options[0].0.to_owned(),
        options: options
            .iter()
            .map(|(value, english, french)| Choice {
                value: (*value).to_owned(),
                label: label(english, french),
            })
            .collect(),
    }
}

fn toggle(key: &str, label: Label, default: bool) -> Setting {
    Setting::Toggle {
        key: key.to_owned(),
        label,
        default,
    }
}

fn number(key: &str, label: Label, [min, max, step, default]: [f64; 4]) -> Setting {
    Setting::Number {
        key: key.to_owned(),
        label,
        min,
        max,
        step,
        default,
        only_when: None,
    }
}

fn color(key: &str, label: Label, default: &str) -> Setting {
    Setting::Color {
        key: key.to_owned(),
        label,
        default: default.to_owned(),
        only_when: Some(("own-colors".to_owned(), "true".to_owned())),
    }
}

/// What the plugin offers when it starts.
#[must_use]
pub fn offered() -> Vec<Setting> {
    vec![
        choice(
            "skin",
            label("Mascot", "Mascotte"),
            &[
                (
                    "flicker",
                    "Flicker, the moth",
                    "Flicker, le papillon de nuit",
                ),
                ("reel", "Reel, the tape recorder", "Reel, le magnétophone"),
                ("own", "Your own skin", "Votre propre skin"),
            ],
        ),
        Setting::File {
            key: "skin-file".to_owned(),
            label: label("Skin file (zip)", "Fichier du skin (zip)"),
            extensions: vec!["zip".to_owned()],
            only_when: Some(("skin".to_owned(), "own".to_owned())),
        },
        choice(
            "size",
            label("Size of the picture", "Taille de l'image"),
            &[
                (
                    "medium",
                    "Medium (450 pixels high)",
                    "Moyenne (450 pixels de haut)",
                ),
                (
                    "small",
                    "Small (300 pixels high)",
                    "Petite (300 pixels de haut)",
                ),
                (
                    "large",
                    "Large (900 pixels high)",
                    "Grande (900 pixels de haut)",
                ),
            ],
        ),
        toggle("mirror", label("Mirror", "Miroir"), false),
        choice(
            "hands",
            label("Hands on the keyboard", "Mains sur le clavier"),
            &[
                ("sides", "Each hand its side", "Chaque main son côté"),
                (
                    "crossed",
                    "Each hand the other side",
                    "Chaque main l'autre côté",
                ),
                ("turns", "Each in turn", "Chacune son tour"),
                (
                    "left",
                    "Left hand, right hand on the mouse",
                    "Main gauche, la droite sur la souris",
                ),
                ("right", "Right hand only", "Main droite seule"),
            ],
        ),
        number(
            "speed",
            label("Speed of the movements", "Vitesse des mouvements"),
            [0.5, 2.0, 0.1, 1.0],
        ),
        number(
            "sleep",
            label(
                "Asleep after (seconds, 0 for never)",
                "S'endort après (secondes, 0 pour jamais)",
            ),
            [0.0, 600.0, 5.0, 60.0],
        ),
        toggle("blinks", label("Blinks", "Cligne des yeux"), true),
        toggle(
            "keyboard",
            label("Follow the keyboard", "Suivre le clavier"),
            true,
        ),
        toggle("mouse", label("Follow the mouse", "Suivre la souris"), true),
        toggle(
            "gamepads",
            label("Follow gamepads", "Suivre les manettes"),
            true,
        ),
        toggle(
            "own-colors",
            label("Your own colors", "Vos propres couleurs"),
            false,
        ),
        color("body", label("Body", "Corps"), "#8b5cf6ff"),
        color("accent", label("Details", "Détails"), "#ff4d5eff"),
        color("desk", label("Desk", "Bureau"), "#4a3575ff"),
    ]
}

#[cfg(test)]
mod tests {
    use openrecord_plugin_kit::protocol::Call;

    use super::*;

    fn read(values: &[(&str, &str)]) -> Settings {
        let values = values.iter();
        let values = values.map(|(key, value)| ((*key).to_owned(), (*value).to_owned()));
        Settings::read(&values.collect())
    }

    #[test]
    fn openrecord_accepts_what_is_offered_and_its_first_values_are_the_default() {
        let settings = offered();
        let mut first = BTreeMap::new();
        for setting in &settings {
            let (key, value) = match setting {
                Setting::Choice { key, default, .. } | Setting::Color { key, default, .. } => {
                    (key, default.clone())
                }
                Setting::Toggle { key, default, .. } => (key, default.to_string()),
                Setting::Number { key, default, .. } => (key, default.to_string()),
                Setting::File { key, .. } => (key, String::new()),
                other => panic!("{other:?}"),
            };
            first.insert(key.clone(), value);
        }
        assert_eq!(Settings::read(&first), Settings::default());
        assert_eq!(Settings::read(&BTreeMap::new()), Settings::default());
        assert!(Call::OfferSettings { settings }.is_well_formed());
    }

    #[test]
    fn values_out_of_bounds_are_brought_back() {
        assert_eq!(read(&[("speed", "90")]).habits.speed, 2.0);
        assert_eq!(read(&[("speed", "NaN")]).habits.speed, 1.0);
        assert_eq!(read(&[("sleep", "-4")]).habits.sleep_after, 0.0);
        assert_eq!(read(&[("size", "huge")]).height, 450);
    }

    #[test]
    fn colours_and_files_count_only_when_they_are_chosen() {
        let green = ("body", "#00ff00ff");
        assert_eq!(read(&[green]).colors, [None; 3]);
        let own = read(&[green, ("own-colors", "true")]);
        assert_eq!(own.colors, [Some([0, 255, 0]), None, None]);
        let file = ("skin-file", "files/a.zip");
        assert_eq!(read(&[file]).wears, Wears::BuiltIn(BuiltIn::Flicker));
        // Chosen, but no file yet.
        assert_eq!(
            read(&[("skin", "own")]).wears,
            Wears::BuiltIn(BuiltIn::Flicker)
        );
        let own = read(&[file, ("skin", "own")]);
        assert_eq!(own.wears, Wears::Own("files/a.zip".into()));
    }
}
