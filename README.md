# Parix 42

Firmware for the **[Parix 42](https://parix.in/products/parix-42-wireless-low-profile-split-keyboard)**, a 42-key wireless
low-profile split keyboard with a trackpad on the right half and a small screen on the
left. It runs [RMK](https://github.com/HaoboGu/rmk),
a keyboard firmware written in Rust, on a nice!nano v2 (nRF52840) in each half. The two
halves talk to each other over Bluetooth, and the keyboard talks to your computer over
Bluetooth or USB.

This page is the manual. The Parix 42 is based on the
[Corne V4](https://github.com/foostan/crkbd); the rest is modified by
[Parix](https://parix.in), who build and test each keyboard in Bengaluru.

**[Buy the Parix 42 at parix.in →](https://parix.in/products/parix-42-wireless-low-profile-split-keyboard)**

| | |
|---|---|
| **Keys** | 42: three rows of six and three thumb keys on each half, no number row |
| **Switches** | Kailh Choc v2 Red linear, hot-swap |
| **Pointer** | 43 × 40 mm multi-touch trackpad on the right half |
| **Screen** | 0.91" OLED on the left half |
| **Wireless** | Bluetooth to four computers, or USB-C; a battery and a power switch in each half |
| **Tenting** | 10° magnetic legs, two per half, in the box |
| **Remapping** | [Vial](#changing-the-keymap-with-vial), live, no flashing |

- [Quick start](#quick-start)
- [The keymap](#the-keymap)
- [Connecting: USB and Bluetooth](#connecting-usb-and-bluetooth)
- [The trackpad](#the-trackpad)
- [The screen and sleep](#the-screen-and-sleep)
- [Battery](#battery)
- [Changing the keymap with Vial](#changing-the-keymap-with-vial)
- [Updating the firmware](#updating-the-firmware)
- [If something goes wrong](#if-something-goes-wrong)
- [Building from source](#building-from-source)
- [Hardware reference](#hardware-reference)

## Quick start

![Where things are on the Parix 42: USB ports, power switches, screen, thumb keys and trackpad](docs/quickstart.svg)

1. **Charge.** Plug a USB-C cable into the top edge of each half. The halves charge
   whether they are switched on or off. (No cable is in the box; any USB-C cable does.)
2. **Switch on.** Slide the power switch, on the top edge under the USB socket, on the
   right half, then the left. The left
   half's screen comes on. The two halves find each other by themselves.
3. **Pair.** Open your computer's Bluetooth settings and choose **Parix 42**. The screen
   shows `BT1?` while it waits and `BT1` once connected. No Bluetooth? Plug the **right**
   half in by USB and it types over the cable.
4. **Type.** The base layer is QWERTY. Hold a thumb key to reach another layer: Space for
   arrows, Backspace for numbers, Enter for symbols, Esc for media and Bluetooth. The
   full map is [below](#the-keymap).
5. **Point.** Move a finger on the trackpad, tap to click, and move two fingers to
   scroll. More in [The trackpad](#the-trackpad).

**Tenting.** The legs in the box hold to the underside of each half by magnets and tent
it by 10°. Pull them off to lie the keyboard flat.

The keyboard sleeps after ten minutes; press any key or touch the trackpad to wake it. If
something does not behave, see [If something goes wrong](#if-something-goes-wrong).

## The keymap

![Parix 42 keymap](docs/keymap.svg)

The drawing above is generated from the firmware's own keymap file after every change,
so it is always what the keyboard ships with. Download it at full size:
[docs/keymap.svg](docs/keymap.svg).

**How to read it.** The large label is what a key types when tapped, and the small word
under it is what the key does when **held**: the home row holds modifiers (A = Cmd,
S = Opt, D = Ctrl, F = Shift, mirrored on the right as J = Shift, K = Ctrl, L = Opt,
' = Cmd), and the six thumb keys each hold a layer. An orange key is the one you are
holding to be on that layer. The small diagrams under "Combos" show two keys to press
together.

| Layer | Hold | What is on it |
|---|---|---|
| **BASE** | – | QWERTY, Hyper (⌃⌥⇧⌘) on the right pinky |
| **NAV** | Space (left thumb) | Arrows on H J K L, Home/End/PgUp/PgDn, Cmd-Z/X/C/V, Caps Lock |
| **NUM** | Backspace (right thumb) | Number pad on the left hand, brackets and symbols around it |
| **SYM** | Enter (right thumb) | The same positions as NUM, shifted: `{ } ( ) & * ! @` … |
| **MEDIA** | Esc (left thumb) | Screen, media and volume, USB/BT switch, Bluetooth profiles |
| **FUN** | Delete (right thumb) | F1–F12 on the left hand, Print Screen, Scroll Lock, Pause |
| **MOUSE** | Tab (left thumb) | Pointer and wheel keys, mouse buttons on the left thumbs, pointer speed and sniper; also switched on by the trackpad |
| **DISPOFF** | Esc + Y toggles | Nothing: the screen goes dark |

**Combos** (press together): Q+W = Esc, O+P = Backspace, F+J = Caps Word, X+C = Cmd-C,
C+V = Cmd-V, X+V = Cmd-X, J+M = `-`, H+N = `_`, F+V = `=`, S+X = `` ` ``, L+' = `;`.

**Tap-hold timing.** A home-row key is a letter when tapped and a modifier when held
(about 200 ms), and it never becomes a modifier for a key on the same hand, so rolling
"as" or "df" types the letters. A thumb key becomes a layer only once it has been held
for that fifth of a second: press the next key sooner and you get the tap, so a quick
"space, n" is always a space and an n.

## Connecting: USB and Bluetooth

The **right half is the brain**: it connects to the computer, runs the keymap and reads
the trackpad, which keeps the pointer quick over Bluetooth. The left half connects to the
right over Bluetooth by itself; nothing to pair there.

- **USB:** plug the right half in. It types over USB whenever Bluetooth is not connected.
- **Bluetooth:** pair "Parix 42" in your computer's Bluetooth settings. Four computers can
  be remembered, one per profile. With the Esc thumb key held:

| Esc + | Does |
|---|---|
| M , . / | Switch to Bluetooth profile 1, 2, 3, 4 |
| M , . / held for 5 seconds | Forget that profile's pairing and open it for pairing again |
| N | Switch typing between USB and Bluetooth when both are connected |
| J K L ' | Previous track, volume down, volume up, next track |
| Right thumbs | Stop, play / pause, mute |
| U / I | Computer screen dimmer / brighter |
| O / P | The keyboard's own screen dimmer / brighter (five subtle steps) |
| Y | Keyboard screen dark, until you press it again |

Pairing is remembered across power-offs and firmware updates. If an update does clear it
(see [Updating](#updating-the-firmware)), forget "Parix 42" on the computer and pair
again, otherwise the computer keeps trying the old pairing.

## The trackpad

The right half carries a 43 × 40 mm Azoteq TPS43 trackpad.

- **Pointer:** touch and move anywhere on the pad.
- **Click:** tap with one finger for a left click, with two fingers for a right click.
- **Drag:** hold a finger still for a third of a second, then move. The left button
  stays down until the finger lifts.
- **Scroll:** move two fingers up, down or sideways.
- **Zoom:** pinch two fingers apart or together (Cmd and +, Cmd and −).
- **Other buttons:** moving the pointer switches the keyboard to the MOUSE layer for
  about two-thirds of a second after the last movement. While it is on, the left thumb
  keys are mouse buttons: **Esc = middle, Space = left click, Tab = right click**. Hold
  Tab to stay on the layer.
- **Speed:** on the MOUSE layer, **W** makes the pointer slower and **E** faster, in nine
  steps from 40% to 200%. The setting is kept when the keyboard is switched off, and the
  screen shows it (`PTR 100%`). Hold **G** for the sniper: the pointer crawls, for fine
  work.
- **Wake:** touching the pad wakes a sleeping keyboard.

If the pad ever stops moving the pointer, or scrolls and zooms under one finger, take
your hands off it for 4 seconds. It was switched on with something touching it, and it
takes its bearings again by itself.

**Pointer feel.** The pointer is made to move as it does under a MacBook's own trackpad,
without changing any setting on the Mac. It was tuned on one Mac over USB; on another
Mac, over Bluetooth, or after changing the Mac's tracking speed it will be close but not
matched. The speed keys change the speed without changing the feel. How it was measured,
and how to measure again, is in [docs/NOTES.md](docs/NOTES.md#pointer-feel).

**Settings.** The pad's direction, speed, scroll and zoom rates, and each gesture's
on/off switch are in `[[split.central.input_device.iqs5xx]]` in `config/keyboard.toml`,
with a comment on each. After changing one, rebuild and flash the right half. A one-finger
flick gesture (`swipes`: back / forward, Mission Control / App Exposé) is built in but
switched off, because a flick is also how the pointer is thrown across the screen.

## The screen and sleep

The left half has a small screen (the right has the trackpad in its place):

![The left half's screen in four states](docs/oled.png)

| Where | What |
|---|---|
| Top left | The layer in use |
| Top right | The links to your computer: `USB` when one is plugged into the right half, and `BT` with the profile number (1–4). **The one in the filled box is where your typing is going.** `BT2` alone = connected; `BT2..` = paired, looking for its computer; `BT2?` = nothing paired on this profile, open for pairing. Esc + N chooses between the two. If the one you chose cannot be used (Bluetooth chosen but its computer is not connected), typing stays on the other and your choice is shown as an **outline**; it takes over as soon as it connects |
| Bottom left | The modifiers held right now, as their Mac symbols (⌘ ⌥ ⌃ ⇧), and a boxed **A** while Caps Lock is on. On the MOUSE layer with no modifier held: the pointer's speed (`PTR 100%`), or `SNIPE` while the sniper key is held |
| Bottom right | Both batteries, left then right, with a bar under each. A bolt replaces the letter while that half is plugged in and charging; `--` means the right half is not linked, or has not yet reported its level |

The screen starts at its dimmest setting, and Esc + O / P steps it; the setting is
remembered. To change where a new keyboard starts, set `OLED_BRIGHTNESS` (0 dimmest to 4
brightest) in `src/status.rs` and reflash the left half.

After **ten minutes** without a key or a pointer move the keyboard sleeps and the screen
is switched off. **Press any key on either half, or touch the trackpad, to wake it.** The
trackpad stays powered through sleep so that it can do this; its chip idles in a
low-power mode.

## Battery

Each half takes a 3.7 V lithium-polymer cell, switched by the slide switch on the board
and charged through that half's USB port; the charger works whether the switch is on or
off. The right half reports its level to the computer; the screen shows both halves.

The percentage is an estimate from the cell's voltage. Expect it to be right to within
about five to ten points. Use the slide switch when the keyboard is put away for long.

## Changing the keymap with Vial

The keymap can be edited live, no reflashing, with [Vial](https://get.vial.today)
(desktop app) or [vial.rocks](https://vial.rocks) in Chrome.

1. Connect the keyboard:
   - **vial.rocks in Chrome** works over Bluetooth or USB. Chrome asks you to choose
     "Parix 42" from a list.
   - **The Vial desktop app** needs the **right half on USB** (version 0.7.3 fails over
     Bluetooth on macOS). If the keyboard is also connected over Bluetooth, Vial may pick
     the Bluetooth entry and fail: disconnect it in the computer's Bluetooth menu first,
     or choose the other "Parix 42" in Vial's device list.
2. Open Vial. When it asks you to unlock, **hold both left thumb keys** (Space and Tab,
   the two inner ones) until it continues. The left half must be switched on.
3. Change keys, layers, combos; every change is saved on the keyboard at once.

The pointer keys are in Vial's custom keys: "Ptr -", "Ptr +", "Snipe" and "Ptr cal".

Vial keeps its changes in the keyboard's memory, and firmware updates keep them (see
[Updating](#updating-the-firmware)).

## Updating the firmware

The latest firmware built from this repository is always at
**[Releases → latest](https://github.com/dieselsaurav/parix42/releases/tag/latest)**:

| File | Goes on |
|---|---|
| `parix42-rmk-left.uf2` | the **left** half |
| `parix42-rmk-right.uf2` | the **right** half |
| `parix42-rmk-reset.uf2` | either half, only to wipe its memory (see below) |

To flash a half:

1. Connect it by USB.
2. Press the reset button **twice quickly**. A drive called `NICENANO` appears on the
   computer.
3. Copy the `.uf2` file for that half onto the drive. The drive disappears and the half
   restarts with the new firmware within a few seconds. (If the computer complains that
   the copy failed at the very end, that is normal; the half had already restarted.)

Update both halves from the same release; they must match. Changes that only touch the
keymap need only the right half.

**What an update keeps.** Bluetooth pairings, Vial edits and the selected profile are
kept across firmware updates. The exception is an update that changes how settings are
stored: its first start clears them, and you then forget "Parix 42" on your computers and
pair again.

Because Vial edits are kept, a key you changed in Vial stays as you set it even when a
new firmware ships a different keymap. To take the firmware's own keymap again, flash
`parix42-rmk-reset.uf2` first (see [Start over](#if-something-goes-wrong)).

**Coming from another firmware:** flash `parix42-rmk-reset.uf2` on each half first, then the normal firmware, and forget
the old keyboard on your computers.

## If something goes wrong

**The computer shows "Parix 42" but typing does nothing, or it keeps connecting and
disconnecting.** The computer still holds an old pairing. Forget the device in the
Bluetooth settings and pair again.

**Keys from one half don't type.** The halves have lost each other. Switch both off at
the slide switch, wait a few seconds, switch the right on first, then the left.

**The pointer does not move, or one finger scrolls or zooms.** Take your hands off the
pad for 4 seconds (see [The trackpad](#the-trackpad)).

**A half won't take a firmware file / the `NICENANO` drive never appears.** Try the
double-tap on the reset button again (two presses within half a second); try another
cable or USB port. The bootloader is independent of the firmware, so a failed flash never
"bricks" the half: double-tap again and copy the file again.

**Vial won't connect.** Over Bluetooth use vial.rocks in Chrome; the desktop app needs
USB on the right half. Unlock with both left thumb keys (see [Vial](#changing-the-keymap-with-vial)).

**Start over.** Flash `parix42-rmk-reset.uf2` on a half: it wipes that half's stored
memory (pairings, Vial edits), blinks the module's blue LED slowly when done, and waits.
Then flash the normal firmware for that half again.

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

Where things are:

| Path | What |
|---|---|
| `config/keyboard.toml` | The keymap and the whole hardware description: pins, layers, combos, tap-hold timing, Bluetooth, trackpad, storage. Read at compile time. A keymap changed here does not replace keys stored on the keyboard by Vial; flash the reset image first for that |
| `config/vial.json` | The layout as Vial draws it |
| `config/layout.json` | The keys where they are on the PCB (positions and angles from its KiCad file); `docs/keymap.svg` is drawn on it |
| `src/central.rs`, `src/peripheral.rs` | The two binaries: central is the right half (`parix42-rmk-right.uf2`), peripheral the left (`parix42-rmk-left.uf2`) |
| `src/rail.rs` | The switched supply to the display header: off in sleep on the left half (the screen), kept on on the right (the trackpad, so it can wake the keyboard) |
| `src/status.rs`, `src/status_view.rs` | The left half's screen. What it shows of the right half arrives through `vendor/rmk/rmk/src/panel.rs` |
| `src/reset.rs` | The memory-wipe image |
| `vendor/rmk`, `vendor/nrf-mpsl` | RMK and Nordic's MPSL bindings, with this keyboard's changes; each `*PATCH*.md` there says what was changed and why |
| `scripts/` | Flashing helpers for macOS, the keymap renderer, the pointer calibration recorder, passive Mac-side monitors |

**Where the code comes from.** The [Parix 52](https://github.com/dieselsaurav/parix52)'s firmware (commit `301802d`)
with the 42-key layout of the earlier
[Corne port](https://github.com/dieselsaurav/parix-rmk-corne), which runs on this same
PCB. What differs from the Parix 52: no key lights (the PCB has none), four rows instead
of five, three thumb keys a side, the TPS43 in place of the Cirque pad, and the roles the
other way round: here the half with the pad is the central and the screen is on the
peripheral.

Development notes (what has been tried on the hardware, measurements, why things are the
way they are) are in [docs/NOTES.md](docs/NOTES.md).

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

**Going back to ZMK or another firmware:** RMK uses Nordic's newer Bluetooth controller
instead of the SoftDevice. Before flashing a SoftDevice-based firmware such as ZMK you
must first re-flash the
[nice!nano bootloader](https://nicekeyboards.com/docs/nice-nano/troubleshooting#my-nicenano-seems-to-be-acting-up-and-i-want-to-re-flash-the-bootloader).

**Trackpad wiring.** Five wires from the pad's six solder pads (or its connector J1) to the right half's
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

## Licence

This firmware is MIT OR Apache-2.0, like RMK. Vendored code keeps its own licences
(see `vendor/*/LICENSE-*`).
