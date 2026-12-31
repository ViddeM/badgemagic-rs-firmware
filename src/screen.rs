use core::cell::RefCell;

use ch58x_hal::gpio::{AnyPin, Flex, OutputDrive, Pull};
use ch58x_hal::interrupt::{Interrupt, TMR0 as TimerIrq};
use ch58x_hal::pac;
use critical_section::Mutex;

/// Panel size in LEDs.
pub const WIDTH: usize = 44;
pub const HEIGHT: usize = 11;

const PINS: usize = 23;
/// Each scan step drives two columns from one high pin.
const COLUMN_PAIRS: usize = WIDTH / 2;
/// One lit tick, then three with every pin released.
const TICKS_PER_PAIR: usize = 4;
const TICKS_PER_FRAME: usize = COLUMN_PAIRS * TICKS_PER_PAIR;
/// 250 µs per tick, as in the C driver.
const TICKS_PER_SEC: u64 = 4_000;
/// Above this many lit pixels in one pair, use 20 mA drive.
const STRONG_DRIVE_THRESHOLD: u32 = 5;
/// TMR0 cycle-end interrupt bit.
const TMR0_IT_CYC_END: u8 = 0x01;
/// TMR0 `CTRL_MOD` bits: clear the counter and FIFO, and enable counting.
const TMR_ALL_CLEAR: u8 = 0x02;
const TMR_COUNT_EN: u8 = 0x04;

struct State {
    pins: [Flex<'static, AnyPin>; PINS],
    pixels: [[bool; WIDTH]; HEIGHT],
    /// Position in the frame, 0..TICKS_PER_FRAME.
    tick: usize,
}

static SCREEN: Mutex<RefCell<Option<State>>> = Mutex::new(RefCell::new(None));

/// Takes the matrix pins and starts refreshing from the TMR0 interrupt.
pub fn init(pins: [Flex<'static, AnyPin>; PINS]) {
    critical_section::with(|cs| {
        *SCREEN.borrow(cs).borrow_mut() = Some(State {
            pins,
            pixels: [[false; WIDTH]; HEIGHT],
            tick: 0,
        });
    });

    let hclk = ch58x_hal::sysctl::clocks().hclk.to_Hz() as u64;
    let tmr = unsafe { &*pac::TMR0::PTR };
    tmr.cnt_end()
        .write(|w| unsafe { w.bits((hclk / TICKS_PER_SEC) as u32) });
    tmr.ctrl_mod().write(|w| unsafe { w.bits(TMR_ALL_CLEAR) });
    tmr.ctrl_mod().write(|w| unsafe { w.bits(TMR_COUNT_EN) });
    tmr.inter_en()
        .modify(|r, w| unsafe { w.bits(r.bits() | TMR0_IT_CYC_END) });
    unsafe { <TimerIrq as Interrupt>::enable() };
}

/// Sets one pixel; out-of-range coordinates are ignored.
pub fn set_pixel(x: usize, y: usize, on: bool) {
    if x >= WIDTH || y >= HEIGHT {
        return;
    }
    with_state(|s| s.pixels[y][x] = on);
}

pub fn clear() {
    with_state(|s| s.pixels = [[false; WIDTH]; HEIGHT]);
}

/// Stops the refresh timer and releases every matrix pin, leaving the panel dark.
pub fn shutdown() {
    let tmr = unsafe { &*pac::TMR0::PTR };
    tmr.inter_en()
        .modify(|r, w| unsafe { w.bits(r.bits() & !TMR0_IT_CYC_END) });
    // Writing only the clear bit also stops counting.
    tmr.ctrl_mod().write(|w| unsafe { w.bits(TMR_ALL_CLEAR) });
    with_state(State::release_pins);
}

fn with_state(f: impl FnOnce(&mut State)) {
    critical_section::with(|cs| {
        if let Some(state) = SCREEN.borrow(cs).borrow_mut().as_mut() {
            f(state);
        }
    });
}

#[qingke_rt::interrupt]
fn TMR0() {
    let tmr = unsafe { &*pac::TMR0::PTR };
    tmr.int_flag().write(|w| unsafe { w.bits(TMR0_IT_CYC_END) });
    with_state(State::scan_tick);
}

impl State {
    fn scan_tick(&mut self) {
        if self.tick.is_multiple_of(TICKS_PER_PAIR) {
            self.draw_pair(self.tick / TICKS_PER_PAIR);
        } else {
            self.release_pins();
        }
        self.tick = (self.tick + 1) % TICKS_PER_FRAME;
    }

    /// Floats every matrix pin, so nothing is lit.
    fn release_pins(&mut self) {
        for pin in self.pins.iter_mut() {
            pin.set_as_input(Pull::None);
        }
    }

    /// Drives pin `pair` high and sinks the row pins of its lit pixels; every other pin floats.
    fn draw_pair(&mut self, pair: usize) {
        let mut low: u32 = 0;
        for col in [2 * pair, 2 * pair + 1] {
            for y in 0..HEIGHT {
                if self.pixels[y][col] {
                    low |= 1 << row_pin(pair, col, y);
                }
            }
        }

        let drive = if low.count_ones() > STRONG_DRIVE_THRESHOLD {
            OutputDrive::_20mA
        } else {
            OutputDrive::_5mA
        };

        for (i, pin) in self.pins.iter_mut().enumerate() {
            if i == pair {
                pin.set_high();
                pin.set_as_output(drive);
            } else if low & (1 << i) != 0 {
                pin.set_low();
                pin.set_as_output(drive);
            } else {
                pin.set_as_input(Pull::None);
            }
        }
    }
}

/// Pin driven low to light (col, y) while pin `pair` is high, as in the C driver's
/// combine_cols() / led_write2dcol_raw(). Pair 0 swaps the two row-0 pixels; the row
/// index skips over the column pin itself.
fn row_pin(pair: usize, col: usize, y: usize) -> usize {
    let bit = col & 1;
    let b = if pair == 0 && y == 0 {
        1 - bit
    } else {
        2 * y + bit
    };
    b + (b >= pair) as usize
}
