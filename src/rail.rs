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
}

impl RailProcessor {
    pub fn new(rail: Peri<'static, impl GpioPin>) -> Self {
        Self {
            rail: Output::new(rail, Level::High, OutputDrive::Standard),
            sleeping: false,
        }
    }

    /// The sleep state is one state for both halves: the central decides it
    /// and tells the right half.
    async fn on_sleep_state_event(&mut self, event: SleepStateEvent) {
        if event.0 == self.sleeping {
            return;
        }
        self.sleeping = event.0;
        if self.sleeping {
            self.rail.set_low();
        } else {
            self.rail.set_high();
        }
    }
}
