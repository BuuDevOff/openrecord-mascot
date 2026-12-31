# OR Mascot

An [OpenRecord](https://openrecord.studio) plugin: a mascot at its desk, as a
source of your scene. It types when you type, moves its mouse when you move
yours, takes a gamepad when you take one, and falls asleep when you leave.

![Flicker the moth and Reel the tape recorder](listing/banner.png)

- **Two mascots**: Flicker, a moth drawn to the light of a stream, and Reel, a
  tape recorder whose reels are its eyes and whose mouth is a level meter.
- **Smooth**: it goes from one pose to the next, with no jump.
- **Yours**: colors, size, speed, mirror, which hand answers which side of the
  keyboard, or [a skin you drew](docs/skins.md).
- **Quiet**: nothing is drawn while it is still.

![Twelve poses of Flicker](listing/flicker.png)

## Install

Needs an OpenRecord version after 1.0.0-beta.1 (host API 0.1.4).

Open the `.orplugin` file from the Marketplace of OpenRecord, or add it with the
`or` command, install it and turn it on. In Production choose **Add source >
Plugin** and pick **OR Mascot** in the menu of the source. The same menu holds
the settings.

[User guide](docs/guide.md) · [Guide en français](docs/guide.fr.md) ·
[Make a skin](docs/skins.md)

## Your keys

To follow you, the plugin asks for the permission to know what you do with the
keyboard, the mouse and gamepads. It turns each key into "left side", "right
side" or "space bar" as soon as it is told ([`src/input.rs`](src/input.rs)), and
keeps only a count. It writes no file and uses no network. The key that lights
up in the picture is picked from the count, not from the key.

## What it costs

Nothing at rest: 3,600 pictures asked for, none drawn, less than 0.1 s of
processor time in all. While it moves, for one picture:

| Size | Time to draw, Flicker | Time to draw, Reel | Memory of the program |
|---|---|---|---|
| Small, 400 x 300 | 0.8 to 1.0 ms | 0.5 ms | 2.7 MiB |
| Medium, 600 x 450 | 1.5 to 2.3 ms | 0.9 to 1.0 ms | 4.9 MiB |
| Large, 1200 x 900 | 6.3 to 7.2 ms | 3.1 to 3.8 ms | 15.7 MiB |

Means of two runs of 1,200 pictures, of a mascot that types and moves its mouse
without a stop: one thread, release build, Windows 11, 2026-12-31, on a computer
that was building other programs at the same time. The memory is what the
program holds for itself with Flicker, once 7,800 pictures were asked for.
OpenRecord then takes the picture over a pipe and draws it in the scene: that
part was not measured.

## Limits

- OpenRecord decides what a plugin is told. It tells nothing in a password field
  it knows of, while you hide your inputs, or half a second after the source is
  no longer shown. The mascot then rests.
- OpenRecord tells the inputs on Windows only for now. On Linux and macOS the
  mascot is shown, blinks and sleeps, but does not follow you.
- A key you let go of while a program of an administrator is in front is not
  seen: the hand may stay down until the next key, 30 seconds at most.
- A skin is chosen as one zip file. PNG skins keep their own colors.
- The keys of the numeric keypad and the arrows count as the right side, on
  every keyboard.
- Not tried yet: a real keyboard, mouse and gamepad, and Linux and macOS. On
  Windows the plugin was installed and run by OpenRecord's own plugin host, with
  made-up keys, its pause and a skin from a zip.

## Build

```sh
cargo test
cargo run --release --example listing   # the pictures of the listing
cargo run --release --example measure   # the time to draw
cargo run --release --example skin -- skins/flicker sheet.png
```

| File | What it does |
|---|---|
| [`src/app.rs`](src/app.rs) | the conversation with OpenRecord |
| [`src/input.rs`](src/input.rs) | a key becomes a side |
| [`src/motion.rs`](src/motion.rs) | from what you do to a pose |
| [`src/skin.rs`](src/skin.rs) | reads a skin and checks it |
| [`src/rig.rs`](src/rig.rs) | draws a pose |
| [`src/settings.rs`](src/settings.rs) | what you can set |
| [`skins/`](skins) | the two mascots, in the format of any skin |

## Licence

[MIT](LICENSE), the drawings included.
