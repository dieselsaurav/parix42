#![no_main]
#![no_std]

use rmk::macros::rmk_peripheral;

mod bitmaps;
mod layer_names;
// The right half carries the trackpad, not a display; the Parix screen stays
// for a board that fits one.
#[allow(dead_code)]
mod parix;
mod rail;

#[rmk_peripheral(id = 0)]
mod keyboard_peripheral {
    use crate::rail::RailProcessor;

    /// The module's switched VCC output (P0.13), which feeds the trackpad.
    #[register_processor]
    fn vcc_rail() -> RailProcessor {
        RailProcessor::always_on(p.P0_13)
    }
}
