# Parix 42

[![Build](https://github.com/dieselsaurav/parix42/actions/workflows/build.yml/badge.svg)](https://github.com/dieselsaurav/parix42/actions/workflows/build.yml)
[![Latest firmware](https://img.shields.io/badge/firmware-latest-2ea44f)](../../releases/tag/latest)

Firmware for the **Parix 42**, a 42-key wireless split keyboard with a trackpad.

| | |
|---|---|
| **PCB** | [Corne V4 Pro Micro Edition](https://github.com/klouderone/cornev4promicroedition) |
| **Controllers** | nice!nano v2, one in each half |
| **Left half** | Small OLED screen |
| **Right half** | Azoteq TPS43 trackpad; connects to the computer |
| **Links** | Bluetooth between the halves; Bluetooth or USB to the computer |
| **Firmware** | [RMK](https://github.com/HaoboGu/rmk), written in Rust |

![Parix 42 keymap](docs/keymap.svg)

## Contents

| Using it | Maintaining it |
|---|---|
| [Quick start](#quick-start) | [Updating the firmware](#updating-the-firmware) |
| [The keymap](#the-keymap) | [Changing the keymap with Vial](#changing-the-keymap-with-vial) |
| [Connecting: USB and Bluetooth](#connecting-usb-and-bluetooth) | [If something goes wrong](#if-something-goes-wrong) |
| [The trackpad](#the-trackpad) | [Building from source](#building-from-source) |
| [The screen and sleep](#the-screen-and-sleep) | [Hardware reference](#hardware-reference) |

## Status

As of 18 December 2026 the firmware runs on the keyboard, with the right half as the
brain (see [Connecting](#connecting-usb-and-bluetooth)).

| | |
|---|---|
| **Tried on the hardware** | Typing from both halves, Bluetooth and USB, the screen; on the trackpad: pointer, tap, two-finger tap, vertical scroll, sideways scroll, pinch to zoom, the MOUSE layer, speed keys, sniper, waking by touch |
| **Built, not yet confirmed** | Hold-then-move drag, recovery from a stuck touch, what the left screen shows of the right half, Vial over Bluetooth, swipes |
| **Measured** | Over Bluetooth to a Mac, 15 seconds of steady movement: reports every 15 ms, 20 of 1,638 arriving late (20 ms or more), the worst 46 ms. With the left half as the brain it was 92 of 1,546 and 74 ms |
| **Tuned to one setup** | The pointer's feel matches one MacBook over USB; see [Pointer feel](#pointer-feel) |

## Quick start

1. Download the three files from **[Releases → latest](../../releases/tag/latest)**.
2. Flash `parix42-rmk-left.uf2` to the **left** half and `parix42-rmk-right.uf2`
   to the **right** half ([how](#updating-the-firmware)).
3. Plug the **right** half into the computer (it is the half that talks to the computer,
   because it carries the trackpad), or pair "Parix 42" over Bluetooth.

The halves find each other by themselves. Switch both on; the left half's screen shows
`--` for the right battery until they are linked.

## The keymap

The drawing at the top of this page is generated from the firmware's own keymap file, so
it cannot disagree with what the keyboard does.

### Reading the drawing

| In the drawing | Means |
|---|---|
| Large label | What the key types when tapped |
| Small grey label under it | What the key does when **held** |
| Orange key | The key you are holding to be on that layer |
| Dashed outline | Nothing on this layer |
| Small diagrams under "Combos" | Press the two orange keys together |

### Layers

| Layer | Hold | What is on it |
|---|---|---|
| **BASE** | – | QWERTY, Hyper (⌃⌥⇧⌘) on the right pinky |
| **NAV** | Space (left thumb) | Arrows on H J K L, Home/End/PgUp/PgDn, Cmd-Z/X/C/V, Caps Lock |
| **NUM** | Backspace (right thumb) | Number pad on the left hand, brackets and symbols around it |
| **SYM** | Enter (right thumb) | The same positions as NUM, shifted: `{ } ( ) & * ! @` … |
| **MEDIA** | Esc (left thumb) | Screen, media and volume, USB/BT switch, Bluetooth profiles |
| **FUN** | Delete (right thumb) | F1–F12 on the left hand, Print Screen, Scroll Lock, Pause |
| **MOUSE** | Tab (left thumb), or touch the trackpad | Pointer and wheel keys, mouse buttons on the thumbs, pointer speed and sniper |

An eighth layer, DISPOFF, has no keys: Esc + Y switches it on and off, and while it is on
the screen is dark.

### Home-row modifiers

A home-row key is a letter when tapped and a modifier when held for about 200 ms.

| Left hand | A | S | D | F |
|---|---|---|---|---|
| **Held** | Cmd | Opt | Ctrl | Shift |

| Right hand | J | K | L | ' |
|---|---|---|---|---|
| **Held** | Shift | Ctrl | Opt | Cmd |

- A home-row key never becomes a modifier for a key on the same hand, so rolling "as" or
  "df" types the letters.
- A thumb key becomes a layer only once it has been held for that fifth of a second:
  press the next key sooner and you get the tap.

### Combos

Press the two keys together.

| Keys | Gives | | Keys | Gives |
|---|---|---|---|---|
| Q + W | Esc | | J + M | `-` |
| O + P | Backspace | | H + N | `_` |
| F + J | Caps Word | | F + V | `=` |
| X + C | Cmd-C | | S + X | `` ` `` |
| C + V | Cmd-V | | L + ' | `;` |
| X + V | Cmd-X | | | |

## Connecting: USB and Bluetooth

The **right half is the brain**: it connects to the computer, runs the keymap and reads
the trackpad. The left half connects to the right over Bluetooth by itself; there is
nothing to pair there. (Until 18 Dec 2026 the left was the brain. Over Bluetooth the
pointer then lagged, because every reading of the pad crossed two radio links.)

| Link | How |
|---|---|
| **USB** | Plug the right half in. It types over USB whenever Bluetooth is not connected |
| **Bluetooth** | Pair "Parix 42" in the computer's Bluetooth settings. Four computers are remembered, one per profile |

### Esc-thumb shortcuts

Hold the Esc thumb key (the MEDIA layer) and press:

| Key | Does |
|---|---|
| M , . / | Switch to Bluetooth profile 1, 2, 3, 4 |
| M , . / held for 5 seconds | Forget that profile's pairing and open it for pairing again |
| N | Switch typing between USB and Bluetooth when both are connected |
| J K L ' | Previous track, volume down, volume up, next track |
| U / I | Computer screen dimmer / brighter |
| O / P | The keyboard's own screen dimmer / brighter (five subtle steps) |
| Y | Keyboard screen dark, until you press it again |
| Right thumbs | Stop, play / pause, mute |

> [!NOTE]
> Pairing is remembered across power-offs. After a firmware update that changes the
> keymap file, all pairings are cleared (see [Updating](#updating-the-firmware)): forget
> "Parix 42" on the computer and pair again.

## The trackpad

The right half carries an Azoteq TPS43 (43 × 40 mm, IQS572 chip) wired to the display
header in place of a display.

### Gestures

| Do this | And this happens |
|---|---|
| Touch and move | The pointer moves |
| Tap with one finger | Left click |
| Hold a finger still for 0.3 s, then move | Drag: the left button is down until the finger lifts |
| Tap with two fingers | Right click |
| Move two fingers up, down or sideways | Scroll |
| Pinch two fingers apart or together | Zoom in or out (Cmd and +, Cmd and −) |
| Touch the pad while the keyboard sleeps | It wakes |

Drag works as in QMK's driver for this chip (`press_and_hold`). The earlier tap-then-hold
drag (`drag = true`) is still in the firmware but switched off: moving the pointer was
being taken for it.

If the pad ever stops moving the pointer and scrolls or zooms under one finger, it is
seeing a touch that is not there (it took its bearings with something on it at power-up).
Take your hands off it for 12 seconds and it takes them again.

### With the other hand

Moving the pointer switches the keyboard to the MOUSE layer until about two-thirds of a
second after the movement stops. Hold **Tab** to stay on it.

| Key on the MOUSE layer | Does |
|---|---|
| Left thumbs: Esc, Space, Tab | Middle, left and right click |
| **W** | Pointer slower, one step |
| **E** | Pointer faster, one step |
| **G**, held | Sniper: the pointer crawls, for fine work |

The pointer's speed has nine steps from 40% to 200%. It is kept when the keyboard is
switched off, and the screen shows it (`PTR 100%`) while the MOUSE layer is on.

### Gestures that ship switched off

Both are built in. Each also fires by accident in ordinary use, so they are off until
switched on in `config/keyboard.toml`.

| Setting | Gesture | Does | Why it is off |
|---|---|---|---|
| `swipes` | A quick one-finger flick | Left / right: forward / back. Up / down: Mission Control / App Exposé | A flick is also how the pointer is thrown across the screen |

### Pointer feel

The pointer is made to move as it does under a MacBook's own trackpad, without changing
any setting on the Mac.

macOS treats the keyboard as a mouse and applies its mouse acceleration to it. The
firmware sends the movement that this acceleration turns into the trackpad's response.
Both halves of that were taken from one Mac:

| | Where it comes from |
|---|---|
| **The trackpad's curve** | Read from that Mac's hardware registry |
| **What macOS does with this keyboard's movement** | Measured: the firmware sends bursts of known size and `scripts/ptrcal.swift` records how far the pointer goes |

> [!IMPORTANT]
> It is tuned to that Mac, over USB, at the Mouse and Trackpad tracking speeds it had. On
> another Mac, over Bluetooth, or after changing either tracking speed, it will be close
> but not matched. The speed keys change the speed without changing the feel.

To measure again:

1. With Vial, put the "Ptr cal" key on a layer.
2. Run `swift scripts/ptrcal.swift`.
3. Press the key and keep your hands off every pointing device for half a minute.
4. Put the numbers into the script in `vendor/rmk/PATCH.md` and rebuild.

### Wiring

Five wires from the pad's six solder pads (or its connector J1) to the right half's
display header. NRST stays unconnected.

| TPS43 | Header pad | nice!nano |
|---|---|---|
| 6 SDA | 1 (MOSI) | P0.17 |
| 5 SCL | 2 (SCK) | P0.20 |
| 4 VDDHI | 3 (VCC) | 3.3 V |
| 3 GND | 4 (GND) | GND |
| 1 RDY | 5 (CS) | P0.06 |

No pull-up resistors are fitted: the firmware uses the controller's internal ones on SDA
and SCL (about 13 kΩ). If the pad is not found at all, add a 4.7 kΩ resistor from each
line to VCC.

### Tuning

All of these are in `[[split.central.input_device.iqs5xx]]` in `config/keyboard.toml`.

| To change | Setting |
|---|---|
| Pointer direction, to suit how the pad is mounted (the swipes turn with it) | `proc_swap_xy`, `proc_invert_x`, `proc_invert_y` |
| Pointer speed at the pad, percent of the chip's resolution | `speed` |
| Scroll direction and speed (higher divisor = slower) | `scroll_invert`, `scroll_divisor` |
| Zoom (higher divisor = more finger travel per step) | `zoom`, `zoom_divisor` |
| Each gesture on or off | `tap`, `two_finger_tap`, `scroll`, `drag`, `zoom`, `press_and_hold`, `swipes` |

After changing any of them, rebuild and flash the **right** half only. (Changing this file
also clears the right half's stored settings; see [Memory wipe](#memory-wipe).)

The pointer feel is tabulated for `speed = 70`. Change it and the table needs making
again.

## The screen and sleep

The left half has a small screen. The right half is the one that knows most of what it
shows (the layer, the links, its own battery, the pointer's speed) and sends it across.

![The left half's screen in four states](docs/oled.png)

| Where | What |
|---|---|
| **Top left** | The layer in use |
| **Top right** | The links to the computer; see below |
| **Bottom left** | The modifiers held right now, as their Mac symbols (⌘ ⌥ ⌃ ⇧), and a boxed **A** while Caps Lock is on. On the MOUSE layer with no modifier held: the pointer's speed (`PTR 100%`), or `SNIPE` while the sniper key is held |
| **Bottom right** | Both batteries, left then right, with a bar under each. A bolt replaces the letter while that half is plugged in and charging; `--` means the right half is not linked, or has not yet reported its level |

### The links, top right

`USB` appears when a computer is plugged into the right half, and `BT` with the profile number (1–4).
**The one in the filled box is where your typing is going.**

| Shown | Means |
|---|---|
| `BT2` | Connected |
| `BT2..` | Paired, looking for its computer |
| `BT2?` | Nothing paired on this profile; open for pairing |
| An outline round one | You chose it with Esc + N, but it cannot be used right now (Bluetooth chosen but its computer is not connected). Typing stays on the other, and yours takes over as soon as it connects |

### Brightness

The screen starts at its dimmest setting, and Esc + O / P steps it. To change where it
starts, set `OLED_BRIGHTNESS` (0 dimmest to 4 brightest) in `src/status.rs` and reflash
the left half; pairings are kept. The level set with the keys is remembered on the right
half and sent to the screen each time the halves link.

### Sleep

After **ten minutes** without a key or a pointer move the keyboard sleeps and the screen
is switched off. **Press any key on either half, or touch the trackpad, to wake it.**

The trackpad stays powered through sleep so that it can wake the keyboard. Its chip idles
in a low-power mode, which costs the right half's cell a little standby time (not
measured).

### Batteries

Each half takes a 3.7 V lithium-polymer cell, switched by the slide switch on the board
and charged through that half's USB port. The percentage on the screen is an estimate
from the cell's voltage, right to within about five to ten points.

## Changing the keymap with Vial

The keymap can be edited live, with no reflashing, in [Vial](https://get.vial.today)
(desktop app) or [vial.rocks](https://vial.rocks) in Chrome.

1. Connect the **right half by USB**. If it is also connected over Bluetooth, Vial may
   pick the Bluetooth entry and fail: disconnect it in the computer's Bluetooth menu
   first, or choose the other "Parix 42" in Vial's device list.
2. Open Vial. When it asks you to unlock, **hold both left thumb keys** (Space and Tab,
   the two inner ones) until it continues. The left half must be switched on and linked
   for this.
3. Change keys, layers, combos. Every change is saved on the keyboard at once.

The pointer keys are in Vial's custom keys: "Ptr -", "Ptr +", "Snipe" and "Ptr cal".

> [!NOTE]
> Vial keeps its changes in the keyboard's memory. A firmware update that changes the
> keymap file resets them; plain firmware updates keep them.

## Updating the firmware

The latest firmware built from this repository is at
**[Releases → latest](../../releases/tag/latest)**:

| File | Goes on |
|---|---|
| `parix42-rmk-left.uf2` | The **left** half |
| `parix42-rmk-right.uf2` | The **right** half |
| `parix42-rmk-reset.uf2` | Either half, only to wipe its memory (see below) |

### Flashing a half

1. Connect it by USB.
2. Press the reset button **twice quickly**. A drive called `NICENANO` appears on the
   computer.
3. Copy the `.uf2` file for that half onto the drive. The drive disappears and the half
   restarts with the new firmware within a few seconds.

If the computer complains that the copy failed at the very end, that is normal: the half
had already restarted.

Update both halves from the same release; they must match.

### Coming from a build older than 18 December 2026

The halves changed roles then (the right half became the brain). Each half still holds
the memory of its old role, so once:

1. Flash `parix42-rmk-reset.uf2` on the left half, wait for the slow blue blink, then
   flash `parix42-rmk-left.uf2`.
2. The same on the right half with `parix42-rmk-right.uf2`.
3. Forget "Parix 42" on your computers and pair again. Move the USB cable to the right
   half. Keymap changes made in Vial are gone.

(The older files were called `central` and `peripheral`, and went on the left and right
half in that order.)

### Coming from another firmware

From ZMK, or the Corne RMK build on the same boards: flash `parix42-rmk-reset.uf2` on
each half first, then the normal firmware, and forget the old keyboard on your computers.

### Memory wipe

> [!WARNING]
> When the keymap file (`config/keyboard.toml`) changes between releases, the first start
> of the new firmware clears the keyboard's stored settings: Bluetooth pairings, Vial
> edits, the selected profile. Forget "Parix 42" on your computers and pair again.

## If something goes wrong

| Problem | What to do |
|---|---|
| The computer shows "Parix 42" but typing does nothing, or it keeps connecting and disconnecting | The computer still holds an old pairing. Forget the device in the Bluetooth settings and pair again |
| Keys from one half don't type | The halves have lost each other. Switch both off at the slide switch, wait a few seconds, switch the right on first, then the left |
| A half won't take a firmware file, or the `NICENANO` drive never appears | Try the double-tap on the reset button again (two presses within half a second); try another cable or USB port. The bootloader is independent of the firmware, so a failed flash never "bricks" the half |
| Vial won't connect | Use USB on the right half, not Bluetooth, and unlock with both left thumb keys (see [Vial](#changing-the-keymap-with-vial)) |
| The pointer feels wrong on another computer | It is tuned to one Mac; see [Pointer feel](#pointer-feel) |
| You want to start over | Flash `parix42-rmk-reset.uf2` on a half: it wipes that half's stored memory (pairings, Vial edits), blinks the module's blue LED slowly when done, and waits. Then flash the normal firmware for that half again |

## Building from source

```sh
rustup target add thumbv7em-none-eabihf
cargo install cargo-make
cargo make uf2            # build/parix42-rmk-{left,right,reset}.uf2
cargo make keymap         # docs/keymap.svg (needs: pip install keymap-drawer==0.23.0)
```

Rust 1.96.1 is pinned in `rust-toolchain.toml`; the vendored RMK does not build on newer
compilers.

GitHub Actions builds every push. It attaches the three `.uf2` files to the run,
refreshes the `latest` release on pushes to `main`, and redraws `docs/keymap.svg` and
commits it back whenever the keymap changed.

### Where things are

| Path | What |
|---|---|
| `config/keyboard.toml` | The keymap and the whole hardware description: pins, layers, combos, tap-hold timing, Bluetooth, trackpad, storage. Read at compile time. Changing it wipes the keyboard's stored settings at the next start |
| `config/vial.json` | The layout as Vial draws it |
| `config/layout.json` | The keys where they are on the PCB (positions and angles from its KiCad file); `docs/keymap.svg` is drawn on it |
| `src/central.rs`, `src/peripheral.rs` | The two binaries: central is the right half (`parix42-rmk-right.uf2`), peripheral the left (`parix42-rmk-left.uf2`) |
| `src/rail.rs` | The switched supply to the display header: off in sleep on the left half (the screen), kept on on the right (the trackpad, so it can wake the keyboard) |
| `src/status.rs`, `src/status_view.rs` | The left half's screen. What it shows of the right half arrives through `vendor/rmk/rmk/src/panel.rs` |
| `src/reset.rs` | The memory-wipe image |
| `vendor/rmk`, `vendor/nrf-mpsl` | RMK and Nordic's MPSL bindings, with this keyboard's changes; each `*PATCH*.md` there says what was changed and why |
| `scripts/` | Flashing helpers for macOS, the keymap renderer, the pointer calibration recorder, passive Mac-side monitors |

### Where the code comes from

The [Parix 52](https://github.com/dieselsaurav/parix52)'s firmware (commit `301802d`)
with the 42-key layout of the earlier
[Corne port](https://github.com/dieselsaurav/parix-rmk-corne), which runs on this same
PCB. What differs from the Parix 52: no key lights (the PCB has none), four rows instead
of five, three thumb keys a side, the TPS43 in place of the Cirque pad, and the roles the
other way round: here the half with the pad is the central and the screen is on the
peripheral.

## Hardware reference

Per half: a nice!nano v2 (socketed), 21 hotswap switches, a JST battery plug with slide
switch, and a display header (SSD1306 128×32 OLED on the left, the TPS43 on the right).
The pins below are read off the PCB's schematic.

| Signal | Pro Micro pin | nRF52840 |
|---|---|---|
| Rows R0–R3 | 4, 5, 6, 7 | P0.22, P0.24, P1.00, P0.11 |
| Columns C0–C5 (C0 = outer column on both halves) | 21, 20, 19, 18, 15, 14 | P0.31, P0.29, P0.02, P1.15, P1.13, P1.11 |
| Display header: SDA/MOSI, SCL/SCK, CS | 2, 3, 1 | P0.17, P0.20, P0.06 |
| Switched 3.3 V output enable | – | P0.13 |

| | |
|---|---|
| **Matrix** | 4 rows × 12 columns, COL2ROW; row 3 is the thumb row (three keys a side) |
| **Roles** | Right half = central, left half = peripheral |
| **Finding each other** | Fixed Bluetooth addresses set in `keyboard.toml` |

> [!CAUTION]
> **Going back to ZMK or another firmware:** RMK uses Nordic's newer Bluetooth controller
> instead of the SoftDevice. Before flashing a SoftDevice-based firmware such as ZMK you
> must first re-flash the
> [nice!nano bootloader](https://nicekeyboards.com/docs/nice-nano/troubleshooting#my-nicenano-seems-to-be-acting-up-and-i-want-to-re-flash-the-bootloader).

## Licence

This firmware is MIT OR Apache-2.0, like RMK. Vendored code keeps its own licences
(see `vendor/*/LICENSE-*`).
