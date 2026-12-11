//! The module's switched VCC output.
//!
//! On the nice!nano, P0.13 high turns on the 3.3 V output that feeds the
//! display header: the OLED on the left half, the trackpad on the right.
//! While the keyboard sleeps (RMK's idle sleep, `keyboard.toml`) the output
//! is switched off, the way ZMK's ext_power does it, so neither draws
//! anything; each initialises itself again when its supply returns (the
//! display processor and the IQS5xx driver in vendor/rmk).
//!
//! This is the rail half of the Parix 52's `rgb.rs`; the Parix 42's PCB has
//! no LEDs.

use embassy_nrf::Peri;
use embassy_nrf::gpio::{Level, Output, OutputDrive, Pin as GpioPin};
use rmk::event::SleepStateEvent;
use rmk::macros::processor;

#[processor(subscribe = [SleepStateEvent])]
pub struct RailProcessor {
    /// P0.13, high = the module's VCC output is on.
    rail: Output<'static>,
    sleeping: bool,
    /// Leave the output on while the keyboard sleeps.
    keep_on: bool,
}

impl RailProcessor {
    #[allow(dead_code)] // (nor the right half's this one)
    pub fn new(rail: Peri<'static, impl GpioPin>) -> Self {
        Self {
            rail: Output::new(rail, Level::High, OutputDrive::Standard),
            sleeping: false,
            keep_on: false,
        }
    }

    /// As `new`, but the output stays on through sleep: the right half's,
    /// so that a touch on the trackpad wakes the keyboard (11 Dec 2026). The
    /// pad's chip drops into its own low-power mode when it is not touched,
    /// and reports nothing until it is; that draw, unmeasured here, is what
    /// this costs the right half's cell during sleep.
    #[allow(dead_code)] // (the left half's build does not use it)
    pub fn always_on(rail: Peri<'static, impl GpioPin>) -> Self {
        Self {
            keep_on: true,
            ..Self::new(rail)
        }
    }

    /// The sleep state is one state for both halves: the central decides it
    /// and tells the right half.
    async fn on_sleep_state_event(&mut self, event: SleepStateEvent) {
        if event.0 == self.sleeping {
            return;
        }
        self.sleeping = event.0;
        if self.sleeping && !self.keep_on {
            self.rail.set_low();
        } else {
            self.rail.set_high();
        }
    }
}
