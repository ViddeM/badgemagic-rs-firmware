use core::cell::RefCell;

use ch58x_hal::gpio::{AnyPin, Flex, OutputDrive, Pull};
use ch58x_hal::interrupt::{Interrupt, TMR0 as TimerIrq};
use ch58x_hal::pac;
use critical_section::Mutex;

/// Panel size in LEDs: 44 columns by 11 rows.
pub const WIDTH: usize = 44;
pub const HEIGHT: usize = 11;

/// GPIO pins that drive the matrix.
const PINS: usize = 23;
/// Each scan step lights two columns, so a frame is 22 pairs.
const COLUMN_PAIRS: usize = WIDTH / 2;
/// Each column pair gets 4 timer ticks: one lit tick, then three with every pin released.
const TICKS_PER_PAIR: usize = 4;
const TICKS_PER_FRAME: usize = COLUMN_PAIRS * TICKS_PER_PAIR;
/// Timer ticks per second, so one tick is 250 µs. Same as the C driver's FREQ_SYS / 2000 / 2.
const TICKS_PER_SEC: u64 = 4_000;

/// TMR0 control bits, as in the C driver's TMR0_TimerInit. Clear the counter first, then start it.
const TMR0_CTRL_CLEAR: u8 = 0x02;
const TMR0_CTRL_COUNT_EN: u8 = 0x04;
/// TMR0 interrupt bit for the end of each count cycle.
const TMR0_IT_CYC_END: u8 = 0x01;
/// Above this many lit pixels in one column pair, use 20 mA drive.
const STRONG_DRIVE_THRESHOLD: usize = 5;

/// Shared display state. Lives in a static so the timer interrupt can reach it.
struct State {
    pins: [Flex<'static, AnyPin>; PINS],
    /// Pixel buffer, written by `set_pixel` and read by each scan step.
    pixels: [[bool; WIDTH]; HEIGHT],
    /// Position in the frame, 0..TICKS_PER_FRAME. Selects the column pair and whether it is lit.
    tick: usize,
}

static SCREEN: Mutex<RefCell<Option<State>>> = Mutex::new(RefCell::new(None));

/// Initializes the screen and starts refreshing the screen from the TMR0 interrupt.
pub fn init(pins: [Flex<'static, AnyPin>; PINS]) {
    // Store the pins and a blank buffer where the interrupt can find them.
    critical_section::with(|cs| {
        *SCREEN.borrow(cs).borrow_mut() = Some(State {
            pins,
            pixels: [[false; WIDTH]; HEIGHT],
            tick: 0,
        });
    });

    // Program TMR0 to fire every tick, counting at the system clock.
    let hclk = ch58x_hal::sysctl::clocks().hclk.to_Hz() as u64;
    let tmr = unsafe { &*pac::TMR0::PTR };
    tmr.cnt_end()
        .write(|w| unsafe { w.bits((hclk / TICKS_PER_SEC) as u32) });
    tmr.ctrl_mod().write(|w| unsafe { w.bits(TMR0_CTRL_CLEAR) });
    tmr.ctrl_mod()
        .write(|w| unsafe { w.bits(TMR0_CTRL_COUNT_EN) });
    tmr.inter_en()
        .modify(|r, w| unsafe { w.bits(r.bits() | TMR0_IT_CYC_END) });
    unsafe { <TimerIrq as Interrupt>::enable() };
}

/// Sets one pixel. Coordinates outside the panel are ignored. Takes effect on the next scan.
pub fn set_pixel(x: usize, y: usize, on: bool) {
    if x >= WIDTH || y >= HEIGHT {
        return;
    }

    critical_section::with(|cs| {
        if let Some(state) = SCREEN.borrow(cs).borrow_mut().as_mut() {
            state.pixels[y][x] = on;
        }
    });
}

/// Turns every pixel off.
pub fn clear() {
    critical_section::with(|cs| {
        if let Some(state) = SCREEN.borrow(cs).borrow_mut().as_mut() {
            state.pixels = [[false; WIDTH]; HEIGHT];
        }
    });
}

/// Runs every tick. Acknowledges the interrupt, then advances the scan.
#[qingke_rt::interrupt]
fn TMR0() {
    let tmr = unsafe { &*pac::TMR0::PTR };
    tmr.int_flag().write(|w| unsafe { w.bits(TMR0_IT_CYC_END) });

    critical_section::with(|cs| {
        if let Some(state) = SCREEN.borrow(cs).borrow_mut().as_mut() {
            state.scan_tick();
        }
    });
}

impl State {
    /// First tick of a pair lights it. The other three release every pin, as the C driver does at brightness 0.
    fn scan_tick(&mut self) {
        let pair = self.tick / TICKS_PER_PAIR;
        if self.tick % TICKS_PER_PAIR == 0 {
            self.draw_pair(pair);
        } else {
            self.release_all();
        }

        self.tick = (self.tick + 1) % TICKS_PER_FRAME;
    }

    /// Lights column pair `pair` from the stored pixels.
    fn draw_pair(&mut self, pair: usize) {
        let mut low = [false; PINS];
        let mut lit = 0;

        // Find which row pins must sink current for the two columns in this pair.
        for col in [2 * pair, 2 * pair + 1] {
            for y in 0..HEIGHT {
                if self.pixels[y][col] {
                    low[row_pin(pair, col, y)] = true;
                    lit += 1;
                }
            }
        }

        // Many lit pixels need more current, so switch to the stronger drive.
        let drive = if lit > STRONG_DRIVE_THRESHOLD {
            OutputDrive::_20mA
        } else {
            OutputDrive::_5mA
        };

        // One pin drives high (the column), the sunk row pins drive low, and every other pin floats.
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
    }

    /// Floats every pin, so no LED is lit.
    fn release_all(&mut self) {
        for pin in self.pins.iter_mut() {
            pin.set_as_input(Pull::None);
        }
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
    if b < pair {
        b
    } else {
        b + 1
    }
}
