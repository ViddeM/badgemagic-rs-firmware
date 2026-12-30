use ch58x_hal::gpio::{Flex, Input, Pull};
use ch58x_hal::interrupt::{Interrupt, TMR0 as TimerIrq};
use ch58x_hal::pac::gpioa::RegisterBlock;
use ch58x_hal::Peripherals;

use crate::screen;

const PA_MASK: u32 = 0x0000_ffff;
const PB_MASK: u32 = 0x00ff_ffff;

// Sets pins to input with a pull-down (pull_down) or pull-up (!pull_down).
fn set_input_pull(rb: &RegisterBlock, mask: u32, pull_down: bool) {
    unsafe {
        rb.dir().modify(|r, w| w.bits(r.bits() & !mask));
        if pull_down {
            rb.pu().modify(|r, w| w.bits(r.bits() & !mask));
            rb.pd_drv().modify(|r, w| w.bits(r.bits() | mask));
        } else {
            rb.pu().modify(|r, w| w.bits(r.bits() | mask));
            rb.pd_drv().modify(|r, w| w.bits(r.bits() & !mask));
        }
    }
}

fn clear_pulls(rb: &RegisterBlock, mask: u32) {
    unsafe {
        rb.pu().modify(|r, w| w.bits(r.bits() & !mask));
        rb.pd_drv().modify(|r, w| w.bits(r.bits() & !mask));
    }
}

// Pin levels for PA0..PA15 (bits 0..15) then PB0..PB23 (bits 16..39).
fn read_levels(pa: &RegisterBlock, pb: &RegisterBlock) -> u64 {
    let a = (pa.pin().read().bits() & PA_MASK) as u64;
    let b = (pb.pin().read().bits() & PB_MASK) as u64;
    a | (b << 16)
}

// Reads every GPIO pin twice with the matrix scan paused: once with a pull-down, once with a
// pull-up. Returns (pull-down levels, pull-up levels) in the layout of read_levels().
fn sweep() -> (u64, u64) {
    let pa = unsafe { &*ch58x_hal::pac::GPIOA::PTR };
    let pb = unsafe { &*ch58x_hal::pac::GPIOB::PTR };

    <TimerIrq as Interrupt>::disable();

    set_input_pull(pa, PA_MASK, true);
    set_input_pull(pb, PB_MASK, true);
    let down = read_levels(pa, pb);

    set_input_pull(pa, PA_MASK, false);
    set_input_pull(pb, PB_MASK, false);
    let up = read_levels(pa, pb);

    clear_pulls(pa, PA_MASK);
    clear_pulls(pb, PB_MASK);

    unsafe { <TimerIrq as Interrupt>::enable() };

    (down, up)
}

// Pin sweep. Row 10 (top): pixel (i,10) is lit when pin i reads high with a pull-down.
// Row 9: pixel (i,9) is lit when pin i reads high with a pull-up. Pins are numbered PA0..PA15
// as columns 0..15, then PB0..PB23 as columns 16..39.
pub fn run(p: Peripherals) -> ! {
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

    screen::init(pins);

    loop {
        let (down, up) = sweep();
        for i in 0..40 {
            screen::set_pixel(i, 10, down & (1 << i) != 0);
            screen::set_pixel(i, 9, up & (1 << i) != 0);
        }

        ch58x_hal::delay_ms(500);
    }
}

// Reads one PB pin (bit mask) five ways: driven high, driven low, pulled up, pulled down, floating.
// Drives low through OUT, as the C driver's full-register writes do.
fn readback(pb: &RegisterBlock, bit: u32) -> [bool; 5] {
    let mut levels = [false; 5];

    unsafe {
        pb.pu().modify(|r, w| w.bits(r.bits() & !bit));
        pb.pd_drv().modify(|r, w| w.bits(r.bits() & !bit));
        pb.dir().modify(|r, w| w.bits(r.bits() | bit));
        pb.out().modify(|r, w| w.bits(r.bits() | bit));
    }
    ch58x_hal::delay_ms(1);
    levels[0] = pb.pin().read().bits() & bit != 0;

    unsafe {
        pb.out().modify(|r, w| w.bits(r.bits() & !bit));
    }
    ch58x_hal::delay_ms(1);
    levels[1] = pb.pin().read().bits() & bit != 0;

    unsafe {
        pb.dir().modify(|r, w| w.bits(r.bits() & !bit));
        pb.pu().modify(|r, w| w.bits(r.bits() | bit));
        pb.pd_drv().modify(|r, w| w.bits(r.bits() & !bit));
    }
    ch58x_hal::delay_ms(1);
    levels[2] = pb.pin().read().bits() & bit != 0;

    unsafe {
        pb.pu().modify(|r, w| w.bits(r.bits() & !bit));
        pb.pd_drv().modify(|r, w| w.bits(r.bits() | bit));
    }
    ch58x_hal::delay_ms(1);
    levels[3] = pb.pin().read().bits() & bit != 0;

    unsafe {
        pb.pd_drv().modify(|r, w| w.bits(r.bits() & !bit));
    }
    ch58x_hal::delay_ms(1);
    levels[4] = pb.pin().read().bits() & bit != 0;

    levels
}

// Mimics the C driver's power_init(), which floats every port B pin.
fn float_port_b(pb: &RegisterBlock) {
    unsafe {
        pb.pu().modify(|r, w| w.bits(r.bits() & !PB_MASK));
        pb.pd_drv().modify(|r, w| w.bits(r.bits() & !PB_MASK));
        pb.dir().modify(|r, w| w.bits(r.bits() & !PB_MASK));
    }
}

// x 0..7 are PB16..PB23. Row 6 is PU, row 4 is PD_DRV, row 2 is DIR. Lit means set.
fn show_pb_regs(pu: u32, pd: u32, dir: u32) {
    screen::clear();
    for x in 0..8 {
        let bit = 16 + x;
        screen::set_pixel(x, 6, (pu >> bit) & 1 != 0);
        screen::set_pixel(x, 4, (pd >> bit) & 1 != 0);
        screen::set_pixel(x, 2, (dir >> bit) & 1 != 0);
    }
}

// Row 10 is the PB23 readback, rows 6 and 4 are the PB22 and PB21 controls.
// Row 8 is lit at x 0..4 as a label. Tests, by x: 0 driven high, 1 driven low,
// 2 pulled up, 3 pulled down, 4 floating. Lit means the pin read high.
fn show_readback(rows: [[bool; 5]; 3]) {
    screen::clear();
    for x in 0..5 {
        screen::set_pixel(x, 8, true);
        screen::set_pixel(x, 10, rows[0][x]);
        screen::set_pixel(x, 6, rows[1][x]);
        screen::set_pixel(x, 4, rows[2][x]);
    }
}

// Drives high and low at 20 mA, the strong drive the C scan uses for busy columns.
// Returns [driven high reads high, driven low reads high].
fn strong_levels(pb: &RegisterBlock, bit: u32) -> [bool; 2] {
    let mut levels = [false; 2];

    unsafe {
        pb.pu().modify(|r, w| w.bits(r.bits() & !bit));
        pb.pd_drv().modify(|r, w| w.bits(r.bits() | bit));
        pb.dir().modify(|r, w| w.bits(r.bits() | bit));
        pb.out().modify(|r, w| w.bits(r.bits() | bit));
    }
    ch58x_hal::delay_ms(1);
    levels[0] = pb.pin().read().bits() & bit != 0;

    unsafe {
        pb.out().modify(|r, w| w.bits(r.bits() & !bit));
    }
    ch58x_hal::delay_ms(1);
    levels[1] = pb.pin().read().bits() & bit != 0;

    levels
}

// Same layout as show_readback. x0 is driven high at 20 mA, x1 is driven low at 20 mA.
fn show_strong(rows: [[bool; 2]; 3]) {
    screen::clear();
    for x in 0..2 {
        screen::set_pixel(x, 8, true);
        screen::set_pixel(x, 10, rows[0][x]);
        screen::set_pixel(x, 6, rows[1][x]);
        screen::set_pixel(x, 4, rows[2][x]);
    }
}

// Counts how many of n samples read high, one per millisecond. The scan is running, so this
// shows whether the pin follows the drive during the scan.
fn sample_high(pb: &RegisterBlock, bit: u32, n: u32) -> u32 {
    let mut high = 0;
    for _ in 0..n {
        if pb.pin().read().bits() & bit != 0 {
            high += 1;
        }
        ch58x_hal::delay_ms(1);
    }
    high
}

// Row 6 is the PB23 share of high samples, row 4 is the PB21 control. Bar length is the share
// out of the panel width.
fn show_bars(pb23_high: u32, pb21_high: u32, n: u32) {
    screen::clear();
    let width = screen::WIDTH as u32;
    for x in 0..(pb23_high * width / n) as usize {
        screen::set_pixel(x, 6, true);
    }
    for x in 0..(pb21_high * width / n) as usize {
        screen::set_pixel(x, 4, true);
    }
}

// Pages, each advanced with KEY2: the port B pull and direction registers as they were at reset,
// the readback after floating port B, the 20 mA readback, and the scan sampling. Then KEY2 steps
// through each column and each row, one at a time.
pub fn pb23(p: Peripherals) -> ! {
    let pb = unsafe { &*ch58x_hal::pac::GPIOB::PTR };
    let (pu, pd, dir) = (
        pb.pu().read().bits(),
        pb.pd_drv().read().bits(),
        pb.dir().read().bits(),
    );
    float_port_b(pb);
    let rows = [
        readback(pb, 1 << 23),
        readback(pb, 1 << 22),
        readback(pb, 1 << 21),
    ];
    let strong = [
        strong_levels(pb, 1 << 23),
        strong_levels(pb, 1 << 22),
        strong_levels(pb, 1 << 21),
    ];
    let key2 = Input::new(p.PB22, Pull::Up);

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

    screen::init(pins);

    loop {
        show_pb_regs(pu, pd, dir);
        while key2.is_high() {}
        while key2.is_low() {}

        show_readback(rows);
        while key2.is_high() {}
        while key2.is_low() {}

        show_strong(strong);
        while key2.is_high() {}
        while key2.is_low() {}

        let high23 = sample_high(pb, 1 << 23, 500);
        let high21 = sample_high(pb, 1 << 21, 500);
        show_bars(high23, high21, 500);
        while key2.is_high() {}
        while key2.is_low() {}

        for c in 0..screen::WIDTH {
            screen::clear();
            for y in 0..screen::HEIGHT {
                screen::set_pixel(c, y, true);
            }
            while key2.is_high() {}
            while key2.is_low() {}
        }

        for r in 0..screen::HEIGHT {
            screen::clear();
            for x in 0..screen::WIDTH {
                screen::set_pixel(x, r, true);
            }
            while key2.is_high() {}
            while key2.is_low() {}
        }
    }
}

const PIN_CONFIG: *mut u32 = 0x4000_1018 as *mut u32;
const RB_TMR_OUT_EN: u8 = 0x08;

// Whether PB pin `bit` follows the drive: driven high reads high and driven low reads low.
fn follows(pb: &RegisterBlock, bit: u32) -> bool {
    let levels = readback(pb, bit);
    levels[0] && !levels[1]
}

// Page 1 is the register state: row 10 is R32_PIN_CONFIG bits 0..15, row 8 is bits 16..31,
// row 6 is the TMR0 mode byte bits 0..7. Page 2 is the result, with PB23 under each bit set alone:
// row 8 is bits 0..15, row 6 is bits 16..31, row 4 x0 is TMR0 output enable, row 2 x0 is PB23
// with nothing set, row 0 x0 is the PB21 control.
pub fn pb23_bits(p: Peripherals) -> ! {
    let pb = unsafe { &*ch58x_hal::pac::GPIOB::PTR };
    let tmr = unsafe { &*ch58x_hal::pac::TMR0::PTR };
    let config = unsafe { core::ptr::read_volatile(PIN_CONFIG) };
    let tmr_ctrl = tmr.ctrl_mod().read().bits();
    float_port_b(pb);

    let mut per_bit = [false; 32];
    for bit in 0..32 {
        unsafe { core::ptr::write_volatile(PIN_CONFIG, config | (1 << bit)) };
        per_bit[bit] = follows(pb, 1 << 23);
    }
    unsafe { core::ptr::write_volatile(PIN_CONFIG, config) };

    let baseline = follows(pb, 1 << 23);
    let control = follows(pb, 1 << 21);

    tmr.ctrl_mod()
        .write(|w| unsafe { w.bits(tmr_ctrl | RB_TMR_OUT_EN) });
    let tmr_out = follows(pb, 1 << 23);
    tmr.ctrl_mod().write(|w| unsafe { w.bits(tmr_ctrl) });

    let key2 = Input::new(p.PB22, Pull::Up);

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

    screen::init(pins);

    loop {
        show_bits_state(config, tmr_ctrl);
        while key2.is_high() {}
        while key2.is_low() {}

        show_bits_result(&per_bit, baseline, control, tmr_out);
        while key2.is_high() {}
        while key2.is_low() {}
    }
}

fn show_bits_state(config: u32, tmr_ctrl: u8) {
    screen::clear();
    for x in 0..16 {
        screen::set_pixel(x, 10, (config >> x) & 1 != 0);
        screen::set_pixel(x, 8, (config >> (16 + x)) & 1 != 0);
    }
    for x in 0..8 {
        screen::set_pixel(x, 6, (tmr_ctrl >> x) & 1 != 0);
    }
}

fn show_bits_result(per_bit: &[bool; 32], baseline: bool, control: bool, tmr_out: bool) {
    screen::clear();
    for x in 0..16 {
        screen::set_pixel(x, 8, per_bit[x]);
        screen::set_pixel(x, 6, per_bit[16 + x]);
    }
    screen::set_pixel(0, 4, tmr_out);
    screen::set_pixel(0, 2, baseline);
    screen::set_pixel(0, 0, control);
}
