//! Azoteq IQS5xx trackpad controller driver.
//!
//! This IC is commonly used in keyboards via Azoteq's TPS43 and TPS65 modules.
//!
//! # Communication
//!
//! ```text
//!
//! RDY    | low     | high    | low     | high    |
//! mode   | scan    | I2C     | scan    | I2C     |
//!                  |<-- report rate -->|
//! ```
//!
//! The device operates in cycles. It drives the `RDY` pin high to indicate
//! (§8.1) that scanning/processing is complete and an I2C communication window
//! is open. The window lasts until RMK sends an "end session" command (§8.7)
//! or the I2C timeout is hit (§8.6). The device then restarts scanning/processing
//! to prepare for the next window. It attempts to open a window once every
//! "report rate" (more accurately, report *interval*, as it's measured in
//! milliseconds; §4.1), setting the `RR_MISSED` bit if it's not able to keep up.
//!
//! If RMK requests "event mode", the I2C communication window is skipped
//! entirely when there's no event of interest.
//!
//! RMK can force a communication window to open; the device "clock stretches"
//! until it is able to respond.
//!
//! Report intervals vary based on configuration and mode (active and four
//! successively deeper idle states).
//!
//! In the best case, IQS550 reports are at a rate of ~100 Hz / interval of ~10
//! ms. Notably, this is long enough that (unlike with trackball controllers
//! supported by RMK) it's not necessary to aggregate several reports into one
//! USB HID mouse report. In fact the opposite may be preferred: spreading one
//! report across several USB HID reports for smooth scrolling.
//!
//! # `RDY` vs polling
//!
//! This driver supports usage with or without a `RDY` (ready/motion) pin.
//! Routing such a pin (even by hand-soldering a wire onto an existing PCB) is
//! recommended, particularly if the I2C bus is shared with another device. As
//! mentioned above, sending an I2C command outside a communication window will
//! cause it to respond by I2C clock-stretching, essentially freezing the bus
//! for all devices until it is ready. If RMK communicates promptly after `RDY`
//! goes high, this is unlikely to happen. When RMK just guesses when to
//! communicate based on timing, it's far more likely. It's possible to minimize
//! chances of a stall by making the report interval relatively consistent, but
//! this requires compromises:
//!
//! 1. requesting a conservative report rate: experimentally, even though the
//!    IQS550 advertises "typical report rate: 100 Hz (with single touch /
//!    all channels active)", it will miss targets shorter than ~14 ms (~70 Hz)
//!    during longer touch events.
//! 2. perhaps giving extra time beyond the requested cycle time before polling,
//!    lowering the duty cycle, and raising the communication window timeout to
//!    compensate.
//! 3. preventing transition to idle modes or setting their cycle times to match
//!    the active mode.
//! 4. disabling event mode.
//! 5. disabling auto-tuning during operation (re-ATI).
//!
//! # Reported data
//!
//! The IC exposes (§5.2, §6):
//!
//! * single-finger relative cursor movement (§5.2.2)
//! * per-finger absolute position, pressure, and area (§5.2.3-§5.2.5)
//! * detected gestures (§6): single/two-finger tap, press-and-hold, swipes,
//!   scroll, zoom/pinch
//! * raw per-channel count/delta data (§8.10.6)
//!
//! This driver currently requests only the 10-byte motion block at 0x000C
//! (previous cycle time, gesture events, system info, number of fingers,
//! relative XY) and publishes relative XY as cursor movement. Gestures are
//! left disabled on the IC; absolute finger data and raw channel data are
//! not read.
//!
//! # Configuration
//!
//! The Azoteq driver supports a variety of configuration, including parameters of
//! the physical touchpad and configuration of gesture recognition.
//!
//! * Some of these can be configured persistently shortly after resetting the
//!   device via the `NRST` pin. This driver does not support that mechanism.
//! * All can be configured at runtime. Currently this driver hardcodes a few of these.
//!
//! # References
//!
//! * [datasheet](https://www.azoteq.com/images/stories/pdf/iqs5xx-b000_trackpad_datasheet.pdf).
//!   Section markers (§) in comments refer to the datasheet unless otherwise noted.

use embassy_time::{Duration, Instant, Timer};
use embedded_hal::i2c::Operation;
use embedded_hal_async::digital::Wait;
use embedded_hal_async::i2c::I2c;
use rmk_macro::input_device;

use crate::event::{AxisEvent, PointingEvent};
use crate::fmt::Debug;

const I2C_ADDR: u8 = 0x74; // default I2C bus address according to §8.2.

const END_SESSION: [u8; 2] = [0xEE, 0xEE]; // §8.7. Address + dummy data byte; a zero-data write doesn't actually trigger end-of-comms.

#[input_device(publish = PointingEvent)]
pub struct Iqs5xx<I, RDY>
where
    I: I2c,
    I::Error: Debug,
    RDY: Wait,
{
    /// The RMK pointing device id of this device (*not* the I2C bus address).
    pointing_device_id: u8,

    i2c: I,

    window_detection: WindowDetection<RDY>,

    initialized: bool,

    /// PARIX PATCH: tap and scroll gestures, off unless asked for.
    settings: Iqs5xxSettings,
    /// Scroll travel not yet turned into a wheel tick, in pad counts.
    scroll_acc: i32,
    /// PARIX PATCH: where a tap-then-hold drag stands.
    drag: DragState,
    /// PARIX PATCH: since when a touch has been on the pad without moving
    /// (see `STUCK_TOUCH`).
    still_since: Option<Instant>,
    /// Sideways scroll travel not yet turned into a pan tick.
    pan_acc: i32,
    /// Pinch travel not yet turned into a zoom step.
    zoom_acc: i32,
    /// This touch's press-and-hold has been reported.
    hold_seen: bool,
    /// Which way the pinch last went (+1 apart, -1 together).
    zoom_dir: i32,
    /// GESTURE_DEBUG: the flags last sent.
    dbg_last: i16,
    /// What this two-finger touch has turned out to be.
    two: TwoFinger,
    /// When two fingers were last down.
    last_two: Instant,
}

/// PARIX PATCH (2026-12-14): one two-finger touch is ONE thing. Read off the
/// pad with GESTURE_DEBUG: the IC flags a zoom in the middle of an ordinary
/// two-finger scroll (the fingers' spacing wanders) and a scroll in the
/// middle of a pinch, and a single tap as the second finger of either lifts
/// a moment after the first. So: the first of scroll and zoom to get
/// properly going owns the touch until both fingers are off -- a scroll
/// with its first tick, a zoom only after `ZOOM_START` counts of it, more
/// than a wandering scroll gives -- and a tap within `TAP_AFTER_TWO` of two
/// fingers being down is not a click.
#[derive(Clone, Copy, Debug, PartialEq)]
enum TwoFinger {
    Undecided,
    Scroll,
    Zoom,
}

const ZOOM_START: i32 = 320;
const TAP_AFTER_TWO: Duration = Duration::from_millis(350);


/// PARIX PATCH (2026-12-11): tap, then touch again and hold = drag, as on a
/// laptop pad and on ZSA's Navigator trackpad. A tap puts the left button
/// DOWN and waits `DRAG_WINDOW`: a finger back on the pad within it keeps the
/// button down for as long as it stays (the drag), and for `DRAG_REGRIP`
/// after it lifts, so the finger can be lifted and set down again mid-drag.
/// With no finger back in time the button comes up: an ordinary click, its
/// release `DRAG_WINDOW` late. A second quick tap instead of a hold is a
/// double click.
#[derive(Clone, Copy, Debug, PartialEq)]
enum DragState {
    Idle,
    /// A tap's button is down; up at this time unless a finger returns.
    TapWait(Instant),
    /// The finger is down again: dragging.
    Dragging,
    /// The finger lifted mid-drag; the button comes up at this time.
    Regrip(Instant),
}

/// PARIX PATCH: a touch that is not one (2026-12-17, Kumar: "when is turn
/// thrm on the trackpad behave wierd cursor did nt move and trigerred zoom,
/// i had to restart both"). The IC measures touch against reference values
/// it takes at power-up and afterwards updates only while nothing touches
/// the pad (IQS5xx-B000 datasheet, 3.4). References taken with something on
/// or near the pad leave it seeing a touch that is not there: it never
/// rests, so it never corrects them, and with that touch counted every real
/// finger is one of two -- no pointer, and scroll or zoom instead. Nothing
/// in the IC times such a touch out. So here: a touch that has reported
/// nothing for `STUCK_TOUCH` has the references taken afresh (RESEED,
/// System Control 0 bit 3). A real finger resting that long loses its touch
/// the same way; lifted, the pad rests and corrects itself.
const STUCK_TOUCH: Duration = Duration::from_secs(12);
const RESEED: [u8; 3] = [0x04, 0x31, 0b0000_1000];

const DRAG_WINDOW: Duration = Duration::from_millis(180);
const DRAG_REGRIP: Duration = Duration::from_millis(300);
/// `Axis::Button` values beside the click mask in the low bits (bit 0 left,
/// bit 1 right: a press and a release): the left button goes down and stays,
/// and comes up. The pointing processor holds it between the two.
pub const BUTTON_DRAG_DOWN: i16 = 0x10;
pub const BUTTON_DRAG_UP: i16 = 0x20;
/// ...and in the high byte of the same value, one of the IC's other gestures
/// (2026-12-11: every gesture the IQS5xx detects, §6, is passed on -- the
/// events' bits are gesture events 0: single tap, press and hold, swipe X-,
/// X+, Y+, Y-; gesture events 1: two-finger tap, scroll, zoom). What each
/// does on the host is the pointing processor's business.
pub const GESTURE_SWIPE_X_NEG: i16 = 1;
pub const GESTURE_SWIPE_X_POS: i16 = 2;
pub const GESTURE_SWIPE_Y_POS: i16 = 3;
pub const GESTURE_SWIPE_Y_NEG: i16 = 4;
pub const GESTURE_ZOOM_IN: i16 = 5;
pub const GESTURE_ZOOM_OUT: i16 = 6;
pub const GESTURE_HOLD: i16 = 7;
/// TEMPORARY (2026-12-14), to see what the IC reports for the gestures that
/// "don't work": whenever the scroll flag, the zoom flag or "two fingers
/// down" changes, a value with this bit and the three as its low bits goes
/// out, and the pointing processor shows them to the host as mouse buttons
/// 6, 7 and 8, which do nothing there. Off = false.
pub const GESTURE_DEBUG: bool = false;
pub const GESTURE_DEBUG_MARK: i16 = 0x4000;

/// PARIX PATCH: what the pad does besides moving the cursor. The IC detects
/// the gestures itself (§6); the driver only switches them on and reads the
/// two gesture bytes it was already being sent. Upstream leaves them all off.
#[derive(Clone, Copy, Debug)]
pub struct Iqs5xxSettings {
    /// A one-finger tap is a left click.
    pub tap: bool,
    /// A two-finger tap is a right click.
    pub two_finger_tap: bool,
    /// Two fingers moving up or down turn the wheel.
    pub scroll: bool,
    /// Pad counts of two-finger travel per wheel tick. The pad runs at about
    /// 48 counts per mm (2048 across 43 mm on a TPS43).
    pub scroll_divisor: u16,
    /// Turn the wheel the other way.
    pub scroll_invert: bool,
    /// Tap, then touch again and hold, drags (needs `tap`).
    pub drag: bool,
    /// Two fingers moving apart or together: zoom in / out, one step for
    /// every `zoom_divisor` counts of it.
    pub zoom: bool,
    pub zoom_divisor: u16,
    /// A finger held still (300 ms): the left button down until it leaves,
    /// so moving on from the hold drags -- as QMK's driver. Not with `drag`.
    pub press_and_hold: bool,
    /// The IC's four one-finger swipes (a quick straight flick): back,
    /// forward, Mission Control, App Expose on the host. A flick is also how
    /// the pointer is thrown across the screen, so these are off unless
    /// asked for.
    pub swipes: bool,
    /// Pointer speed, percent of the pad's full resolution (10..=100): the
    /// IC is told a coarser resolution, so the same finger travel is fewer
    /// counts. The scroll divisor is scaled with it, so scrolling keeps its
    /// feel. (2026-12-11: at full resolution the pointer was too quick.)
    pub speed: u8,
}

impl Default for Iqs5xxSettings {
    fn default() -> Self {
        Self {
            tap: false,
            two_finger_tap: false,
            scroll: false,
            scroll_divisor: 96,
            scroll_invert: false,
            drag: false,
            zoom: false,
            zoom_divisor: 160,
            press_and_hold: false,
            swipes: false,
            speed: 100,
        }
    }
}

/// Manner of detecting a "communication window" between cycles.
pub enum WindowDetection<RDY> {
    /// Wait for a high state of the given GPIO connected to the `RDY` pin.
    Rdy(RDY),

    /// Open a communication window every `interval` (the device clock-stretches
    /// if we arrive mid-cycle).
    Poll { last_end: Instant, interval_ms: u16 },
}

#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[derive(Debug)]
enum Error<I2cError> {
    I2c { tag: &'static str, inner: I2cError },
    InvalidProductInfo([u8; 4]),
    Reset,
}

/// Start communication with the device without waiting for an I2C window.
///
/// As described in §8.8.2, if the device is in lower-power mode, it may
/// initially NAK. The operations should be idempotent for retry.
///
/// Additionally, the device will likely stall the bus via clock stretching.
async fn i2c_force_tx<'a, I: I2c>(
    i2c: &mut I,
    tag: &'static str,
    operations: &mut [Operation<'a>],
) -> Result<(), Error<I::Error>> {
    // There should be at most 1 NAK, but let's give an extra try.
    const MAX_ATTEMPTS: usize = 3;
    let mut attempt = 0;
    while let Err(e) = i2c.transaction(I2C_ADDR, operations).await {
        attempt += 1;
        if attempt == MAX_ATTEMPTS {
            return Err(Error::I2c { tag, inner: e });
        }

        // Datasheet requires 150 µs delay; give a little slack.
        Timer::after(Duration::from_micros(200)).await;
    }
    Ok(())
}

/// Perform operations that are expected to fall within a communication window and thus not require retry.
async fn i2c_tx<'a, I: I2c>(
    i2c: &mut I,
    tag: &'static str,
    operations: &mut [Operation<'a>],
) -> Result<(), Error<I::Error>> {
    i2c.transaction(I2C_ADDR, operations)
        .await
        .map_err(|inner| Error::I2c { tag, inner })
}

impl<I: I2c, RDY> Iqs5xx<I, RDY>
where
    I: I2c,
    I::Error: Debug,
    RDY: Wait,
{
    pub fn new(rmk_id: u8, i2c: I, rdy: Option<RDY>) -> Self {
        Self::with_settings(rmk_id, i2c, rdy, Iqs5xxSettings::default())
    }

    /// PARIX PATCH: as `new`, with tap and scroll gestures.
    pub fn with_settings(rmk_id: u8, i2c: I, rdy: Option<RDY>, settings: Iqs5xxSettings) -> Self {
        Self {
            settings,
            scroll_acc: 0,
            drag: DragState::Idle,
            still_since: None,
            pan_acc: 0,
            zoom_acc: 0,
            hold_seen: false,
            zoom_dir: 0,
            dbg_last: 0,
            two: TwoFinger::Undecided,
            last_two: Instant::MIN,
            i2c,
            window_detection: match rdy {
                None => WindowDetection::Poll {
                    last_end: Instant::now(),
                    interval_ms: 15, // conservative value
                },
                Some(rdy) => WindowDetection::Rdy(rdy),
            },
            initialized: false,
            pointing_device_id: rmk_id,
        }
    }

    /// Initialize the device.
    async fn init(&mut self) -> Result<(), Error<I::Error>> {
        // Force-open a communication window; the device may never become ready otherwise.
        let mut product_info = [0u8; 4]; // §7.9.1.
        i2c_force_tx(
            &mut self.i2c,
            "read_product_info",
            &mut [Operation::Write(&[0, 0]), Operation::Read(&mut product_info)],
        )
        .await?;
        let ic = match product_info {
            [0, 40, 0, 15] => "IQS550",
            [0, 58, 0, 15] => "IQS572",
            [0, 52, 0, 15] => "IQS525",
            _ => {
                return Err(Error::InvalidProductInfo(product_info));
            }
        };

        let mut channels = [0u8; 2]; // §5.1.1: 0x063D Total Rx, 0x063E Total Tx
        i2c_tx(
            &mut self.i2c,
            "read_channels",
            &mut [Operation::Write(&[0x06, 0x3D]), Operation::Read(&mut channels)],
        )
        .await?;
        // §8.10.20: with SWITCH_XY_AXIS=0 (as set in `xy_config` below), Rx drives
        // output X and Tx drives output Y. §5.1.1: max useful resolution per axis
        // is (channels - 1) * 256.
        let x_resolution = u16::from(channels[0].saturating_sub(1)) * 256;
        let y_resolution = u16::from(channels[1].saturating_sub(1)) * 256;
        // PARIX PATCH: pointer speed, as a share of that resolution.
        let pct = u32::from(self.settings.speed.clamp(10, 100));
        let x_resolution = (u32::from(x_resolution) * pct / 100) as u16;
        let y_resolution = (u32::from(y_resolution) * pct / 100) as u16;

        let (system_config_0, system_config_1, i2c_timeout_ms, active_interval_ms) = match &mut self.window_detection {
            WindowDetection::Rdy(_) => (0b01100100, 0b00001111, 30, 9),
            WindowDetection::Poll { interval_ms, .. } => (0b11100100, 0, 100, *interval_ms),
        };
        // I2C timeout register at 0x058A; §8.6.
        let i2c_timeout = [0x05, 0x8A, i2c_timeout_ms];
        #[rustfmt::skip]
        let config = [
            0x05, 0x8E, // System Config 0 at 0x058E; §8.10.9
            system_config_0,
            system_config_1, // System Config 1 at 0x058F; §8.10.10
        ];
        // Report rate registers at 0x057A..0x0583; §4.1. Active and idle-touch
        // get the same value so a stationary finger keeps the cadence we asked
        // for (the device drops to idle-touch on a held finger; in poll mode a
        // mismatched idle-touch rate would misalign our polling clock). Idle
        // mode cycle time is pinned at 25 ms so the device doesn't stretch out
        // cycles between touches. LP1/LP2 are left at NV defaults.
        #[rustfmt::skip]
        let report_rates = [
            0x05, 0x7A, // address: 0x057A
            (active_interval_ms >> 8) as u8, active_interval_ms as u8, // active mode
            (active_interval_ms >> 8) as u8, active_interval_ms as u8, // idle-touch mode
            0, 25, // idle mode (ms)
            // PARIX PATCH (2026-12-18): LP1 and LP2 too, at 0x0580..0x0583.
            // They were left at the module's stored values, which are not
            // published (its datasheet measures current with LP2 "set to
            // 160ms"): the pad rests in these modes after some seconds
            // untouched, and the first touch is not seen until the next
            // cycle -- the pointer starting late. 40 and 80 ms.
            0, 40, // LP1 mode (ms)
            0, 80, // LP2 mode (ms)
        ];
        const ACK_RESET: [u8; 3] = [
            0x04,
            0x31,        // System Control 0 at 0x0431; §8.10.7
            0b1000_0000, // ACK_RESET bit
        ];
        #[rustfmt::skip]
        const XY_CONFIG: [u8; 3] = [
            0x06, 0x69, // XY Config 0 at 0x0669; §8.10.20
            0b0001,     // FLIP_X | !SWITCH_XY_AXIS (Rx→X, Tx→Y; see resolution above)
        ];
        #[rustfmt::skip]
        let gestures = [
            0x06, 0xB7, // Single-/Multi-finger Gestures at 0x06B7/0x06B8; §8.10.21-§8.10.22
            // PARIX PATCH: single-finger bit 0 = single tap; multi-finger
            // bit 0 = two-finger tap, bit 1 = scroll (§8.10.21-§8.10.22).
            // ...bit 1 = press and hold, bits 2..5 = the four swipes; multi-
            // finger bit 2 = zoom.
            self.settings.tap as u8
                | (self.settings.press_and_hold as u8) << 1
                | if self.settings.swipes { 0b11_1100 } else { 0 },
            self.settings.two_finger_tap as u8
                | (self.settings.scroll as u8) << 1
                | (self.settings.zoom as u8) << 2,
        ];

        // X/Y Resolution at 0x066E..0x0671 (2 bytes each); §5.4.
        // We set the maximum possible resolution to get the best precision out of the device.
        // This is beneficial for things like being able to scroll slowly and smoothly.
        #[rustfmt::skip]
        let xy_resolution = [
            0x06, 0x6E,
            (x_resolution >> 8) as u8, x_resolution as u8,
            (y_resolution >> 8) as u8, y_resolution as u8,
        ];

        // Each block must be its own transaction. Per the `embedded_hal::i2c`
        // contract, adjacent `Operation::Write`s in one `transaction` emit no
        // STOP or restart between them — their bytes go on the wire as one
        // contiguous I2C write. Since each of our blocks starts with a 2-byte
        // register address, bundling them would only place the *first* block
        // correctly; every later block's address bytes would land as data in
        // whichever register the IQS5xx's auto-incrementing write pointer has
        // reached by then, and the intended target registers wouldn't be
        // touched at all.
        for (tag, write) in [
            ("i2c_timeout", &i2c_timeout[..]),
            ("config", &config[..]),
            ("report_rates", &report_rates[..]),
            ("ack_reset", &ACK_RESET[..]),
            ("xy_config", &XY_CONFIG[..]),
            ("gestures", &gestures[..]),
            ("xy_resolution", &xy_resolution[..]),
        ] {
            i2c_tx(&mut self.i2c, tag, &mut [Operation::Write(write)]).await?;
        }

        i2c_tx(&mut self.i2c, "end_session", &mut [Operation::Write(&END_SESSION[..])]).await?;

        if let WindowDetection::Poll { ref mut last_end, .. } = self.window_detection {
            *last_end = Instant::now();
        }
        self.initialized = true;
        info!(
            "iqs5xx {}: initialized {} (rx={}, tx={} => x_res={}, y_res={})",
            self.pointing_device_id, ic, channels[0], channels[1], x_resolution, y_resolution,
        );
        Ok(())
    }

    async fn read_motion(&mut self) -> Result<PointingEvent, Error<I::Error>> {
        // Motion block at 0x000C..0x0015 per table 8.1: previous cycle time
        // (§4.1.1), gesture events 0/1 (§8.10.1-§8.10.2), system info 0/1
        // (§8.10.3-§8.10.4), number of fingers (§5.2.1), relative XY (§5.2.2).
        let mut data = [0u8; 10];
        let mut operations = [
            // In theory, it's possible to skip the initial address selection
            // write if the last window closed cleanly and RMK has previously
            // set the "default read address" register. However, it's unclear
            // if this register's contents are preserved across resets, so
            // it's probably unwise to use this in combination with the watchdog.
            // Let's be conservative and select the address each cycle.
            Operation::Write(&[0x00, 0x0C]),
            Operation::Read(&mut data),
            Operation::Write(&END_SESSION[..]),
        ];
        // PARIX PATCH: the pad runs in event mode -- RDY rises only when
        // something happens on it -- so a drag's deadlines cannot wait for
        // the next report. With one pending, RDY is raced against it: the
        // tap's button comes up when no finger followed, the drag ends when
        // the finger stayed off, and a drag with the finger resting still
        // says so twice a second (the pointing processor lets the button go
        // if the pad falls silent).
        let stuck_at = self.still_since.map(|t| t + STUCK_TOUCH);
        let deadline = match self.drag {
            DragState::TapWait(at) | DragState::Regrip(at) => Some(at),
            DragState::Dragging => Some(Instant::now() + Duration::from_millis(500)),
            DragState::Idle => None,
        };
        let deadline = match (deadline, stuck_at) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        if let (WindowDetection::Rdy(rdy), Some(at)) = (&mut self.window_detection, deadline)
            && let embassy_futures::select::Either::Second(()) =
                embassy_futures::select::select(rdy.wait_for_high(), Timer::at(at)).await
        {
            let stuck = stuck_at.is_some_and(|t| Instant::now() >= t);
            if stuck {
                // (outside a window the IC answers the second try)
                self.still_since = None;
                warn!("iqs5xx {}: touch stuck, reseeding", self.pointing_device_id);
                i2c_force_tx(&mut self.i2c, "reseed", &mut [Operation::Write(&RESEED[..])]).await?;
                i2c_force_tx(&mut self.i2c, "end_session", &mut [Operation::Write(&END_SESSION[..])]).await?;
            }
            let button = match self.drag {
                DragState::Dragging if !stuck => 0,
                DragState::Idle => 0,
                _ => {
                    self.drag = DragState::Idle;
                    BUTTON_DRAG_UP
                }
            };
            let rel = |axis, value| AxisEvent {
                typ: crate::event::AxisValType::Rel,
                axis,
                value,
            };
            return Ok(PointingEvent {
                device_id: self.pointing_device_id,
                axes: [
                    rel(crate::event::Axis::X, 0),
                    rel(crate::event::Axis::Y, 0),
                    rel(crate::event::Axis::Button, button),
                ],
            });
        }
        match self.window_detection {
            WindowDetection::Rdy(ref mut rdy) => {
                rdy.wait_for_high().await.expect("pin wait failure");
                i2c_tx(&mut self.i2c, "read_motion", &mut operations).await?;
            }
            WindowDetection::Poll {
                ref mut last_end,
                interval_ms,
            } => {
                Timer::at(last_end.saturating_add(Duration::from_millis(u64::from(interval_ms)))).await;
                i2c_force_tx(&mut self.i2c, "read_motion", &mut operations).await?;
                *last_end = Instant::now();
            }
        }
        let prev_cycle_time_ms = data[0];
        let gesture_events_0 = data[1];
        let gesture_events_1 = data[2];
        let system_info_0 = data[3]; // §8.10.3
        let system_info_1 = data[4]; // §8.10.4
        let number_of_fingers = data[5];
        let dx = i16::from_be_bytes(unwrap!(data[6..8].try_into()));
        let dy = i16::from_be_bytes(unwrap!(data[8..10].try_into()));

        // §8.10.3: system_info_0.
        let charging_mode = match system_info_0 & 0b111 {
            0b000 => "active",
            0b001 => "idle-touch",
            0b010 => "idle",
            0b011 => "lp1",
            0b100 => "lp2",
            _ => "invalid",
        };
        if (system_info_0 & 0b0001_0000) != 0 {
            debug!("iqs5xx {} re-ati", self.pointing_device_id);
        }
        if (system_info_0 & 0b0000_1000) != 0 {
            error!("iqs5xx {} ati error", self.pointing_device_id);
        }
        if (system_info_0 & 0b1000_0000) != 0 {
            self.initialized = false;
            return Err(Error::Reset);
        }
        debug!(
            "iqs5xx {} motion data: cycle_ms={} gestures=[{},{}] mode={} system=[{},{}] n_fingers={} dx={} dy={}",
            self.pointing_device_id,
            prev_cycle_time_ms,
            gesture_events_0,
            gesture_events_1,
            charging_mode,
            system_info_0,
            system_info_1,
            number_of_fingers,
            dx,
            dy,
        );
        // PARIX PATCH: a touch that says nothing (see `STUCK_TOUCH`).
        self.still_since = (number_of_fingers > 0).then(Instant::now);
        // PARIX PATCH: gestures. Gesture Events 0 bit 0 = single tap, Gesture
        // Events 1 bit 0 = two-finger tap, bit 1 = scroll (§8.10.1-§8.10.2).
        // A tap is sent alone as a button mask (bit 0 left, bit 1 right),
        // which the pointing processor turns into a press and a release.
        let now_two = Instant::now();
        if number_of_fingers >= 2 {
            self.last_two = now_two;
        }
        if number_of_fingers == 0 {
            self.two = TwoFinger::Undecided;
        }
        // (a tap as a two-finger touch ends is its second finger leaving)
        let lone_tap = gesture_events_0 & 0b1 != 0
            && (self.last_two == Instant::MIN || now_two.duration_since(self.last_two) > TAP_AFTER_TWO);
        let click = if self.settings.tap && lone_tap {
            1
        } else if self.settings.two_finger_tap && gesture_events_1 & 0b1 != 0 {
            2
        } else {
            0
        };
        // PARIX PATCH: tap-then-hold drag (see `DragState`). Whatever it
        // decides goes out as one button event, this cycle's movement with it.
        let click = if self.settings.tap && self.settings.drag {
            let now = Instant::now();
            let tapped = lone_tap;
            let finger = number_of_fingers >= 1;
            match self.drag {
                DragState::Idle if tapped => {
                    self.drag = DragState::TapWait(now + DRAG_WINDOW);
                    BUTTON_DRAG_DOWN
                }
                DragState::Idle => click,
                DragState::TapWait(_) if tapped => {
                    // a second tap before the first one's button came up:
                    // that one up, this one a click of its own
                    self.drag = DragState::Idle;
                    BUTTON_DRAG_UP | 1
                }
                DragState::TapWait(_) if finger => {
                    self.drag = DragState::Dragging;
                    0
                }
                DragState::TapWait(until) if now >= until => {
                    self.drag = DragState::Idle;
                    BUTTON_DRAG_UP | (click & 2)
                }
                DragState::TapWait(_) => click & 2,
                DragState::Dragging if tapped => {
                    // the touch after the tap was itself a tap: a double click
                    self.drag = DragState::Idle;
                    BUTTON_DRAG_UP | 1
                }
                DragState::Dragging if !finger => {
                    self.drag = DragState::Regrip(now + DRAG_REGRIP);
                    0
                }
                DragState::Dragging => 0,
                DragState::Regrip(_) if finger => {
                    self.drag = DragState::Dragging;
                    0
                }
                DragState::Regrip(until) if now >= until => {
                    self.drag = DragState::Idle;
                    BUTTON_DRAG_UP
                }
                DragState::Regrip(_) => 0,
            }
        } else if self.settings.press_and_hold {
            // PARIX PATCH (2026-12-17, Kumar: "i guess qmk looks better"):
            // drag as QMK's Azoteq driver does it. A finger held still for
            // the IC's hold time (300 ms) is the left button going down; it
            // stays down, the pointer moving with the finger, until the
            // finger leaves. `Dragging` keeps the button alive on the
            // central while a still finger sends nothing.
            match self.drag {
                DragState::Dragging if number_of_fingers == 0 => {
                    self.drag = DragState::Idle;
                    BUTTON_DRAG_UP
                }
                DragState::Dragging => 0,
                _ if gesture_events_0 & 0b10 != 0 && number_of_fingers == 1 => {
                    self.drag = DragState::Dragging;
                    BUTTON_DRAG_DOWN
                }
                _ => click,
            }
        } else {
            click
        };
        // PARIX PATCH: the IC's other gestures, one a report, in the value's
        // high byte: a swipe, a step of zoom, or a hold.
        if number_of_fingers == 0 {
            self.hold_seen = false;
            self.zoom_acc = 0;
            self.zoom_dir = 0;
        }
        let zooming = self.settings.zoom && gesture_events_1 & 0b100 != 0 && self.two != TwoFinger::Scroll;
        let gesture = if self.settings.swipes && gesture_events_0 & 0b00_0100 != 0 {
            GESTURE_SWIPE_X_NEG
        } else if self.settings.swipes && gesture_events_0 & 0b00_1000 != 0 {
            GESTURE_SWIPE_X_POS
        } else if self.settings.swipes && gesture_events_0 & 0b01_0000 != 0 {
            GESTURE_SWIPE_Y_POS
        } else if self.settings.swipes && gesture_events_0 & 0b10_0000 != 0 {
            GESTURE_SWIPE_Y_NEG
        } else if zooming {
            // while the IC reports a zoom, relative X is how far the fingers
            // moved apart (+) or together (-), as QMK's driver reads it
            // (Each zoom report counts for at least 25 counts of it, the
            // IC's own step between reports, in the direction of X's sign,
            // or the last one's if X reads 0: QMK's driver goes by the sign
            // alone, one step a report, which suggests the size cannot be
            // relied on.)
            let divisor = i32::from(self.settings.zoom_divisor.max(1));
            if dx != 0 {
                self.zoom_dir = i32::from(dx.signum());
            }
            self.zoom_acc += self.zoom_dir * i32::from(dx.unsigned_abs().max(25));
            // (the first step takes ZOOM_START of it, and makes this touch a zoom)
            let need = if self.two == TwoFinger::Zoom { divisor } else { ZOOM_START.max(divisor) };
            if self.zoom_acc >= need {
                self.zoom_acc -= need;
                self.two = TwoFinger::Zoom;
                GESTURE_ZOOM_IN
            } else if self.zoom_acc <= -need {
                self.zoom_acc += need;
                self.two = TwoFinger::Zoom;
                GESTURE_ZOOM_OUT
            } else {
                0
            }
        } else {
            0
        };
        let mut click = click | gesture << 8;
        if GESTURE_DEBUG && click == 0 {
            let dbg = i16::from(gesture_events_1 & 0b10 != 0)
                | i16::from(gesture_events_1 & 0b100 != 0) << 1
                | i16::from(number_of_fingers >= 2) << 2;
            if dbg != self.dbg_last {
                self.dbg_last = dbg;
                click = GESTURE_DEBUG_MARK | dbg;
            }
        }
        if click != 0 {
            let zero = |axis| AxisEvent {
                typ: crate::event::AxisValType::Rel,
                axis,
                value: 0,
            };
            return Ok(PointingEvent {
                device_id: self.pointing_device_id,
                axes: [
                    zero(crate::event::Axis::X),
                    zero(crate::event::Axis::Y),
                    AxisEvent {
                        typ: crate::event::AxisValType::Rel,
                        axis: crate::event::Axis::Button,
                        value: click,
                    },
                ],
            });
        }
        // While the IC reports a scroll, relative Y is the scroll travel, not
        // cursor movement (as QMK's driver reads it). It is carried on the Z
        // axis, which the pointing processor sends as a wheel report. Finger
        // up = content down, as on a laptop pad, unless inverted.
        let mut pan = 0i16;
        let (dx, dy, wheel) = if zooming {
            // (a pinch moves nothing)
            (0, 0, 0)
        } else if self.settings.scroll && gesture_events_1 & 0b10 != 0 && self.two != TwoFinger::Zoom {
            // (the divisor is in full-resolution counts: scaled with the speed)
            let divisor = (i32::from(self.settings.scroll_divisor.max(1))
                * i32::from(self.settings.speed.clamp(10, 100))
                / 100)
                .max(1);
            self.scroll_acc += i32::from(dy);
            let ticks = self.scroll_acc / divisor;
            self.scroll_acc -= ticks * divisor;
            let ticks = ticks.clamp(-127, 127) as i16;
            // ...and relative X the sideways travel: a pan, on the H axis.
            // The content goes the way the fingers do on both axes (X the
            // other way round from Y in HID's signs), and `scroll_invert`
            // turns both.
            self.pan_acc += i32::from(dx);
            let pans = self.pan_acc / divisor;
            self.pan_acc -= pans * divisor;
            let pans = -(pans.clamp(-127, 127) as i16);
            pan = if self.settings.scroll_invert { -pans } else { pans };
            if ticks != 0 || pans != 0 {
                // a scroll that has moved something: this touch is a scroll
                self.two = TwoFinger::Scroll;
                self.zoom_acc = 0;
            }
            (0, 0, if self.settings.scroll_invert { -ticks } else { ticks })
        } else {
            if number_of_fingers == 0 {
                self.scroll_acc = 0;
                self.pan_acc = 0;
            }
            // PARIX PATCH (2026-12-11): no finger, no movement. The relative
            // XY bytes were passed on whatever the finger count; anything
            // left in them with the pad untouched kept the pointing
            // processor's auto layer alive ("stuck in mouse layer"), since
            // that is refreshed by any non-zero motion. QMK's driver reads
            // them only with exactly one finger down, as this now does.
            // More than one finger and no scroll: a two-finger tap being
            // made, or a pinch. Not cursor movement either.
            if number_of_fingers == 0
                || (number_of_fingers > 1 && (self.settings.scroll || self.settings.two_finger_tap))
            {
                (0, 0, 0)
            } else {
                (dx, dy, 0)
            }
        };
        Ok(PointingEvent {
            device_id: self.pointing_device_id,
            axes: [
                // (a scroll has no X of its own: its pan rides in that place)
                AxisEvent {
                    typ: crate::event::AxisValType::Rel,
                    axis: if pan != 0 { crate::event::Axis::H } else { crate::event::Axis::X },
                    value: if pan != 0 { pan } else { dx },
                },
                AxisEvent {
                    typ: crate::event::AxisValType::Rel,
                    axis: crate::event::Axis::Y,
                    value: dy,
                },
                AxisEvent {
                    typ: crate::event::AxisValType::Rel,
                    axis: crate::event::Axis::Z,
                    value: wheel,
                },
            ],
        })
    }

    async fn read_pointing_event(&mut self) -> PointingEvent {
        loop {
            // Check initialization status on each iteration because the device
            // can reset and require re-initialization.
            if !self.initialized
                && let Err(e) = self.init().await
            {
                error!(
                    "iqs5xx {} initialization failed: {:?}; will retry in 1 second",
                    self.pointing_device_id, e,
                );
                Timer::after_secs(1).await;
                continue;
            }
            match self.read_motion().await {
                Ok(e) => {
                    if e.axes.iter().any(|axis| axis.value != 0) {
                        return e;
                    }
                }
                Err(e) => {
                    error!("iqs5xx {} failure: {:?}", self.pointing_device_id, e);
                    Timer::after_millis(5).await;
                }
            }
        }
    }
}
