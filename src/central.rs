#![no_main]
#![no_std]

use rmk::macros::rmk_central;

mod rail;

// The RIGHT half: it talks to the host and reads the trackpad. The screen is
// on the left half, the peripheral (see src/peripheral.rs).
#[rmk_central]
mod keyboard_central {
    use crate::rail::RailProcessor;

    /// The module's switched VCC output (P0.13), which feeds the trackpad:
    /// left on while the keyboard sleeps, so a touch can wake it.
    #[register_processor]
    fn vcc_rail() -> RailProcessor {
        RailProcessor::always_on(p.P0_13)
    }
}
