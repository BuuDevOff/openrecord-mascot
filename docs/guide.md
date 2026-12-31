# User guide

[Français](guide.fr.md)

## Add it to a scene

Install the plugin from the Marketplace of OpenRecord and turn it on. In
Production, choose **Add source > Plugin** and pick **OR Mascot** in the menu
of the source. The same menu holds the settings. Add the source several times
to have several mascots: each has its own settings.

OpenRecord asks for three permissions:

| Permission | Why |
|---|---|
| show pictures | the mascot is one |
| know what you do with the keyboard, the mouse and gamepads | to move with you |
| show notifications | to say why a skin of yours cannot be used |

## What it does

- **Keyboard**: the hand of that side presses a key. The space bar is for each
  hand in turn.
- **Mouse**: the right hand goes to the mouse, moves it, clicks and turns the
  wheel. It comes back when you type on the right side.
- **Gamepad**: both hands take the gamepad, with its sticks and its buttons.
- **Rest**: it blinks now and then. After a minute without anything it falls
  asleep, and the next key wakes it up.

## Settings

| Setting | What it changes |
|---|---|
| Mascot | Flicker the moth, Reel the tape recorder, or your own skin |
| Skin file | your skin, a zip: see [Make a skin](skins.md) |
| Size of the picture | 300, 450 or 900 pixels high. Take a larger one only if the mascot is blurred in your scene: it costs more while it moves |
| Mirror | flips the picture from left to right, the mouse included |
| Hands on the keyboard | which hand answers which side. "Left hand, right hand on the mouse" is for games |
| Speed of the movements | from half to twice as fast |
| Asleep after | in seconds, 0 for never |
| Blinks | off, nothing at all is drawn while you do nothing |
| Follow the keyboard, the mouse, gamepads | off, OpenRecord does not tell the plugin about it, unless another mascot follows it |
| Your own colors | the body, the details and the desk |

## Your keys

The plugin keeps no key. As soon as OpenRecord tells it one, it is turned into
"left side", "right side" or "space bar", and only a count of what is held
stays in memory. Nothing is written on the disk or sent anywhere, and the
picture does not show which key it was: the key that lights up is picked from
the count.

When OpenRecord hides your keys, the mascot lets go of everything and rests.

## When something is wrong

- **It does not move**: look at the permissions of the plugin in the
  Marketplace, and at the three "Follow" settings.
- **Your skin is not shown**: a notification says why. Flicker is shown instead.
