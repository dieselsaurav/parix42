# Parix 42

Firmware for the **Parix 42**: a 42-key wireless split keyboard on the
[Corne V4 Pro Micro Edition](https://github.com/klouderone/cornev4promicroedition) PCB,
with a nice!nano v2 in each half, a small screen on the left half and an Azoteq TPS43
trackpad on the right. It runs [RMK](https://github.com/HaoboGu/rmk), a keyboard firmware
written in Rust. The two halves talk to each other over Bluetooth, and the keyboard talks
to your computer over Bluetooth or USB.

The code is the [Parix 52](https://github.com/dieselsaurav/parix52)'s firmware (commit
`301802d`) with the 42-key layout of the earlier
[Corne port](https://github.com/dieselsaurav/parix-rmk-corne), which runs on this same PCB.
What differs from the Parix 52: no key lights (the PCB has none), four rows instead of
five, three thumb keys a side, and the TPS43 in place of the Cirque pad.

> **Status, 11 December 2026:** running on the keyboard. Tried on a real TPS43: pointer,
> tap, two-finger tap, vertical scroll, tap-then-hold drag, the MOUSE layer, the speed keys
> and sniper, the speed on the screen, and waking by touching the pad. **Built but not yet
> tried:** sideways scroll, pinch to zoom, and the two gestures that ship switched off
> (press-and-hold, swipes). The pointer's feel is tuned to one MacBook over USB; see
> [Pointer feel](#pointer-feel).

- [The keymap](#the-keymap)
- [Connecting: USB and Bluetooth](#connecting-usb-and-bluetooth)
- [The trackpad](#the-trackpad)
  - [Pointer feel](#pointer-feel)
- [The screen and sleep](#the-screen-and-sleep)
- [Changing the keymap with Vial](#changing-the-keymap-with-vial)
- [Updating the firmware](#updating-the-firmware)
- [If something goes wrong](#if-something-goes-wrong)
- [Building from source](#building-from-source)
- [Hardware reference](#hardware-reference)

## The keymap

![Parix 42 keymap](docs/keymap.svg)

The drawing is generated from the firmware's own keymap file (`cargo make keymap`; CI
redraws it after every push).

**How to read it.** A small word under a key is what the key does when **held**: the
home row holds modifiers (A = Cmd, S = Opt, D = Ctrl, F = Shift, mirrored on the right),
and each of the six thumb keys holds a layer. Keys drawn between two keys are **combos**:
press both together.

| Layer | Hold | What is on it |
|---|---|---|
| **BASE** | – | QWERTY, Hyper (⌃⌥⇧⌘) on the right pinky |
| **NAV** | Space (left thumb) | Arrows on H J K L, Home/End/PgUp/PgDn, Cmd-Z/X/C/V, Caps Lock |
| **NUM** | Backspace (right thumb) | Number pad on the left hand, brackets and symbols around it |
| **SYM** | Enter (right thumb) | The same positions as NUM, shifted: `{ } ( ) & * ! @` … |
| **MEDIA** | Esc (left thumb) | Screen, media and volume, USB/BT switch, Bluetooth profiles |
| **FUN** | Delete (right thumb) | F1–F12 on the left hand, Print Screen, Scroll Lock, Pause |
| **MOUSE** | Tab (left thumb) | Cursor and wheel keys, mouse buttons on the thumbs; also switched on by the trackpad |
| **DISPOFF** | Esc + Y toggles | Nothing: the screen goes dark |

**Combos** (press together): Q+W = Esc, O+P = Backspace, F+J = Caps Word, X+C = Cmd-C,
C+V = Cmd-V, X+V = Cmd-X, J+M = `-`, H+N = `_`, F+V = `=`, S+X = `` ` ``, L+' = `;`.

**Tap-hold timing.** A home-row key is a letter when tapped and a modifier when held
(about 200 ms), and it never becomes a modifier for a key on the same hand, so rolling
"as" or "df" types the letters. A thumb key becomes a layer only once it has been held
for that fifth of a second: press the next key sooner and you get the tap.

## Connecting: USB and Bluetooth

The **left half is the brain**: it connects to the computer and runs the keymap. The
right half connects to the left over Bluetooth by itself; nothing to pair there.

- **USB:** plug the left half in. It types over USB whenever Bluetooth is not connected.
- **Bluetooth:** pair "Parix 42" in your computer's Bluetooth settings. Four computers can
  be remembered, one per profile. With the Esc thumb held:

| Esc thumb + | Does |
|---|---|
| M , . / | Switch to Bluetooth profile 1, 2, 3, 4 |
| M , . / held for 5 seconds | Forget that profile's pairing and open it for pairing again |
| N | Switch typing between USB and Bluetooth when both are connected |
| J K L ' | Previous track, volume down, volume up, next track |
| U / I | Computer screen dimmer / brighter |
| O / P | The keyboard's own screen dimmer / brighter (five subtle steps) |
| Y | Keyboard screen dark, until you press it again |
| right thumbs | Stop, play / pause, mute |

Pairing is remembered across power-offs. **After a firmware update that changes the
keymap file, all pairings are cleared** (see [Updating](#updating-the-firmware)); then
forget "Parix 42" on the computer and pair again.

## The trackpad

The right half carries an Azoteq TPS43 (43 × 40 mm, IQS572 chip) wired to the display
header in place of a display.

| Do this | And this happens |
|---|---|
| Touch and move | The pointer moves |
| Tap with one finger | Left click |
| Tap, then touch again straight away and hold | Drag. Lift and set down again within 0.3 s to carry on; stay off to drop |
| Tap with two fingers | Right click |
| Move two fingers up, down or sideways | Scroll |
| Pinch two fingers apart or together | Zoom in or out (Cmd and +, Cmd and −) |
| Touch the pad while the keyboard sleeps | It wakes |

- **Buttons under the other hand:** moving the pointer switches the keyboard to the MOUSE
  layer until about two-thirds of a second after the movement stops. While it is on, the
  three **left** thumb keys are middle, left and right click (Esc, Space, Tab). Hold Tab
  to stay on that layer.
- **Pointer speed:** on the MOUSE layer, the **W** key makes the pointer slower and **E**
  faster, nine steps from 40% to 200%. The setting is kept when the keyboard is switched
  off. The screen shows it (`PTR 100%`) while the MOUSE layer is on.
- **Sniper:** hold **G** on the MOUSE layer and the pointer crawls, for fine work.
- A tap's click is released 0.18 s late, because the keyboard waits to see whether a drag
  follows. `drag = false` removes both the drag and the wait.

Two more gestures are built in and switched off, because each also fires by accident in
ordinary use. Switch them on in `config/keyboard.toml`:

| Setting | Gesture | Does | Why it is off |
|---|---|---|---|
| `press_and_hold` | A finger held still | Right click | A finger resting on the pad clicks on its own |
| `swipes` | A quick one-finger flick | Left / right: forward / back. Up / down: Mission Control / App Exposé | A flick is also how the pointer is thrown across the screen |

### Pointer feel

The pointer is made to move as it does under a MacBook's own trackpad, without changing
any setting on the Mac. macOS treats the keyboard as a mouse and applies its mouse
acceleration to it; the firmware sends the movement that this turns into the trackpad's
response. Both halves of that were taken from one Mac:

- the trackpad's curve, read from that Mac's hardware registry;
- what macOS does with this keyboard's movement, **measured**: the firmware sends bursts of
  known size and `scripts/ptrcal.swift` records how far the pointer goes.

So it is tuned to that Mac, over USB, at the Mouse and Trackpad tracking speeds it had.
On another Mac, over Bluetooth, or after changing either tracking speed, it will be close
but not matched. To measure again: put the "Ptr cal" key on a layer with Vial, run
`swift scripts/ptrcal.swift`, press the key, and keep your hands off every pointing device
for half a minute; then put the numbers into the script in `vendor/rmk/PATCH.md` and
rebuild. The speed keys change the speed without changing the feel.

### Wiring

Five wires from the pad's six solder pads (or its connector J1) to the right half's
display header; NRST stays unconnected:

| TPS43 | Header pad | nice!nano |
|---|---|---|
| 6 SDA | 1 (MOSI) | P0.17 |
| 5 SCL | 2 (SCK) | P0.20 |
| 4 VDDHI | 3 (VCC) | 3.3 V |
| 3 GND | 4 (GND) | GND |
| 1 RDY | 5 (CS) | P0.06 |

### Tuning

All in `[[split.peripheral.input_device.iqs5xx]]` in `config/keyboard.toml`:

- Pointer direction: `proc_swap_xy`, `proc_invert_x`, `proc_invert_y`. These follow how
  the pad is mounted; the swipes turn with them.
- Pointer speed at the pad: `speed` (percent of the chip's full resolution). The pointer
  feel above is tabulated for 70; change it and the table needs making again.
- Scroll direction and speed: `scroll_invert`, `scroll_divisor` (higher = slower).
- Zoom: `zoom`, `zoom_divisor` (higher = more finger travel per step).
- Each gesture has its own switch: `tap`, `two_finger_tap`, `scroll`, `drag`, `zoom`,
  `press_and_hold`, `swipes`.
- If the pad is not found at all: the firmware uses the controller's internal pull-ups
  on SDA and SCL (about 13 kΩ). They are enough on the first build; if yours is not, add a
  4.7 kΩ resistor from each line to VCC.

Which half to flash after a change: the pointer's direction, speed keys and feel are
applied by the **left** half; the pad's own settings (`speed`, the gestures, scroll) by
the **right**.

## The screen and sleep

The left half has a small screen:

![The left half's screen in four states](docs/oled.png)

| Where | What |
|---|---|
| Top left | The layer in use |
| Top right | The links to your computer: `USB` when one is plugged in, and `BT` with the profile number (1–4). **The one in the filled box is where your typing is going.** `BT2` alone = connected; `BT2..` = paired, looking for its computer; `BT2?` = nothing paired on this profile, open for pairing. Esc + N chooses between the two. If the one you chose cannot be used (Bluetooth chosen but its computer is not connected), typing stays on the other and your choice is shown as an **outline**; it takes over as soon as it connects |
| Bottom left | The modifiers held right now, as their Mac symbols (⌘ ⌥ ⌃ ⇧), and a boxed **A** while Caps Lock is on. On the MOUSE layer with no modifier held: the pointer's speed (`PTR 100%`), or `SNIPE` while the sniper key is held |
| Bottom right | Both batteries, left then right, with a bar under each. A bolt replaces the letter while that half is plugged in and charging; `--` means the right half is not linked |

The screen runs at its dimmest setting. To change it, set `OLED_BRIGHTNESS` (0 dimmest to 4
brightest) in `src/status.rs` and reflash the left half; pairings are kept.

After **ten minutes** without a key or a pointer move the keyboard sleeps and the screen
is switched off. **Press any key on either half, or touch the trackpad, to wake it.** The
trackpad stays powered through sleep so that it can; its chip idles in a low-power mode,
which costs the right half's cell a little standby time (not measured).

Each half takes a 3.7 V lithium-polymer cell, switched by the slide switch on the board
and charged through that half's USB port. The percentage on the screen is an estimate
from the cell's voltage, right to within about five to ten points.

## Changing the keymap with Vial

The keymap can be edited live, no reflashing, with [Vial](https://get.vial.today)
(desktop app) or [vial.rocks](https://vial.rocks) in Chrome.

1. Connect the **left half by USB**. If it is also connected over Bluetooth, Vial may
   pick the Bluetooth entry and fail: disconnect it in the computer's Bluetooth menu
   first, or choose the other "Parix 42" in Vial's device list.
2. Open Vial. When it asks you to unlock, **hold both left thumb keys** (Space and Tab, the two inner ones)
   until it continues.
3. Change keys, layers, combos; every change is saved on the keyboard at once.

Vial keeps its changes in the keyboard's memory. A firmware update that changes the
keymap file resets them (the update says so); plain firmware updates keep them.

## Updating the firmware

The latest firmware built from this repository is at
**[Releases → latest](../../releases/tag/latest)**:

| File | Goes on |
|---|---|
| `parix42-rmk-central.uf2` | the **left** half |
| `parix42-rmk-peripheral.uf2` | the **right** half |
| `parix42-rmk-reset.uf2` | either half, only to wipe its memory (see below) |

To flash a half:

1. Connect it by USB.
2. Press the reset button **twice quickly**. A drive called `NICENANO` appears on the
   computer.
3. Copy the `.uf2` file for that half onto the drive. The drive disappears and the half
   restarts with the new firmware within a few seconds. (If the computer complains that
   the copy failed at the very end, that is normal; the half had already restarted.)

Update both halves from the same release; they must match.

**Coming from ZMK or the Corne RMK build on the same boards:** flash
`parix42-rmk-reset.uf2` on each half first, then the normal firmware, and forget the old
keyboard on your computers.

**Memory wipe.** When the keymap file (`config/keyboard.toml`) changes between releases,
the first start of the new firmware clears the keyboard's stored settings: Bluetooth
pairings, Vial edits, the selected profile. Forget "Parix 42" on your computers and pair
again.

## If something goes wrong

**The computer shows "Parix 42" but typing does nothing, or it keeps connecting and
disconnecting.** The computer still holds an old pairing. Forget the device in the
Bluetooth settings and pair again.

**Keys from one half don't type.** The halves have lost each other. Switch both off at
the slide switch, wait a few seconds, switch the left on first, then the right.

**A half won't take a firmware file / the `NICENANO` drive never appears.** Try the
double-tap on the reset button again (two presses within half a second); try another
cable or USB port. The bootloader is independent of the firmware, so a failed flash never
"bricks" the half: double-tap again and copy the file again.

**Vial won't connect.** Use USB, not Bluetooth, and unlock with both left thumb keys
(see [Vial](#changing-the-keymap-with-vial)).

**Start over.** Flash `parix42-rmk-reset.uf2` on a half: it wipes that half's stored
memory (pairings, Vial edits), blinks the module's blue LED slowly when done, and waits.
Then flash the normal firmware for that half again.

## Building from source

```sh
rustup target add thumbv7em-none-eabihf
cargo install cargo-make
cargo make uf2            # build/parix42-rmk-{central,peripheral,reset}.uf2
cargo make keymap         # docs/keymap.svg (needs: pip install keymap-drawer==0.23.0)
```

Rust 1.96.1 is pinned in `rust-toolchain.toml` (the vendored RMK does not build on newer
compilers). GitHub Actions builds every push, attaches the three `.uf2` files to the
run, refreshes the `latest` release on pushes to `main`, and redraws `docs/keymap.svg`
and commits it back whenever the keymap changed.

Where things are:

| Path | What |
|---|---|
| `config/keyboard.toml` | The keymap and the whole hardware description: pins, layers, combos, tap-hold timing, Bluetooth, trackpad, storage. Read at compile time. Changing it wipes the keyboard's stored settings at the next start. |
| `config/vial.json` | The layout as Vial draws it |
| `config/layout.json` | The keys where they are on the PCB (positions and angles from its KiCad file); `docs/keymap.svg` is drawn on it |
| `src/central.rs`, `src/peripheral.rs` | The two binaries, one per half |
| `src/rail.rs` | Switches the supply to the screen and the trackpad off while the keyboard sleeps |
| `src/status.rs`, `src/status_view.rs` | The left half's screen |
| `src/reset.rs` | The memory-wipe image |
| `vendor/rmk`, `vendor/nrf-mpsl` | RMK and Nordic's MPSL bindings, with this keyboard's changes; each `*PATCH*.md` there says what was changed and why |
| `scripts/` | Flashing helpers for macOS, the keymap renderer, passive Mac-side monitors |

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

Matrix 4 rows × 12 columns, COL2ROW; row 3 is the thumb row (three keys a side).
Left half = central, right half = peripheral; the halves find each other by fixed
Bluetooth addresses set in `keyboard.toml`.

**Going back to ZMK or another firmware:** RMK uses Nordic's newer Bluetooth controller
instead of the SoftDevice, so before flashing a SoftDevice-based firmware (ZMK) you must
first re-flash the
[nice!nano bootloader](https://nicekeyboards.com/docs/nice-nano/troubleshooting#my-nicenano-seems-to-be-acting-up-and-i-want-to-re-flash-the-bootloader).

## Licence

This firmware is MIT OR Apache-2.0, like RMK. Vendored code keeps its own licences
(see `vendor/*/LICENSE-*`).
