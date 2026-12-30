#![no_std]
#![no_main]

use ch58x_hal::Peripherals;
use ch58x_hal::gpio::{Flex, Input, Pull};
use panic_halt as _;

use crate::screen::{HEIGHT, WIDTH};

mod game_of_life;
mod probe;
mod screen;

// Same as the C firmware's reset_jump(): jump to absolute address 0.
fn reset_jump() -> ! {
    unsafe { core::arch::asm!("jr zero", options(noreturn)) }
}

// The HAL's systick module is disabled by its "embassy" feature, so drive the counter directly.
fn systick_start() {
    let systick = unsafe { &*ch58x_hal::pac::SYSTICK::PTR };
    systick.ctlr().modify(|_, w| {
        w.init()
            .set_bit()
            .mode()
            .upcount()
            .stre()
            .clear_bit()
            .stclk()
            .hclk_div8()
            .ste()
            .set_bit()
    });
}

fn systick_now() -> u64 {
    let systick = unsafe { &*ch58x_hal::pac::SYSTICK::PTR };
    systick.cnt().read().bits()
}

#[qingke_rt::entry]
fn main() -> ! {
    let p = ch58x_hal::init(ch58x_hal::Config::default());

    render(p);
}

fn render(p: Peripherals) -> ! {
    // probe::run(p);
    probe::pb23_bits(p);

    systick_start();

    // Matrix pins in the same order as the C driver's led_pins[] table.
    let pins = [
        Flex::new(p.PA15).degrade(),
        Flex::new(p.PB18).degrade(),
        Flex::new(p.PB0).degrade(),
        Flex::new(p.PB7).degrade(),
        Flex::new(p.PA12).degrade(),
        Flex::new(p.PA10).degrade(),
        Flex::new(p.PA11).degrade(),
        Flex::new(p.PB9).degrade(),
        Flex::new(p.PB8).degrade(),
        Flex::new(p.PB15).degrade(),
        Flex::new(p.PB14).degrade(),
        Flex::new(p.PB13).degrade(),
        Flex::new(p.PB12).degrade(),
        Flex::new(p.PB5).degrade(),
        Flex::new(p.PA4).degrade(),
        Flex::new(p.PB3).degrade(),
        Flex::new(p.PB4).degrade(),
        Flex::new(p.PB2).degrade(),
        Flex::new(p.PB1).degrade(),
        Flex::new(p.PB23).degrade(),
        Flex::new(p.PB21).degrade(),
        Flex::new(p.PB20).degrade(),
        Flex::new(p.PB19).degrade(),
    ];

    let key2 = Input::new(p.PB22, Pull::Up);
    screen::init(pins);

    // let test = [(0, 0), (43, 0), (0, 10), (43, 10)];

    loop {
        for x in 0..WIDTH {
            for y in 0..HEIGHT {
                screen::set_pixel(x, y, true);
                ch58x_hal::delay_ms(500);
                screen::set_pixel(x, y, false);
            }
        }

        // for x in 0..WIDTH {
        //     for y in 0..HEIGHT {
        //         screen::set_pixel(x, y, true);
        //     }
        // }

        // ch58x_hal::delay_ms(1000);

        // for x in 0..WIDTH {
        //     for y in 0..HEIGHT {
        //         screen::set_pixel(x, y, false);
        //     }
        // }

        // ch58x_hal::delay_ms(1000);

        // for (x, y) in test.into_iter() {
        //     screen::set_pixel(x, y, true);

        //     while key2.is_high() {}

        //     screen::set_pixel(x, y, false);

        //     // Wait for the button to be released before continuing.
        //     while key2.is_low() {}
        // }
    }
}
