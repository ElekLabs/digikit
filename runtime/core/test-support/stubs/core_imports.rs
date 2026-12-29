//! The core imports (`dkc_*`) that the service file's code names, as host functions: this test binary links no runtime. Every one answers zero, except the two that tests
//! set: the device the file runs as and the module whose code runs (`dkc_module_of` and `dkc_current_source` both name it).
//!
//! A test that needs the runtime's jobs, DSP link or files puts a `FakeCore` behind those imports with `answer_with`; without it they answer zero like the rest.
use core::cell::Cell;
use core::sync::atomic::{AtomicU32, Ordering::SeqCst};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::core_imports::{JobDoneFn, JobStepFn};
use dkrt_abi::dsp::DspState;
use dkrt_abi::link::{LinkResult, Owner, Stream, Ticket};
use dkrt_abi::storage::StatWire;
use dkrt_test_support::FakeCore;

pub static DEVICE: AtomicU32 = AtomicU32::new(0);
pub static RUNNING: AtomicU32 = AtomicU32::new(0);
/// The consumer `dkc_table_consumer` answers for every row (a test says which module leases the rows it reads).
pub static CONSUMER: AtomicU32 = AtomicU32::new(0);

fn answer<T: Copy>(name: &str, zero: T) -> T {
    let set = match name {
        "dkc_device_id" => DEVICE.load(SeqCst),
        "dkc_module_of" | "dkc_current_source" => RUNNING.load(SeqCst),
        "dkc_table_consumer" => CONSUMER.load(SeqCst),
        _ => return zero,
    };
    // both imports return an integer of at most 32 bits, little or big endian: read it back through the integer
    assert!(core::mem::size_of::<T>() <= 4);
    let mut out = zero;
    // SAFETY: `T` is a plain integer of the size checked above; the low bytes of `set` are copied into it
    unsafe {
        let n = core::mem::size_of::<T>();
        let b = set.to_ne_bytes();
        let from = if cfg!(target_endian = "little") {
            0
        } else {
            4 - n
        };
        core::ptr::copy_nonoverlapping(b.as_ptr().add(from), &mut out as *mut T as *mut u8, n);
    }
    out
}

std::thread_local! {
    static CORE: Cell<*const FakeCore> = const { Cell::new(core::ptr::null()) };
}

/// Answers the job, DSP link, loader state and file imports of this thread with `core` until it is dropped.
pub struct Answering<'a>(core::marker::PhantomData<&'a FakeCore>);

impl Drop for Answering<'_> {
    fn drop(&mut self) {
        CORE.with(|c| c.set(core::ptr::null()));
    }
}

#[allow(dead_code)]
pub fn answer_with(core: &FakeCore) -> Answering<'_> {
    CORE.with(|c| c.set(core));
    Answering(core::marker::PhantomData)
}

fn with_core<R>(none: R, f: impl FnOnce(&FakeCore) -> R) -> R {
    // SAFETY: the pointer is set only while its `Answering` borrows the core
    CORE.with(|c| unsafe { c.get().as_ref() }).map_or(none, f)
}

#[no_mangle]
unsafe extern "C" fn dkc_job_post(
    owner: u8,
    step: Option<JobStepFn>,
    done: Option<JobDoneFn>,
    ctx: *mut u8,
) -> i32 {
    with_core(0, |core| core.job_post(owner, step, done, ctx))
}

#[no_mangle]
unsafe extern "C" fn dkc_job_cancel(owner: u8, id: u32) -> i32 {
    with_core(0, |core| core.job_cancel(owner, id))
}

#[no_mangle]
unsafe extern "C" fn dkc_link_submit(
    owner: Owner,
    stream: *const Stream,
    out: *mut Ticket,
) -> bool {
    with_core(false, |core| match core.link_submit(owner, &*stream) {
        Some(ticket) => {
            out.write(ticket);
            true
        }
        None => false,
    })
}

#[no_mangle]
unsafe extern "C" fn dkc_link_result(ticket: *const Ticket) -> LinkResult {
    // SAFETY: zero is a valid result
    with_core(core::mem::zeroed(), |core| core.link_result(ticket.read()))
}

#[no_mangle]
unsafe extern "C" fn dkc_storage_stat(
    root: u32,
    path: *const u8,
    len: u32,
    out: *mut StatWire,
) -> i32 {
    with_core(0, |core| {
        let path = core::slice::from_raw_parts(path, len as usize);
        match core.storage_stat(root, path) {
            Ok(stat) => {
                out.write(StatWire::of(&stat));
                0
            }
            Err(e) => e,
        }
    })
}

#[no_mangle]
unsafe extern "C" fn dkc_storage_stat_head(
    root: u32,
    path: *const u8,
    len: u32,
    out: *mut StatWire,
    head: *mut u8,
) -> i32 {
    with_core(0, |core| {
        let path = core::slice::from_raw_parts(path, len as usize);
        match core.storage_stat_head(root, path, &mut *head.cast::<[u8; 64]>()) {
            Ok((stat, n)) => {
                out.write(StatWire::of(&stat));
                n as i32
            }
            Err(e) => e,
        }
    })
}

#[no_mangle]
extern "C" fn dkc_dsp() -> *mut DspState {
    with_core(core::ptr::null_mut(), |core| core.dsp())
}

macro_rules! stub {
    () => {};
    // the imports written out above
    (fn dkc_dsp($($a:tt)*) -> $ret:ty; $($rest:tt)*) => { stub!($($rest)*); };
    (fn dkc_job_post($($a:tt)*) -> i32; $($rest:tt)*) => { stub!($($rest)*); };
    (fn dkc_job_cancel($($a:tt)*) -> i32; $($rest:tt)*) => { stub!($($rest)*); };
    (fn dkc_link_submit($($a:tt)*) -> bool; $($rest:tt)*) => { stub!($($rest)*); };
    (fn dkc_link_result($($a:tt)*) -> $ret:ty; $($rest:tt)*) => { stub!($($rest)*); };
    (fn dkc_storage_stat($($a:tt)*) -> i32; $($rest:tt)*) => { stub!($($rest)*); };
    (fn dkc_storage_stat_head($($a:tt)*) -> i32; $($rest:tt)*) => { stub!($($rest)*); };
    (fn $name:ident($($arg:ident: $ty:ty),* $(,)?) -> !; $($rest:tt)*) => {
        #[no_mangle]
        extern "C" fn $name($(_: $ty),*) -> ! {
            dkrt_test_support::contract::assert_locked(stringify!($name));
            panic!("the test reached {}", stringify!($name))
        }
        stub!($($rest)*);
    };
    (fn $name:ident($($arg:ident: $ty:ty),* $(,)?) -> $ret:ty; $($rest:tt)*) => {
        #[no_mangle]
        extern "C" fn $name($(_: $ty),*) -> $ret {
            dkrt_test_support::contract::assert_locked(stringify!($name));
            // SAFETY: the imports return integers and pointers, zero is valid
            answer::<$ret>(stringify!($name), unsafe { core::mem::zeroed() })
        }
        stub!($($rest)*);
    };
    (fn $name:ident($($arg:ident: $ty:ty),* $(,)?); $($rest:tt)*) => {
        #[no_mangle]
        extern "C" fn $name($(_: $ty),*) {
            dkrt_test_support::contract::assert_locked(stringify!($name));
        }
        stub!($($rest)*);
    };
}
dkrt_abi::core_imports!(stub);
