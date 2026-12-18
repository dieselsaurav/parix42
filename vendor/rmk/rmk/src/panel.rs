//! PARIX PATCH (2026-12-18): what a status screen on a split PERIPHERAL shows
//! that only the central knows.
//!
//! The Parix 42's trackpad is on the right half and its screen on the left.
//! With the left as central every pad reading crossed the split link before
//! it reached the host, and over Bluetooth the pointer lagged; so the right
//! half is the central now (as ZMK boards with a trackball do it) and the
//! screen is on the peripheral. Layer, modifiers, lock keys, sleep and the
//! connection status already travel central -> peripheral. This carries the
//! rest, packed into 32 bits, as `SplitMessage::Panel`:
//!
//! ```text
//! bits 0..=6  the central's battery level, percent     bit 7  ...is known
//! bit 8       the central is charging
//! bits 9..=12 the pointer speed step                   bit 13 the sniper is held
//! bits 14..=16 screen brightness, 0..=4                bit 17 ...is known
//! ```
//!
//! On the central [`changed`] publishes the bits as a [`PanelEvent`], which
//! the split driver sends on. On the peripheral [`apply`] takes them in and
//! publishes the same event, on which the display redraws.

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use crate::event::{PanelEvent, publish_event};

/// The bits last received from the central (peripheral side).
static FROM_CENTRAL: AtomicU32 = AtomicU32::new(0);
/// The brightness has been set or read from storage on this half.
static BRIGHTNESS_KNOWN: AtomicBool = AtomicBool::new(false);

pub(crate) fn brightness_known() {
    BRIGHTNESS_KNOWN.store(true, Relaxed);
}

/// This half's state, packed (central side).
pub(crate) fn bits() -> u32 {
    let mut b = 0u32;
    #[cfg(feature = "_ble")]
    if let rmk_types::battery::BatteryStatus::Available { charge_state, level } =
        crate::input_device::battery::current_battery_status()
    {
        if let Some(level) = level {
            b |= u32::from(level.min(100)) | 1 << 7;
        }
        if matches!(charge_state, rmk_types::battery::ChargeState::Charging) {
            b |= 1 << 8;
        }
    }
    b |= u32::from(crate::input_device::pointing::pointer_level() & 0xF) << 9;
    if crate::input_device::pointing::sniper_held() {
        b |= 1 << 13;
    }
    #[cfg(feature = "display")]
    if BRIGHTNESS_KNOWN.load(Relaxed) {
        b |= u32::from(crate::display::display_brightness() & 7) << 14 | 1 << 17;
    }
    b
}

/// Something in [`bits`] changed: tell whoever listens.
pub(crate) fn changed() {
    publish_event(PanelEvent(bits()));
}

/// The central's bits arrived (peripheral side).
pub(crate) fn apply(bits: u32) {
    FROM_CENTRAL.store(bits, Relaxed);
    crate::input_device::pointing::set_pointer_level((bits >> 9 & 0xF) as u8);
    crate::input_device::pointing::set_sniper_quiet(bits & 1 << 13 != 0);
    #[cfg(feature = "display")]
    if bits & 1 << 17 != 0 {
        crate::display::set_display_brightness((bits >> 14 & 7) as u8);
    }
    publish_event(PanelEvent(bits));
}

/// The central's battery level in percent, once it has said (for a status
/// screen on a peripheral).
pub fn central_battery() -> Option<u8> {
    let b = FROM_CENTRAL.load(Relaxed);
    (b & 1 << 7 != 0).then_some((b & 0x7F) as u8)
}

/// The central is charging.
pub fn central_charging() -> bool {
    FROM_CENTRAL.load(Relaxed) & 1 << 8 != 0
}
