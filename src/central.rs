#![no_main]
#![no_std]

use rmk::macros::rmk_central;

mod bitmaps;
mod layer_names;
mod rail;
mod status;
mod status_view;

#[rmk_central]
mod keyboard_central {
    use crate::rail::RailProcessor;

    /// The module's switched VCC output (P0.13), which feeds the OLED.
    #[register_processor]
    fn vcc_rail() -> RailProcessor {
        RailProcessor::new(p.P0_13)
    }
}
