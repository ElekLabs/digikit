//! The C interface of mantra's script interpreter (`src/c/generator/script_vm.h`).
//! All tracks use one interpreter.
#![no_std]

mod interpreter;

pub use interpreter::{script_vm_describe, script_vm_start, script_vm_step};

#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
