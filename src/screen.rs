use core::cell::RefCell;

use ch58x_hal::gpio::{AnyPin, Flex, OutputDrive, Pull};
use ch58x_hal::interrupt::{Interrupt, TMR0 as TimerIrq};
use ch58x_hal::pac;
use critical_section::Mutex;

pub const WIDTH: usize = 44;
pub const HEIGHT: usize = 11;

const PINS: usize = 23;
const COLUMN_PAIRS: usize = WIDTH / 2;
const STEP_US: u64 = 455;

struct State {
    pins: [Flex<'static, AnyPin>; PINS],
    pixels: [[bool; WIDTH]; HEIGHT],
    pair: usize,
}

static SCREEN: Mutex<RefCell<Option<State>>> = Mutex::new(RefCell::new(None));

/// Starts refreshing the screen from the TMR0 interrupt. Call once, before `set_pixel`.
pub fn init(pins: [Flex<'static, AnyPin>; PINS]) {
    critical_section::with(|cs| {
        *SCREEN.borrow(cs).borrow_mut() = Some(State {
            pins,
            pixels: [[false; WIDTH]; HEIGHT],
            pair: 0,
        });
    });

    let hclk = ch58x_hal::sysctl::clocks().hclk.to_Hz() as u64;
    let tmr = unsafe { &*pac::TMR0::PTR };
    tmr.cnt_end()
        .write(|w| unsafe { w.bits((hclk * STEP_US / 1_000_000) as u32) });
    tmr.ctrl_mod().write(|w| unsafe { w.bits(0x02) });
    tmr.ctrl_mod().write(|w| unsafe { w.bits(0x04) });
    tmr.inter_en()
        .modify(|r, w| unsafe { w.bits(r.bits() | 0x01) });
    unsafe { <TimerIrq as Interrupt>::enable() };
}

pub fn set_pixel(x: usize, y: usize, on: bool) {
    if x < WIDTH && y < HEIGHT {
        critical_section::with(|cs| {
            if let Some(state) = SCREEN.borrow(cs).borrow_mut().as_mut() {
                state.pixels[y][x] = on;
            }
        });
    }
}

pub fn clear() {
    critical_section::with(|cs| {
        if let Some(state) = SCREEN.borrow(cs).borrow_mut().as_mut() {
            state.pixels = [[false; WIDTH]; HEIGHT];
        }
    });
}

#[qingke_rt::interrupt]
fn TMR0() {
    let tmr = unsafe { &*pac::TMR0::PTR };
    tmr.int_flag().write(|w| unsafe { w.bits(0x01) });

    critical_section::with(|cs| {
        if let Some(state) = SCREEN.borrow(cs).borrow_mut().as_mut() {
            state.draw_step();
        }
    });
}

impl State {
    /// Lights the next column pair from the stored pixels. Runs once per timer interrupt.
    fn draw_step(&mut self) {
        let pair = self.pair;
        let mut low = [false; PINS];
        let mut lit = 0;

        for col in [2 * pair, 2 * pair + 1] {
            for y in 0..HEIGHT {
                if self.pixels[y][col] {
                    low[row_pin(pair, col, y)] = true;
                    lit += 1;
                }
            }
        }

        let drive = if lit > 5 {
            OutputDrive::_20mA
        } else {
            OutputDrive::_5mA
        };

        for (i, pin) in self.pins.iter_mut().enumerate() {
            if i == pair {
                pin.set_high();
                pin.set_as_output(drive);
            } else if low[i] {
                pin.set_low();
                pin.set_as_output(drive);
            } else {
                pin.set_as_input(Pull::None);
            }
        }

        self.pair = (pair + 1) % COLUMN_PAIRS;
    }
}

/// Pin that is driven low to light the pixel at (col, y) while column pair `pair` is high.
/// Matches the C driver's combine_cols() and led_write2dcol_raw(), including the swap for the first column pair.
/// The row bit skips over the column pin itself, so the pins above it shift up by one.
fn row_pin(pair: usize, col: usize, y: usize) -> usize {
    let bit = col & 1;
    let b = if pair == 0 && y == 0 {
        1 - bit
    } else {
        2 * y + bit
    };
    if b < pair { b } else { b + 1 }
}
