//! Hold KEY2 for 2 s to reboot into the WCH USB bootloader (ISP).
//!
//! KEY2 is PB22, the chip's boot pin: the boot ROM enters ISP when it starts with PB22 low. The
//! trick is getting a reset the ROM treats that way. Upstream's long press restarts its app,
//! which faults, and the WCH SDK `HardFault_Handler` then resets the chip. We do the same: blank
//! the panel, execute an illegal instruction, and let `ExceptionHandler` (a port of that SDK
//! handler) reset from trap context while KEY2 is still held. Any real crash now resets too,
//! instead of hanging in qingke-rt's default `loop {}`.
//!
//! Tried and failed: jumping to address 0 (restarts this app, which then hangs in the default
//! handler), `ch58x_hal::soft_reset()` or a watchdog reset from normal code (straight back to
//! the app), and shutdown mode with an RTC or KEY2 wake-up (never wakes; needs the KEY2 + C3
//! recovery).

use ch58x_hal::gpio::{Input, Pull};
use ch58x_hal::peripherals::PB22;

use crate::screen;

/// How long KEY2 must be held, close to the C firmware's ~2.2 s.
const HOLD_MS: u32 = 2000;

pub struct BootKey {
    pin: Input<'static, PB22>,
    held_ms: u32,
}

impl BootKey {
    pub fn new(pin: PB22) -> Self {
        Self {
            pin: Input::new(pin, Pull::Up),
            held_ms: 0,
        }
    }

    /// Call after every `elapsed_ms` of waiting; enters the bootloader once KEY2 has been
    /// held long enough.
    pub fn poll(&mut self, elapsed_ms: u32) {
        if self.pin.is_low() {
            self.held_ms += elapsed_ms;
            if self.held_ms >= HOLD_MS {
                enter_bootloader();
            }
        } else {
            self.held_ms = 0;
        }
    }
}

/// Blank the panel, then trap on an illegal instruction so that `ExceptionHandler` resets the
/// chip while KEY2 is still held.
fn enter_bootloader() -> ! {
    // Dark panel and TMR0 stopped, so nothing is left lit or firing.
    screen::shutdown();
    unsafe { core::arch::asm!("unimp", options(noreturn)) }
}

/// Overrides qingke-rt's `PROVIDE(ExceptionHandler = DefaultExceptionHandler)`, so every trap
/// cause without its own handler ends up here. A port of the WCH SDK `HardFault_Handler`.
#[unsafe(no_mangle)]
extern "C" fn ExceptionHandler() -> ! {
    use ch58x_hal::{pac, with_safe_access};

    let sys = unsafe { &*pac::SYS::PTR };
    ch58x_hal::isp::flash_rom_reset();
    with_safe_access(|| sys.int32k_tune().write(|w| unsafe { w.bits(0xFFFF) }));
    with_safe_access(|| {
        sys.rst_wdog_ctrl()
            .modify(|_, w| w.software_reset().set_bit())
    });
    loop {
        core::hint::spin_loop();
    }
}
