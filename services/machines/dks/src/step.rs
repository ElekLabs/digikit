//! The firmware side of the FUNC step of machine parameters (`dkrt_svc_machines::step`): the class accessor the service copies a template's row with, and the two entries a
//! value-class row's `std::function` holds, which the firmware's FUNC turn calls: the invoker (`dks_step_invoke`) and the manager (`dks_step_manager`, called only when the
//! firmware copies or destroys the function object). Also `dk_machine_tempo`, the sequencer's tempo for a machine's page.

/// The class row of stock `code` (`cf.param.fn.value_class`), 0 where the accessor is not bound or on the host.
#[no_mangle]
pub unsafe extern "C" fn dks_value_class(code: u32) -> u32 {
    #[cfg(target_arch = "m68k")]
    {
        super::guard::call_if_bound(dkfw::param::value_class as usize, 0, || {
            dkfw::param::value_class(code) as usize as u32
        })
    }
    #[cfg(not(target_arch = "m68k"))]
    {
        let _ = code;
        0
    }
}

/// The invoker of a stepped parameter's class function: `(function object, value, delta, min, max, default)` as `SoundParameterSet` +0x2c and core/plock-class-step call it
/// (C ABI on the stack, the result in d0). The object's data word (+0x34 of the class row) is the service's parameter row.
#[no_mangle]
pub unsafe extern "C" fn dks_step_invoke(
    fnobj: *const u32,
    value: i32,
    delta: i32,
    min: i32,
    max: i32,
    _default: i32,
) -> i32 {
    dkrt_svc_machines::step::invoke(core::ptr::read_volatile(fnobj), value, delta, min, max)
}

/// The manager of the function object, libstdc++'s `(dest, src, op)`: 1 gives the functor's address, 2 copies the data word (a clone); 3 (destroy) and the type query do
/// nothing. Returns false.
#[no_mangle]
pub unsafe extern "C" fn dks_step_manager(dest: *mut u32, src: *const u32, op: u32) -> u32 {
    if op == 1 {
        core::ptr::write_volatile(dest, src as usize as u32);
    } else if op == 2 {
        core::ptr::write_volatile(dest, core::ptr::read_volatile(src));
        core::ptr::write_volatile(dest.add(1), core::ptr::read_volatile(src.add(1)));
    }
    0
}

/// `dk_machine_tempo`: the clock's effective tempo, BPM x 120 (`cf.seq.data.tempo_operand` points at it); 0 where it is not bound.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_machine_tempo() -> u32 {
    #[cfg(target_arch = "m68k")]
    {
        let op = core::ptr::addr_of!(dkfw::seq::TEMPO_OPERAND) as usize;
        if core::hint::black_box(op) == 0 {
            return 0;
        }
        let at = core::ptr::read_volatile(op as *const u32);
        if at == 0 {
            return 0;
        }
        core::ptr::read_volatile(at as usize as *const u32)
    }
    #[cfg(not(target_arch = "m68k"))]
    {
        0
    }
}
