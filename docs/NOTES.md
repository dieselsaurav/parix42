# Development notes

Working notes for the Parix 42 firmware. The manual is the [README](../README.md).

## What has been tried on the hardware (18 December 2026)

| | |
|---|---|
| **Tried** | Typing from both halves, Bluetooth and USB, the screen; on the trackpad: pointer, tap, two-finger tap, vertical and sideways scroll, pinch to zoom, the MOUSE layer, speed keys, sniper, waking by touch |
| **Built, not yet confirmed** | Hold-then-move drag, recovery from a stuck touch, what the left screen shows of the right half, swipes |
| **Tuned to one setup** | The pointer's feel matches one MacBook over USB |

## The right half is the central

Until 18 December 2026 the left half was the central. Over Bluetooth the pointer then
lagged: every reading of the pad crossed the link between the halves before it went to
the host, and the two links share the central's one radio. Now the half with the pad is
the central (as ZMK boards with a trackball do it), the link between the halves runs at
12.5 ms, and the screen is on the peripheral; `vendor/rmk/rmk/src/panel.rs` carries to it
what only the central knows.

Measured over Bluetooth to a Mac, 15 seconds of steady movement, with
a small IOHIDManager recorder:

| | Left as central | Right as central |
|---|---|---|
| Reports | 1,547 | 1,640 |
| Arriving 20 ms or more after the one before | 92 | 20 |
| Worst gap | 74 ms | 46 ms |
| Usual gap | 15 ms | 15 ms |

The firmware asks the host for an 11.25 ms interval; this Mac kept 15 ms.

## Pointer feel

The pointer is made to move as it does under a MacBook's own trackpad, without changing
any setting on the Mac.

macOS treats the keyboard as a mouse and applies its mouse acceleration to it. The
firmware sends the movement that this acceleration turns into the trackpad's response.
Both halves of that were taken from one Mac:

| | Where it comes from |
|---|---|
| **The trackpad's curve** | Read from that Mac's hardware registry |
| **What macOS does with this keyboard's movement** | Measured: the firmware sends bursts of known size and `scripts/ptrcal.swift` records how far the pointer goes |

It is tuned to that Mac, over USB, at the Mouse and Trackpad tracking speeds it had. On
another Mac, over Bluetooth, or after changing either tracking speed, it will be close
but not matched. The speed keys change the speed without changing the feel.

To measure again:

1. With Vial, put the "Ptr cal" key on a layer.
2. Run `swift scripts/ptrcal.swift`.
3. Press the key and keep your hands off every pointing device for half a minute.
4. Put the numbers into the script in `vendor/rmk/PATCH.md` and rebuild.

## Drag

Drag works as in QMK's driver for this chip (`press_and_hold`). The earlier tap-then-hold
drag (`drag = true`) is still in the firmware but switched off: moving the pointer was
being taken for it.

## Vial over Bluetooth

vial.rocks in Chrome works over Bluetooth (tried 21 December 2026); a request takes about
30 ms. The Vial desktop app (0.7.3, with an old hidapi) fails to write to the device over
Bluetooth on macOS; 0.7.5 has not been tried. Use USB with the desktop app.
