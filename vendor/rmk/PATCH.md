# Vendored RMK

Upstream: https://github.com/rmk-rs/rmk at the commit in `UPSTREAM_REV`
(`775a767`, 2026-10-06; rmk 0.9.0 plus the unreleased 0.10 changes). The
crates `rmk`, `rmk-macro`, `rmk-config` and `rmk-types` are copied here and
used as path dependencies. Every change against upstream is listed below and
marked `PARIX PATCH` in the source where it is a change rather than an
addition. Regenerate the list with

    diff -rq <upstream>/rmk/src vendor/rmk/rmk/src   (and the other three crates)

## Display bus cannot stall the keys

`rmk/src/display/mod.rs`, `rmk-macro/src/codegen/display.rs`.

The nRF I2C driver has no timeout and the display task subscribes to key
events. With no display module fitted (the module carries the pull-ups) or a
wedged bus, a transfer never ends, the key queue fills and the matrix stops
publishing. Internal pull-ups on SDA and SCL; `init` and `flush` run under a
250 ms timeout; after a timeout the panel is left alone for 5 s. Proven on
hardware on the first base (keys froze after eight presses without it).

## Fixed Bluetooth addresses from keyboard.toml on nRF

`rmk-macro/src/codegen/chip/chip_init.rs`, `rmk-macro/src/codegen/split/central.rs`,
`rmk/src/split/ble/central.rs`.

Upstream derives every nRF address from FICR and ignores `ble_addr`. Here a
configured address wins, for both halves, and the central seeds its
peripheral slot from the right half's configured address: it never has to
scan for "any RMK peripheral with id 0" (which could be another keyboard),
and a connect timeout falls back to the configured address instead of
clearing the slot.

## A key on the right half wakes the right half

`rmk/src/split/ble/peripheral.rs`.

The central tells the peripheral to sleep and only the central can tell it to
wake. If the central was switched off while the peripheral slept, its lights
and display stayed dark through every key press until a central reconnected.
A local key press now clears the peripheral's own sleep state.

## Cirque Pinnacle trackpad, wheel axis, automatic mouse layer

`rmk/src/input_device/pinnacle.rs` (new), `rmk-macro/src/codegen/input_device/pinnacle.rs`
(new), `rmk-config/src/lib.rs`, `rmk-config/src/resolved/{hardware.rs,build_constants.rs}`,
`rmk-macro/src/codegen/{chip/bind_interrupt.rs,input_device/mod.rs,split/peripheral.rs}`,
`rmk/src/input_device/{mod.rs,pointing.rs,pmw3610.rs,pmw33xx.rs}`.

See `PINNACLE_PATCH.md`. The pointing path gains a wheel axis (a driver's
`take_wheel`, accumulated by `PointingDevice`, carried on the event's Z axis
and sent as a wheel report), an automatic layer held for a timeout after any
motion (`auto_layer`, `auto_layer_timeout`), and mouse reports that are
dropped rather than queued when the report channel is full, so a streaming
pointer can never delay a key release.

## Switched VCC rail while asleep

`rmk/src/display/mod.rs`, `rmk/src/input_device/pinnacle.rs`,
`rmk/src/split/ble/central.rs`.

`src/rgb.rs` turns the module's VCC output off (P0.13) while the keyboard
sleeps, which is the only way to stop the LEDs' standby current. The OLED and
the trackpad share that rail: the display draws nothing while asleep and
initialises the panel again on waking; the Pinnacle driver parks chip select
low for the sleep and reconfigures the pad on waking. The split link's
peripheral latency while asleep is 25 (0.5 s) instead of 200 (4 s) so the
right half hears the wake-up promptly.

## The split link does not wake the keyboard

`rmk/src/split/driver.rs`, `rmk/src/split/ble/central.rs`.

The central sends the peripheral its sleep state when the link comes up, with
the connection status and the light settings; upstream sends it only on a
transition, and a peripheral that starts advertising wakes itself, so a link
that dropped while the keyboard slept left the right half lit until the next
sleep. And a link coming up while awake is no longer reported as activity
(upstream does so for service discovery): it restarted the idle timeout and
relit the lights, and a bouncing link kept the keyboard awake for good.

## Only the user wakes the keyboard

`rmk/src/ble/mod.rs`.

As on ZMK, only a key or the trackpad counts as activity for the sleep
manager. Upstream also counts the host re-subscribing to notifications (its
way of waking with macOS, which sends no HID exit-suspend) and an HID
exit-suspend itself; macOS's maintenance wakes every quarter hour then relit
the lights and restarted the idle timeout. The host's HID suspend still puts
the keyboard to sleep at once. Keys are processed while asleep, so nothing is
lost by waiting for one.

## A dropped host link is not advertised to until a key

`rmk/src/ble/mod.rs`.

When the host ends an established (encrypted) connection (a Mac does so when
it sleeps), the keyboard waits for a key press or a pointer move before
advertising again; a connection that failed, as a host with a stale bond makes
until it forgets the keyboard, is advertised to again at once as upstream does;
upstream advertises at once for five minutes. A sleeping Mac wakes to
reconnect a bonded keyboard it sees advertising, so with upstream's behaviour
it bounced in and out of sleep every 50 s all evening. Boot, a profile switch
and the advertising timeout are unchanged.

## The screen is told the real output

`rmk/src/display/mod.rs`.

`RenderContext` gains `active_output` (the transport reports are going out
on, from `ConnectionStatus::decide_active`) and `usb_connected`. Upstream
passes only the Bluetooth status, and "Bluetooth connected" is not "typing
goes over Bluetooth" when a USB cable is in as well.

## Panel brightness

`rmk/src/display/mod.rs`, `rmk/src/display/drivers/ssd1306.rs`.

`rmk/src/keyboard.rs` (`process_user`).

`rmk::display::set_display_brightness(0..=4)`; the SSD1306 driver applies it
on every init, and the display processor sends it again (`DisplayDriver::
apply_brightness`, a no-op for other panels) whenever the level differs from
the one the panel last got. Upstream has no brightness setting.

`User10` and `User11` step the level down and up on the press and save it in
user-data slot 0 (`storage::store_user_data`); the display processor reads the
slot back before its first init. Until the keys are used, the level is the
constant in `src/status.rs`.

## Key-light settings

`rmk/src/key_light.rs` (new), `rmk/src/event/state.rs` (`LightEvent`),
`rmk/src/keyboard.rs` (`process_user`, `run`), `rmk/src/split/mod.rs`,
`driver.rs`, `peripheral.rs` (`SplitMessage::Light`), `rmk-config`
(`[event.light]` in `event_default.toml`, `lib.rs`, `build_constants.rs`).

The LEDs are driven by the board's own processor (`src/rgb.rs`); RMK's part
is the settings. `User12` toggles the base layer's light, `User13` / `User14`
step the brightness, `User15` steps the base colour. The central keeps the
packed byte in user-data slot 1, reads it back when the keyboard task starts,
publishes every change as `LightEvent`, and the split driver sends it to the
peripheral at connection and on each change; the peripheral republishes it.
`rmk/src/ble/sleep.rs`: the sleep manager raises the settings' `idle` bit
after `LIGHTS_IDLE_SECS` (60) without activity and clears it on the next, so
the lights go dark long before the keyboard sleeps and a touch on the
trackpad, which sleep leaves without power, still brings them back. The bit
travels with the settings (16 bits on the wire) and is not stored.

Not to be confused with upstream's `rmk/src/light.rs`, which is the lock-LED
indicator code.

## Battery level

`rmk/src/input_device/battery.rs`.

The level is read along a lithium-polymer discharge curve instead of a
straight line from 3.56 V to 4.18 V (which over-reads below a third and then
falls off a cliff, and under-reads by five to eight points above half), from
a voltage smoothed over about sixteen samples, since the lights sag the rail
while lit. It keeps updating while charging, where upstream froze it, and the
charge state comes from the chip's VBUS detector, so no charge-state pin is
needed: on USB power a half reports itself as charging.

`rmk/src/ble/battery_service.rs`: a peripheral's level is not notified to the
host while the keyboard is asleep or idle; the newest value is sent at the
next activity. Upstream guards the central's own level this way but not the
peripherals'. Seen 2026-10-09: the right half's level wobbled a point per
30 s sample, each notification woke the sleeping Mac (pmset: "HID Activity"
on the same :23/:53 beat as the battery updates in the Bluetooth log), and
the Mac's wake-up woke the keyboard. `battery.rs` also reports a new level
only after a move of two points, which stops the wobble at its source.

## Azoteq IQS5xx (TPS43) trackpad: gestures, mouse layer, pull-ups (Parix 42)

`rmk/src/input_device/iqs5xx.rs`, `rmk-macro/src/codegen/input_device/iqs5xx.rs`,
`rmk-config/src/lib.rs` (`Iqs5xxConfig`). Added 2026-12-08 for the Parix 42;
run on a TPS43 on 2026-12-09: pointer, both taps, scroll, mouse layer and
sleep/wake work.

Upstream's driver reports cursor movement only and leaves the chip's gesture
detection off. Here:

- `tap`, `two_finger_tap`, `scroll` switch on the chip's single tap, two-finger
  tap and scroll gestures (registers 0x06B7 / 0x06B8). A tap is sent as a
  button mask on `Axis::Button` (the Pinnacle patch's mechanism), left for one
  finger, right for two. During a scroll the chip's relative Y is the scroll
  travel; it is divided by `scroll_divisor` into wheel ticks on the Z axis
  (`scroll_invert` turns it round). Movement with more than one finger down
  that is not a scroll is dropped. All off by default, which is upstream's
  behaviour.
- `auto_layer`, `auto_layer_timeout_ms`: passed to the pointing processor as
  for the Pinnacle. (The processor's config struct had gained those fields,
  and upstream's IQS5xx expansion no longer filled it.)
- The nRF's internal pull-ups on SDA and SCL: the TPS43 has none in its
  datasheet and the display header has none on the board.
- RDY is read with a pull-down, so it is low, not floating, while the pad's
  supply is off (keyboard asleep, `src/rail.rs`) or no pad is fitted. The
  driver then simply waits; when the supply returns the chip reports its
  reset and the driver configures it again, as upstream does.
- The I2C buffer's static has its own name. Upstream names it like the bus
  variable, which does not compile on nRF (E0530: a `let` cannot shadow a
  static), so upstream's IQS5xx support cannot have been built for nRF at
  this revision.

## Parix 52 parts left in, unused on the Parix 42

The key-light settings (`key_light.rs`, `User12`-`User15`, `LightEvent`) and
the Pinnacle driver are untouched. The Parix 42 has no LEDs and no processor
subscribes to the light events; `src/rail.rs` does the supply switching that
`src/rgb.rs` does on the Parix 52.

## Dropped since the first base (b982049)

Upstream now carries its own version of: the PHY/connection-parameter retry
loops that sleep and give up, rebooting on a BLE runner error, a modifiers-
only `WM(No, ...)` key held as a modifier (upstream registers it like a
modifier action), the stranded tap-hold key (the tap-hold engine was
rewritten), the per-page erase counter in nrf-mpsl. The whitelist-advertising
patch (profile stealing between two bonded hosts) is not carried over; the
keyboard is used with one computer at a time. The storage capacity check and
the bootloader-jump watchdog guard are gone with the Bootloader key.

## Pointer speed keys, sniper, drag, and the Mac's trackpad curve (Parix 42, 2026-12-11)

`rmk/src/input_device/pointing.rs`, `rmk/src/input_device/iqs5xx.rs`, `rmk/src/keyboard.rs`.
User12 / User13 step the pointer speed (saved, slot 2), User14 is the sniper while held,
The pointer's acceleration is the Mac's own trackpad curve, the only one. The pad's
tap-then-hold drag is a state machine in the IQS5xx driver; the processor holds the button.

`MAC_GAIN` in pointing.rs is generated (the why is in the comment above it). `MEAS` is
what `scripts/ptrcal.swift` recorded for the User15 sweep, points per report by counts per
report:

```python
import math
def curve(gL, gP, gC, x0, x1):
    def f(x):
        if x <= x0: return gL*x + (gP*x)**2 + (gC*x)**3
        y0 = gL*x0 + (gP*x0)**2 + (gC*x0)**3
        m0 = gL + 2*gP*gP*x0 + 3*gC**3*x0*x0
        if x <= x1: return y0 + m0*(x - x0)
        y1 = y0 + m0*(x1 - x0); a = 2*y1*m0; b = y1*y1 - a*x1
        return math.sqrt(a*x + b)
    return f
T = curve(0.96, 0.83, 0.12, 7.1, 18.0)   # built-in trackpad, HIDAccelCurves index 0.6875
MEAS = [(0, 0.0),
        (1, 0.203),
        (2, 0.407),
        (3, 0.895),
        (4, 1.895),
        (5, 2.898),
        (6, 3.898),
        (8, 5.902),
        (10, 7.902),
        (12, 9.907),
        (14, 11.91),
        (16, 13.91),
        (20, 17.913),
        (24, 21.922),
        (28, 29.23),
        (32, 39.027),
        (40, 58.622),
        (48, 78.215),
        (56, 97.808),
        (64, 117.402),
        (80, 144.2)]
def inv(y):
    for (c0, g0), (c1, g1) in zip(MEAS, MEAS[1:]):
        if y <= g1: return c0 + (c1 - c0)*(y - g0)/(g1 - g0)
    (c0, g0), (c1, g1) = MEAS[-2], MEAS[-1]
    return c1 + (y - g1)*(c1 - c0)/(g1 - g0)
CPI, DT = 818.0, 0.009                   # pad counts/inch, seconds per report
for k in (40, 55, 70, 85, 100, 125, 150, 175, 200):
    print([round(inv(96*DT*k/100*T(max(s, 1)/(CPI*DT))) / max(s, 1) * 1024) for s in range(160)])
```

## Trackpad and Vial fixes (Parix 42, 2026-12-14 to 2026-12-18)

`rmk/src/input_device/iqs5xx.rs`, `rmk/src/input_device/pointing.rs`, `rmk/src/channel.rs`,
`rmk/src/ble/mod.rs`. Each has its reason in a `PARIX PATCH` comment where it is.

- One two-finger gesture a touch (`TwoFinger`), no tap as two fingers leave
  (`TAP_AFTER_TWO`), zoom only after `ZOOM_START` counts. `GESTURE_DEBUG` (off) and its
  handler in pointing.rs are a temporary readout and can go.
- `press_and_hold` is now the left button held while the finger stays, as QMK's
  `azoteq_iqs5xx.c` has it; it was a right click. `drag` (tap-then-hold) is kept, off.
- `STUCK_TOUCH`: a touch silent for 4 s (12 s until 2026-12-21: too long to wait out) has the IC reseeded (System Control 0 bit 3).
- LP1 / LP2 report rates written (40 / 80 ms); they were the module's stored values.
- Pointer travel is carried, not queued, while a report waits for the host
  (`PointingProcessor::carry`, `channel::report_queue_busy`).
- `HOST_TALKING`: peripheral latency 0 on the host link while Vial writes, 30 again 15 s
  after. Vial's requests took ~420 ms each to arrive; ~30 ms now (measured from a Mac).
  Vial 0.7.3's desktop app still fails over Bluetooth on macOS: its bundled hidapi
  0.10.1 has every write refused. Not a firmware matter as far as is known.
- Known, not fixed: a dynamic-keymap buffer read (0x12) asking for more than 28 bytes
  makes the keyboard drop the link (seen from a test script; Vial does not send one).

## The screen on the peripheral, the pad on the central (Parix 42, 2026-12-18)

`rmk/src/panel.rs` (new), `SplitMessage::Panel`, `event::PanelEvent`, and calls to
`panel::changed()` in battery.rs, pointing.rs and display/mod.rs. The halves swapped
roles so that the trackpad is read on the half that talks to the host; panel.rs carries
to the peripheral's status screen what only the central knows (its battery, the pointer
speed, the sniper, the screen brightness). Also: split interval 12.5 ms (was 7.5) and a
host interval request of 11.25 ms, both for the pointer over Bluetooth; the reasons are
in the comments in `split/ble/central.rs` and `ble/mod.rs`.

## A reviewer's fixes (2026-12-20, branch `review-fixes`)

From a review of the Parix 52's firmware (Vijayendra Vasu, 2026-12-20); the same code is
here. **Built, not yet run on a board.** Each has its reason in a `PARIX PATCH` comment.

- `storage/mod.rs`: the schema hash takes a fixed string (`PARIX_STORAGE_SCHEMA`), not
  `RMK_COMMIT`. CI's shallow checkout gave every release a new commit there, and each
  release erased the pairings and the Vial edits. **Raise the number in that string when
  a change here alters what is stored.** The first build with this still wipes once.
- `ble/adv.rs`: a host is advertised to every 30 ms for the first 30 s of an advertising
  session, then every 200 ms.
- `ble/mod.rs`, `rmk-config` (`ble_wait_for_key_after_host_drop`, default true),
  `rmk-types/build.rs`: the wait for a key after the host drops the link can be switched
  off in keyboard.toml.
- `split/ble/central.rs`: awake latency 3 (was 18); no-host sleep 100 ms x 4 (was
  200 ms x 20).
- keyboard.toml: `debounce_time = 5`. `.cargo/config.toml`: `DEFMT_LOG = "info"`.
