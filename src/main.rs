#![no_std]
#![no_main]

use ch58x_hal::adc::{self, Adc};
use ch58x_hal::gpio::Flex;
use panic_halt as _;

use crate::boot_key::BootKey;
use crate::game_of_life::GameOfLife;
use crate::screen::{HEIGHT, WIDTH};

mod boot_key;
mod game_of_life;
mod screen;

const FRAME_MS: u16 = 1000 / 14;
const MIN_POINTS: usize = 45;
const MAX_POINTS: usize = 100;

/// xorshift32: tiny PRNG, plenty for picking seed points.
struct Rng {
    state: u32,
}

impl Rng {
    fn new(seed: u32) -> Self {
        Self {
            state: if seed == 0 { 0x2545_F491 } else { seed },
        }
    }

    fn next(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }

    /// Value in `lo..hi`.
    fn range(&mut self, lo: usize, hi: usize) -> usize {
        lo + (self.next() as usize) % (hi - lo)
    }
}

/// Gathers entropy from the noisy low bits of the internal temperature sensor.
fn entropy_seed(adc: ch58x_hal::peripherals::ADC) -> u32 {
    let mut adc = Adc::new(adc, adc::Config::for_temperature());
    let mut temp = adc.enable_temperature();
    ch58x_hal::delay_us(adc::Temperature::start_time_us() as u16);

    let mut seed: u32 = 0;
    for _ in 0..32 {
        let sample = adc.read(&mut temp) as u32;
        seed = seed.rotate_left(5) ^ sample;
        ch58x_hal::delay_us(37);
    }
    seed
}

/// Delays `ms`, polling KEY2 every 20 ms so a long press can reach the bootloader.
fn wait(ms: u16, key: &mut BootKey) {
    const CHUNK_MS: u16 = 20;
    let mut left = ms;
    while left > 0 {
        let chunk = left.min(CHUNK_MS);
        ch58x_hal::delay_ms(chunk);
        key.poll(chunk as u32);
        left -= chunk;
    }
}

fn reseed(gol: &mut GameOfLife<WIDTH, HEIGHT>, rng: &mut Rng) {
    let mut buf = [(0usize, 0usize); MAX_POINTS];
    let count = rng.range(MIN_POINTS, MAX_POINTS + 1);
    for point in buf[..count].iter_mut() {
        *point = (rng.range(0, WIDTH), rng.range(0, HEIGHT));
    }
    gol.set_seed(&buf[..count]).unwrap();
}

fn fill(on: bool) {
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            screen::set_pixel(x, y, on);
        }
    }
}

#[qingke_rt::entry]
fn main() -> ! {
    let p = ch58x_hal::init(ch58x_hal::Config::default());
    let mut key = BootKey::new(p.PB22);

    let mut rng = Rng::new(entropy_seed(p.ADC));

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

    let mut gol: GameOfLife<WIDTH, HEIGHT> = GameOfLife::empty();
    reseed(&mut gol, &mut rng);

    loop {
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                screen::set_pixel(x, y, gol.get_pixel_usize(x, y));
            }
        }

        wait(FRAME_MS, &mut key);

        if !gol.update() {
            // Stuck or looping: hold the last state a bit, flash full on, blank, reseed.
            wait(3 * FRAME_MS, &mut key);
            fill(true);
            wait(FRAME_MS, &mut key);
            screen::clear();
            wait(FRAME_MS, &mut key);

            gol = GameOfLife::empty();
            reseed(&mut gol, &mut rng);
        }
    }
}
