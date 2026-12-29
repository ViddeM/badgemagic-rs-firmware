#![no_std]
#![no_main]

use ch58x_hal::gpio::{Input, Level, Output, OutputDrive, Pull};
use panic_halt as _;

#[qingke_rt::entry]
fn main() -> ! {
    let p = ch58x_hal::init(ch58x_hal::Config::default());

    // Pixel x=4, y=0: drive PB0 high and PA15 low, so only that LED lights.
    // Every other matrix pin floats so no other LED can conduct.
    let _b18 = Input::new(p.PB18, Pull::None);
    let _b7 = Input::new(p.PB7, Pull::None);
    let _a12 = Input::new(p.PA12, Pull::None);
    let _a10 = Input::new(p.PA10, Pull::None);
    let _a11 = Input::new(p.PA11, Pull::None);
    let _b9 = Input::new(p.PB9, Pull::None);
    let _b8 = Input::new(p.PB8, Pull::None);
    let _b15 = Input::new(p.PB15, Pull::None);
    let _b14 = Input::new(p.PB14, Pull::None);
    let _b13 = Input::new(p.PB13, Pull::None);
    let b12 = Input::new(p.PB12, Pull::None);
    let _b5 = Input::new(p.PB5, Pull::None);
    let _a4 = Input::new(p.PA4, Pull::None);
    let _b3 = Input::new(p.PB3, Pull::None);
    let _b4 = Input::new(p.PB4, Pull::None);
    let _b2 = Input::new(p.PB2, Pull::None);
    let _b1 = Input::new(p.PB1, Pull::None);
    let _b23 = Input::new(p.PB23, Pull::None);
    let _b21 = Input::new(p.PB21, Pull::None);
    let _b20 = Input::new(p.PB20, Pull::None);
    let _b19 = Input::new(p.PB19, Pull::None);

    let _column = Output::new(p.PB0, Level::High, OutputDrive::_5mA);
    let _row = Output::new(p.PA15, Level::Low, OutputDrive::_5mA);

    loop {}
}
