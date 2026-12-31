# Make a skin

A skin is a manifest, `skin.json`, and the transparent pictures it names, PNG
or SVG. Put them in a folder, zip it, and choose the zip in the settings of the
source: **Mascot > Your own skin**, then **Skin file**.

While you work on it, draw all its poses into one picture, from the folder or
from the zip:

```sh
cargo run --release --example skin -- path/to/my-skin sheet.png
```

It also says why a skin would be refused. In OpenRecord, a skin that cannot be
used gives a notification with the reason, and Flicker takes its place.

## The shortest skin

Three pictures of the same size: the mascot, its left paw up, its left paw
down. [`examples/simple-skin`](../examples/simple-skin) is this one, complete.

```json
{
  "format": "openrecord.mascot-skin",
  "version": 1,
  "name": "Simple",
  "size": [400, 300],
  "layers": [
    { "picture": "body.png" },
    { "picture": "left-up.png", "show": { "left-key": [0.6, 0.4] } },
    { "picture": "left-down.png", "show": { "left-key": [0.4, 0.6] } }
  ]
}
```

Layers go from the back to the front. A layer without `show` is always there.

## Movements

The mascot has 25 movements. Each is a number that goes smoothly from one value
to the next.

| Name | Values | What it is |
|---|---|---|
| `left-key`, `right-key` | 0 to 1 | the hand presses a key |
| `left-spot`, `right-spot` | -1 to 1 | where the hand types: another place at each key, which does not depend on the key |
| `on-mouse` | 0 to 1 | the right hand is on the mouse |
| `mouse-x`, `mouse-y` | -1 to 1 | where the mouse is around its place |
| `click-left`, `click-right` | 0 to 1 | a button of the mouse; the middle and side ones count as left |
| `wheel` | -1 to 1 | the wheel turns, down is more |
| `on-pad` | 0 to 1 | both hands hold the gamepad |
| `pad-left`, `pad-right` | 0 to 1 | a button or a trigger of that side of the gamepad |
| `stick-left-x`, `stick-left-y`, `stick-right-x`, `stick-right-y` | -1 to 1 | the sticks |
| `look-x`, `look-y` | -1 to 1 | where it looks |
| `blink` | 0 to 1 | the eyes close for a moment |
| `sleep` | 0 to 1 | it sleeps |
| `busy` | 0 to 1 | how much the user does |
| `hit` | about 0 to 1 | a short push at each key, click or button |
| `sway` | about -1 to 1 | swings after a push, for ears and antennae |
| `spin` | 0 to 1, then again | turns while the user is busy |

Left and right are those of the picture, as the user sees it. They can go a
little past their values, as a spring does.

`"show": { "left-key": [0.4, 0.6] }` makes a layer appear while `left-key` goes
from 0.4 to 0.6. The other way round, `[0.6, 0.4]`, makes it disappear. With
several movements, all have to be there.

## Groups: move rather than change the picture

A group moves, turns and stretches its layers. It is smoother than one picture
for each pose.

```json
"groups": [
  { "name": "head", "pivot": [200, 180],
    "moves": { "hit": { "y": 4 }, "look-x": { "x": 6, "turn": 2 } } },
  { "name": "ears", "in": "head", "pivot": [200, 90],
    "moves": { "sway": { "turn": 12 } } }
],
"layers": [
  { "picture": "ears.png", "in": "ears" },
  { "picture": "head.png", "in": "head" }
]
```

- `moves` says how far the group goes when the movement is at 1: `x` and `y` in
  units of the skin, `turn` in degrees clockwise, `wide` and `tall` added to its
  size (`-0.9` for `tall` closes an eye).
- `pivot` is the point it turns and stretches around.
- `in` puts a group in another one, listed before it: ears follow the head.

## Limbs

An arm that joins two groups, drawn as a curved line:

```json
{ "limb": {
    "from": { "in": "body", "at": [167, 206] },
    "to": { "in": "left-hand", "at": [144, 233] },
    "bend": [-13, -4], "width": 15, "color": "#8b5cf6",
    "outline": "#25143f", "outline_width": 3.5 } }
```

`bend` moves the middle of the line. `outline` may be left out.

## Pictures

- `"at": [x, y]` puts the corner of a picture somewhere else than at 0, 0.
- `"picture": "all.svg#head"` takes one element of an SVG by its `id`, so that
  one file holds the whole skin. The element has to be at the top of the file or
  in groups without a `transform`, and the SVG needs the same `viewBox` as its
  `width` and `height`.
- An SVG stays sharp at every size. For a PNG, draw the skin at the largest
  size you want: the source is 300, 450 or 900 pixels high.
- Text, `<use>`, `<image>` and DOCTYPE are not taken in an SVG. Turn texts into
  paths and expand the copies.

## Colors the user may change

```json
"colors": {
  "body": ["#8b5cf6", "#6b3fd4", "#b295ff"],
  "accent": ["#ff4d5e"],
  "desk": ["#4a3575", "#37265a"]
}
```

The first color of a list is the main one, the others are its shades. When the
user chooses a color, these exact colors are replaced in the SVGs and the
limbs, each with its shade. Write them as `#rrggbb` in the SVG. A PNG keeps its
colors.

## Limits

| What | At most |
|---|---|
| the zip | 16 MiB, 256 files |
| the size of the skin | 16 to 2048 on each side, one side at most 4 times the other |
| pictures used | 64 |
| `skin.json`, one SVG | 1 MiB |
| one PNG | 8 MiB, 2048 x 2048 pixels |
| layers, groups | 96, 32 |
| the drawn parts, at the size of the source | 64 MiB |

Names of files are made of letters, digits, spaces, `-`, `_` and `.`. Files of
the zip that the manifest does not name are left aside.
