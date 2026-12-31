//! A skin: a manifest, `skin.json`, and the transparent pictures it names,
//! in a zip file or a folder. `docs/skins.md` describes it for its authors.
//!
//! A skin comes from anywhere: everything is counted and bounded before it
//! is decoded, and nothing outside of it is read.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::color::{self, Rgb};
use crate::motion::{Signal, SIGNALS};

/// The name of the manifest.
pub const MANIFEST: &str = "skin.json";
const FORMAT: &str = "openrecord.mascot-skin";
const VERSION: u32 = 1;

/// Largest zip file, which is what OpenRecord copies at most.
pub const MAX_ZIP_BYTES: u64 = 16 * 1024 * 1024;
/// Largest manifest and largest SVG, unpacked.
pub const MAX_TEXT_BYTES: u64 = 1024 * 1024;
/// Largest PNG, unpacked from the zip.
pub const MAX_PNG_BYTES: u64 = 8 * 1024 * 1024;
/// Most files in a zip, those that are not used included.
pub const MAX_ENTRIES: usize = 256;
/// Most pictures files a skin uses.
pub const MAX_FILES: usize = 64;
pub const MAX_LAYERS: usize = 96;
pub const MAX_GROUPS: usize = 32;
/// Longest side of a skin and of its pictures, in pixels.
pub const MAX_SIDE: u32 = 2048;
/// Largest offset, turn or size written in a manifest.
const MAX_NUMBER: f32 = 4096.0;

/// Why a skin cannot be used, for the user to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused(String);

impl Refused {
    pub fn because(reason: impl Into<String>) -> Self {
        // A name in a skin may be long, or hold anything.
        let reason: String = reason.into();
        let clean = reason.chars().map(|c| if c.is_control() { ' ' } else { c });
        Self(clean.take(180).collect())
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

/// How far something goes when a signal is at 1.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Move {
    pub x: f32,
    pub y: f32,
    /// In degrees, clockwise.
    pub turn: f32,
    /// Added to the width: 0.1 is a tenth wider.
    pub wide: f32,
    /// Added to the height.
    pub tall: f32,
}

type Moves = BTreeMap<String, Move>;
type Show = BTreeMap<String, [f32; 2]>;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawGroup {
    name: String,
    #[serde(default, rename = "in")]
    parent: Option<String>,
    #[serde(default)]
    pivot: [f32; 2],
    #[serde(default)]
    moves: Moves,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEnd {
    #[serde(default, rename = "in")]
    group: Option<String>,
    at: [f32; 2],
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLimb {
    from: RawEnd,
    to: RawEnd,
    #[serde(default)]
    bend: [f32; 2],
    width: f32,
    color: String,
    #[serde(default)]
    outline: Option<String>,
    #[serde(default)]
    outline_width: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLayer {
    #[serde(default)]
    picture: Option<String>,
    #[serde(default)]
    at: [f32; 2],
    #[serde(default)]
    limb: Option<RawLimb>,
    #[serde(default, rename = "in")]
    group: Option<String>,
    #[serde(default)]
    show: Show,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSkin {
    format: String,
    version: u32,
    name: String,
    #[serde(default)]
    #[allow(dead_code, reason = "for those who read the skin")]
    author: String,
    #[serde(default)]
    #[allow(dead_code, reason = "for those who read the skin")]
    license: String,
    size: [u32; 2],
    #[serde(default)]
    colors: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    groups: Vec<RawGroup>,
    layers: Vec<RawLayer>,
}

/// What moves together.
#[derive(Debug, Clone)]
pub struct Group {
    /// Its place in [`Skin::groups`], always before this one.
    pub parent: Option<usize>,
    pub pivot: [f32; 2],
    pub moves: Vec<(Signal, Move)>,
}

/// An arm: a line from one group to another.
#[derive(Debug, Clone)]
pub struct Limb {
    pub from: (Option<usize>, [f32; 2]),
    pub to: (Option<usize>, [f32; 2]),
    pub bend: [f32; 2],
    pub width: f32,
    pub color: Rgb,
    pub outline: Option<(Rgb, f32)>,
}

#[derive(Debug, Clone)]
pub enum Content {
    /// A whole file, or the element of an SVG with this `id`.
    Picture {
        file: String,
        element: Option<String>,
        at: [f32; 2],
    },
    Limb(Limb),
}

/// One layer, from the back to the front.
#[derive(Debug, Clone)]
pub struct Layer {
    pub content: Content,
    pub group: Option<usize>,
    /// Seen as far as each signal went from the first number to the second.
    pub show: Vec<(Signal, [f32; 2])>,
}

/// The colours a user may change.
pub const COLOR_NAMES: [&str; 3] = ["body", "accent", "desk"];

/// A skin read and checked, its pictures not decoded yet.
#[derive(Debug, Clone)]
pub struct Skin {
    pub name: String,
    pub size: [u32; 2],
    /// For each of [`COLOR_NAMES`], the main colour and its shades.
    pub colors: [Vec<Rgb>; 3],
    pub groups: Vec<Group>,
    pub layers: Vec<Layer>,
    pub files: BTreeMap<String, Vec<u8>>,
}

/// Where the files of a skin are.
enum Source<'a> {
    Folder(PathBuf),
    Zip {
        archive: Box<zip::ZipArchive<Cursor<Vec<u8>>>>,
        /// The folder of the zip that holds the manifest.
        inside: String,
    },
    BuiltIn(&'a [(&'a str, &'a [u8])]),
}

/// All that `from` gives, or a refusal once it gives more than `most`.
fn bounded(from: impl Read, most: u64, name: &str) -> Result<Vec<u8>, Refused> {
    let mut bytes = Vec::new();
    from.take(most + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Refused::because(format!("{name} cannot be read")))?;
    if bytes.len() as u64 > most {
        return Err(Refused::because(format!("{name} is too large")));
    }
    Ok(bytes)
}

impl Source<'_> {
    fn open(path: &Path) -> Result<Self, Refused> {
        if path.is_dir() {
            return Ok(Self::Folder(path.to_owned()));
        }
        let file = File::open(path).map_err(|_| Refused::because("the file cannot be read"))?;
        let bytes = bounded(file, MAX_ZIP_BYTES, "the file")?;
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
            .map_err(|_| Refused::because("the file is not a zip"))?;
        if archive.len() > MAX_ENTRIES {
            return Err(Refused::because("the zip holds too many files"));
        }
        // A folder zipped as a whole is one level down.
        let names: Vec<String> = (0..archive.len())
            .filter_map(|n| Some(archive.by_index_raw(n).ok()?.name().ok()?.into_owned()))
            .collect();
        let inside = names
            .iter()
            .filter_map(|name| name.strip_suffix(MANIFEST))
            .filter(|folder| folder.is_empty() || folder.ends_with('/'))
            .min_by_key(|folder| folder.len())
            .ok_or_else(|| Refused::because(format!("the zip holds no {MANIFEST}")))?
            .to_owned();
        Ok(Self::Zip {
            archive: Box::new(archive),
            inside,
        })
    }

    fn read(&mut self, name: &str, most: u64) -> Result<Vec<u8>, Refused> {
        let missing = || Refused::because(format!("{name} is missing"));
        match self {
            Self::Folder(folder) => {
                let file = File::open(folder.join(name)).map_err(|_| missing())?;
                bounded(file, most, name)
            }
            Self::Zip { archive, inside } => {
                let entry = archive
                    .by_name(&format!("{inside}{name}"))
                    .map_err(|_| missing())?;
                bounded(entry, most, name)
            }
            Self::BuiltIn(files) => {
                let mut files = files.iter();
                let found = files.find(|(file, _)| *file == name).ok_or_else(missing)?;
                Ok(found.1.to_vec())
            }
        }
    }
}

/// Whether `name` is a file of the skin's own: plain parts, no way out.
fn is_inside(name: &str) -> bool {
    let plain = |part: &str| {
        !part.is_empty()
            && part.len() <= 64
            && !part.starts_with('.')
            && !part.ends_with('.')
            && part
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' '))
    };
    name.split('/').count() <= 4 && name.split('/').all(plain)
}

fn is_number(value: f32) -> bool {
    value.is_finite() && value.abs() <= MAX_NUMBER
}

fn signal(name: &str) -> Result<Signal, Refused> {
    let mut all = SIGNALS.iter().copied();
    all.find(|signal| signal.name() == name)
        .ok_or_else(|| Refused::because(format!("\"{name}\" is not a movement")))
}

fn numbers(values: &[f32]) -> Result<(), Refused> {
    if values.iter().copied().all(is_number) {
        return Ok(());
    }
    Err(Refused::because("a number is too large"))
}

fn place_of(names: &[String], name: Option<&String>) -> Result<Option<usize>, Refused> {
    let Some(name) = name else { return Ok(None) };
    let found = names.iter().position(|known| known == name);
    found.map(Some).ok_or_else(|| {
        Refused::because(format!(
            "\"{name}\" is not a group listed before it is used"
        ))
    })
}

fn color_of(text: &str) -> Result<Rgb, Refused> {
    color::read(text).ok_or_else(|| Refused::because(format!("\"{text}\" is not a color")))
}

impl RawLimb {
    fn checked(&self, names: &[String]) -> Result<Limb, Refused> {
        numbers(&[self.width, self.outline_width])?;
        numbers(&self.from.at)?;
        numbers(&self.to.at)?;
        numbers(&self.bend)?;
        if self.width <= 0.0 || self.outline_width < 0.0 {
            return Err(Refused::because("a limb needs a width"));
        }
        let outline = self.outline.as_deref().map(color_of).transpose()?;
        Ok(Limb {
            from: (place_of(names, self.from.group.as_ref())?, self.from.at),
            to: (place_of(names, self.to.group.as_ref())?, self.to.at),
            bend: self.bend,
            width: self.width,
            color: color_of(&self.color)?,
            outline: outline.map(|color| (color, self.outline_width)),
        })
    }
}

impl RawLayer {
    fn checked(self, names: &[String]) -> Result<Layer, Refused> {
        numbers(&self.at)?;
        let content = match (self.picture, &self.limb) {
            (Some(picture), None) => {
                let (file, element) = match picture.split_once('#') {
                    Some((file, element)) => (file.to_owned(), Some(element.to_owned())),
                    None => (picture, None),
                };
                if !is_inside(&file) {
                    return Err(Refused::because(format!("\"{file}\" is not a file name")));
                }
                Content::Picture {
                    file,
                    element,
                    at: self.at,
                }
            }
            (None, Some(limb)) => Content::Limb(limb.checked(names)?),
            _ => return Err(Refused::because("a layer is one picture or one limb")),
        };
        let mut show = Vec::new();
        for (name, range) in &self.show {
            numbers(range)?;
            show.push((signal(name)?, *range));
        }
        Ok(Layer {
            content,
            group: place_of(names, self.group.as_ref())?,
            show,
        })
    }
}

impl Skin {
    /// Read the skin at `path`, a zip file or a folder.
    pub fn open(path: &Path) -> Result<Self, Refused> {
        Self::read(&mut Source::open(path)?)
    }

    /// Read a skin that comes with the plugin.
    pub fn built_in(files: &[(&str, &[u8])]) -> Result<Self, Refused> {
        Self::read(&mut Source::BuiltIn(files))
    }

    fn read(source: &mut Source) -> Result<Self, Refused> {
        let manifest = source.read(MANIFEST, MAX_TEXT_BYTES)?;
        let raw: RawSkin = serde_json::from_slice(&manifest)
            .map_err(|error| Refused::because(format!("{MANIFEST}: {error}")))?;
        let mut skin = Self::checked(raw)?;
        let mut names = BTreeSet::new();
        for layer in &skin.layers {
            if let Content::Picture { file, .. } = &layer.content {
                names.insert(file.clone());
            }
        }
        if names.len() > MAX_FILES {
            return Err(Refused::because("the skin has too many pictures"));
        }
        for name in names {
            let most = match extension(&name).as_str() {
                "svg" => MAX_TEXT_BYTES,
                "png" => MAX_PNG_BYTES,
                _ => {
                    return Err(Refused::because(format!(
                        "{name} is neither a PNG nor an SVG"
                    )))
                }
            };
            let bytes = source.read(&name, most)?;
            skin.files.insert(name, bytes);
        }
        Ok(skin)
    }

    fn checked(raw: RawSkin) -> Result<Self, Refused> {
        if raw.format != FORMAT || raw.version != VERSION {
            return Err(Refused::because(format!(
                "{MANIFEST} is not of the format {FORMAT} {VERSION}"
            )));
        }
        if raw.size.iter().any(|side| !(16..=MAX_SIDE).contains(side)) {
            return Err(Refused::because(format!(
                "the size has to be from 16 to {MAX_SIDE}"
            )));
        }
        let [width, height] = raw.size;
        if width > 4 * height || height > 4 * width {
            return Err(Refused::because(
                "a side of the skin is more than 4 times the other",
            ));
        }
        if raw.layers.is_empty() || raw.layers.len() > MAX_LAYERS || raw.groups.len() > MAX_GROUPS {
            return Err(Refused::because(format!(
                "a skin has 1 to {MAX_LAYERS} layers and at most {MAX_GROUPS} groups"
            )));
        }
        let mut colors: [Vec<Rgb>; 3] = Default::default();
        for (name, shades) in &raw.colors {
            let at = COLOR_NAMES.iter().position(|known| known == name);
            let at = at.ok_or_else(|| {
                Refused::because(format!("\"{name}\" is not one of {COLOR_NAMES:?}"))
            })?;
            if !(1..=16).contains(&shades.len()) {
                return Err(Refused::because("a color has 1 to 16 shades"));
            }
            colors[at] = shades
                .iter()
                .map(|text| color_of(text))
                .collect::<Result<_, _>>()?;
        }
        let mut names: Vec<String> = Vec::new();
        let mut groups = Vec::new();
        for group in &raw.groups {
            numbers(&group.pivot)?;
            let parent = place_of(&names, group.parent.as_ref())?;
            let mut moves = Vec::new();
            for (name, by) in &group.moves {
                numbers(&[by.x, by.y, by.turn, by.wide, by.tall])?;
                moves.push((signal(name)?, *by));
            }
            if names.contains(&group.name) {
                return Err(Refused::because(format!(
                    "the group \"{}\" is there twice",
                    group.name
                )));
            }
            names.push(group.name.clone());
            groups.push(Group {
                parent,
                pivot: group.pivot,
                moves,
            });
        }
        let layers = raw
            .layers
            .into_iter()
            .map(|layer| layer.checked(&names))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            name: raw.name,
            size: raw.size,
            colors,
            groups,
            layers,
            files: BTreeMap::new(),
        })
    }
}

/// The end of `name`, in lower case.
pub fn extension(name: &str) -> String {
    let end = name.rsplit_once('.').map_or("", |(_, end)| end);
    end.to_ascii_lowercase()
}

/// The skins that come with the plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BuiltIn {
    /// A moth, drawn to the light of a stream.
    #[default]
    Flicker,
    /// A small tape recorder whose reels are its eyes.
    Reel,
}

impl BuiltIn {
    pub const ALL: [Self; 2] = [Self::Flicker, Self::Reel];

    /// Read it. The tests hold both to the rules of any skin.
    #[must_use]
    pub fn skin(self) -> Skin {
        let files: [(&str, &[u8]); 2] = match self {
            Self::Flicker => [
                (MANIFEST, include_bytes!("../skins/flicker/skin.json")),
                (
                    "flicker.svg",
                    include_bytes!("../skins/flicker/flicker.svg"),
                ),
            ],
            Self::Reel => [
                (MANIFEST, include_bytes!("../skins/reel/skin.json")),
                ("reel.svg", include_bytes!("../skins/reel/reel.svg")),
            ],
        };
        Skin::built_in(&files).expect("a skin of the plugin's own")
    }
}

#[cfg(test)]
mod tests;
