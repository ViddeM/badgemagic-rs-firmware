#![no_std]
#![no_main]

use ch58x_hal::gpio::Flex;
use panic_halt as _;

use crate::screen::{HEIGHT, WIDTH};

mod game_of_life;
mod screen;

#[qingke_rt::entry]
fn main() -> ! {
    let p = ch58x_hal::init(ch58x_hal::Config::default());

    // Matrix pins in the order of the C driver's led_pins[] table, LED_T_PB6 variant (line T on PB6).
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
        Flex::new(p.PB6).degrade(),
        Flex::new(p.PB21).degrade(),
        Flex::new(p.PB20).degrade(),
        Flex::new(p.PB19).degrade(),
    ];
    screen::init(pins);

    // Demo: light the whole panel.
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            screen::set_pixel(x, y, true);
        }
    }

    loop {}
}
