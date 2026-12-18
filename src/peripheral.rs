#![no_main]
#![no_std]

use rmk::macros::rmk_peripheral;

mod bitmaps;
mod layer_names;
// The Parix logo screen of the Parix 52's peripheral; this half shows the
// status screen instead.
#[allow(dead_code)]
mod parix;
mod rail;
mod status;
mod status_view;

// The LEFT half: its keys and the screen. What the screen shows of the
// central (the right half) comes over the link between them.
#[rmk_peripheral(id = 0)]
mod keyboard_peripheral {
    use crate::rail::RailProcessor;

    /// The module's switched VCC output (P0.13), which feeds the OLED.
    #[register_processor]
    fn vcc_rail() -> RailProcessor {
        RailProcessor::new(p.P0_13)
    }
}
