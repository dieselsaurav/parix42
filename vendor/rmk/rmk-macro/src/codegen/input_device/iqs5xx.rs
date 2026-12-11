use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use rmk_config::resolved::hardware::{ChipModel, ChipSeries, Iqs5xxConfig};

use super::Initializer;

/// Expand IQS5xx device configuration.
/// Returns (device initializers, processor initializers).
pub(crate) fn expand_iqs5xx_device(
    iqs5xx_config: Vec<Iqs5xxConfig>,
    chip: &ChipModel,
) -> (Vec<Initializer>, Vec<Initializer>) {
    if iqs5xx_config.is_empty() {
        return (Vec::new(), Vec::new());
    }

    match chip.series {
        ChipSeries::Nrf52 | ChipSeries::Rp2040 => {}
        _ => {
            panic!("IQS5xx is only supported on nRF52 and RP2040 chips");
        }
    }

    let mut device_initializers = vec![];
    let mut processor_initializers = vec![];

    for (idx, sensor) in iqs5xx_config.iter().enumerate() {
        let sensor_id = sensor.id.unwrap_or(0);
        let sensor_name = if sensor.name.is_empty() {
            format!("iqs5xx_{}_id{}", idx, sensor_id)
        } else {
            format!("{}_id{}", sensor.name.clone(), sensor_id)
        };

        let device_ident = format_ident!("{}_device", sensor_name);
        let i2c_ident = format_ident!("{}_i2c", sensor_name);
        let rdy_ident = format_ident!("{}_rdy", sensor_name);
        let i2c_buf_ident = format_ident!("{}_I2C_BUF", sensor_name.to_uppercase());
        let processor_ident = format_ident!("{}_processor", sensor_name);
        let processor_ident_config = format_ident!("{}_config", processor_ident);

        let instance_ident = format_ident!("{}", sensor.i2c.instance.to_uppercase());
        let sda_ident = format_ident!("{}", sensor.i2c.sda);
        let scl_ident = format_ident!("{}", sensor.i2c.scl);

        let proc_invert_x = sensor.proc_invert_x;
        let proc_invert_y = sensor.proc_invert_y;
        let proc_swap_xy = sensor.proc_swap_xy;

        // PARIX PATCH: gestures and the automatic mouse layer.
        let tap = sensor.tap;
        let two_finger_tap = sensor.two_finger_tap;
        let scroll = sensor.scroll;
        let scroll_divisor = sensor.scroll_divisor;
        let scroll_invert = sensor.scroll_invert;
        let speed = sensor.speed;
        let drag = sensor.drag;
        let zoom = sensor.zoom;
        let zoom_divisor = sensor.zoom_divisor;
        let press_and_hold = sensor.press_and_hold;
        let swipes = sensor.swipes;
        let auto_layer = match sensor.auto_layer {
            Some(layer) => quote! { Some(#layer) },
            None => quote! { None },
        };
        let auto_layer_timeout_ms = sensor.auto_layer_timeout_ms as u64;
        let settings = quote! {
            ::rmk::input_device::iqs5xx::Iqs5xxSettings {
                tap: #tap,
                two_finger_tap: #two_finger_tap,
                scroll: #scroll,
                scroll_divisor: #scroll_divisor,
                scroll_invert: #scroll_invert,
                speed: #speed,
                drag: #drag,
                zoom: #zoom,
                zoom_divisor: #zoom_divisor,
                press_and_hold: #press_and_hold,
                swipes: #swipes,
            }
        };

        let rdy_init = match (&sensor.rdy, &chip.series) {
            (Some(rdy_pin), ChipSeries::Nrf52) => {
                let rdy_pin_ident = format_ident!("{}", rdy_pin);
                quote! {
                    // PARIX PATCH: pulled down, so the line reads low, not
                    // whatever it floats to, while the pad has no supply
                    // (the keyboard asleep) or is not fitted. RDY is driven
                    // push-pull, active high.
                    let #rdy_ident = Some(::embassy_nrf::gpio::Input::new(
                        p.#rdy_pin_ident,
                        ::embassy_nrf::gpio::Pull::Down,
                    ));
                }
            }
            (Some(rdy_pin), ChipSeries::Rp2040) => {
                let rdy_pin_ident = format_ident!("{}", rdy_pin);
                quote! {
                    let #rdy_ident = Some(::embassy_rp::gpio::Input::new(
                        p.#rdy_pin_ident,
                        ::embassy_rp::gpio::Pull::None,
                    ));
                }
            }
            (None, ChipSeries::Nrf52) => quote! {
                let #rdy_ident: Option<::embassy_nrf::gpio::Input<'static>> = None;
            },
            (None, ChipSeries::Rp2040) => quote! {
                let #rdy_ident: Option<::embassy_rp::gpio::Input<'static>> = None;
            },
            _ => unreachable!(),
        };

        let device_init = match chip.series {
            ChipSeries::Nrf52 => quote! {
                #rdy_init
                // PARIX PATCH: the buffer's static has a name of its own.
                // Upstream gives it the bus variable's name, and a `let`
                // cannot shadow a static (E0530).
                static #i2c_buf_ident: ::static_cell::StaticCell<[u8; 16]> = ::static_cell::StaticCell::new();
                let #i2c_ident = #i2c_buf_ident.init([0u8; 16]);
                // PARIX PATCH: the chip's own pull-ups on SDA and SCL. The
                // TPS43 module's datasheet shows none, and the display header
                // it is wired to has none on the board.
                let mut iqs5xx_i2c_config = ::embassy_nrf::twim::Config::default();
                iqs5xx_i2c_config.sda_pullup = true;
                iqs5xx_i2c_config.scl_pullup = true;
                let #i2c_ident = ::embassy_nrf::twim::Twim::new(
                    p.#instance_ident,
                    Irqs,
                    p.#sda_ident,
                    p.#scl_ident,
                    iqs5xx_i2c_config,
                    #i2c_ident,
                );
                let mut #device_ident = ::rmk::input_device::iqs5xx::Iqs5xx::with_settings(
                    #sensor_id,
                    #i2c_ident,
                    #rdy_ident,
                    #settings,
                );
            },
            ChipSeries::Rp2040 => quote! {
                #rdy_init
                let #i2c_ident = ::embassy_rp::i2c::I2c::new_async(
                    p.#instance_ident,
                    p.#scl_ident,
                    p.#sda_ident,
                    Irqs,
                    ::embassy_rp::i2c::Config::default(),
                );
                let mut #device_ident = ::rmk::input_device::iqs5xx::Iqs5xx::with_settings(
                    #sensor_id,
                    #i2c_ident,
                    #rdy_ident,
                    #settings,
                );
            },
            _ => unreachable!(),
        };

        device_initializers.push(Initializer {
            initializer: device_init,
            var_name: device_ident,
        });

        let processor_init = quote! {
            let #processor_ident_config = ::rmk::input_device::pointing::PointingProcessorConfig {
                device_id: #sensor_id,
                invert_x: #proc_invert_x,
                invert_y: #proc_invert_y,
                swap_xy: #proc_swap_xy,
                auto_layer: #auto_layer,
                auto_layer_timeout: ::embassy_time::Duration::from_millis(#auto_layer_timeout_ms),
                ..Default::default()
            };
            let mut #processor_ident = ::rmk::input_device::pointing::PointingProcessor::new(
                &keymap,
                #processor_ident_config,
            );
        };

        processor_initializers.push(Initializer {
            initializer: processor_init,
            var_name: processor_ident,
        });
    }

    (device_initializers, processor_initializers)
}

/// Generate `bind_interrupts!` entries for the I²C peripherals used by IQS5xx
/// devices on `chip`. Returns an empty token stream if there are no devices.
pub(crate) fn expand_iqs5xx_interrupts(
    chip_series: &ChipSeries,
    iqs5xx_config: &[Iqs5xxConfig],
) -> TokenStream {
    if iqs5xx_config.is_empty() {
        return quote! {};
    }
    let entries = iqs5xx_config.iter().map(|sensor| {
        let instance = format_ident!("{}", sensor.i2c.instance.to_uppercase());
        match chip_series {
            ChipSeries::Nrf52 => quote! {
                #instance => ::embassy_nrf::twim::InterruptHandler<::embassy_nrf::peripherals::#instance>;
            },
            ChipSeries::Rp2040 => {
                let irq = format_ident!("{}_IRQ", sensor.i2c.instance.to_uppercase());
                quote! {
                    #irq => ::embassy_rp::i2c::InterruptHandler<::embassy_rp::peripherals::#instance>;
                }
            }
            _ => quote! {},
        }
    });
    quote! { #(#entries)* }
}
