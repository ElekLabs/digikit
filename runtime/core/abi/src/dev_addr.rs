//! `DevAddr`: an address in the device's 32-bit space (RAM, code, MMIO, firmware tables) as its own type, so that a host pointer cannot pass for one.
//!
//! On the device (`target_pointer_width = "32"`) a `DevAddr` is the pointer value and `ptr`, `of_ptr` and `of_fn` are plain casts: the type adds no code. On the host a pointer is 64
//! bits wide, so the conversions go through the `AddressSpace` that a test installed (`with_space`): `of_ptr`, `of_static` and `of_fn`/`of_code` give the device address of a host object or function, `ptr` gives the host
//! pointer of a mapped device address. An address that no mapping covers panics with the address, and so does a conversion on a thread with no space installed. `ptr` gives a
//! pointer, so the caller keeps its own access kind (plain or volatile); `mem::read32`, `write32` and `call_at` are the one access path.

/// The device's 32-bit address of memory or code.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct DevAddr(u32);

impl DevAddr {
    /// The address 0: no object (a table word that nobody bound).
    pub const NULL: DevAddr = DevAddr(0);

    /// The device address with the value `a`.
    #[inline(always)]
    pub const fn new(a: u32) -> DevAddr {
        DevAddr(a)
    }

    /// The value of the address.
    #[inline(always)]
    pub const fn get(self) -> u32 {
        self.0
    }

    #[inline(always)]
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }

    /// The address `n` bytes on.
    #[inline(always)]
    pub const fn add(self, n: u32) -> DevAddr {
        DevAddr(self.0.wrapping_add(n))
    }
}

#[cfg(target_pointer_width = "32")]
impl DevAddr {
    /// The device address of the object `p` points to.
    #[inline(always)]
    pub fn of_ptr<T>(p: *const T) -> DevAddr {
        DevAddr(p as u32)
    }

    /// The device address of the static or other memory of the image that no object owns (`.bss` and `.data` of a service file, a linker symbol): on the device the pointer value, as
    /// `of_ptr`.
    #[inline(always)]
    pub fn of_static<T>(p: *const T) -> DevAddr {
        DevAddr(p as u32)
    }

    /// The device address of the slice `s` of the image, as `of_static` for the whole extent of `s`.
    #[inline(always)]
    pub fn of_static_slice<T>(s: *const [T]) -> DevAddr {
        DevAddr(s as *const T as u32)
    }

    /// The device address of the function whose code address is `f` (`f as usize`).
    #[inline(always)]
    pub fn of_fn(f: usize) -> DevAddr {
        DevAddr(f as u32)
    }

    /// The pointer to the object at this address; the caller reads or writes it in its own way.
    #[inline(always)]
    pub fn ptr<T>(self) -> *mut T {
        self.0 as usize as *mut T
    }

    /// The device address that module code passed as a pointer argument of the C ABI (`dk_service_declare_*`, a glyph, a callback's argument): the module runs in the device's space,
    /// so the pointer value is the address. A host function a service compiled for the host passes is converted by its caller (`of_code`) before it crosses the ABI.
    #[inline(always)]
    pub fn of_abi_addr<T>(p: *const T) -> DevAddr {
        DevAddr(p as u32)
    }
}

#[cfg(not(target_pointer_width = "32"))]
mod host {
    extern crate std;
    use super::DevAddr;
    use core::cell::{Cell, RefCell};
    use core::marker::PhantomData;
    use std::rc::Rc;
    use std::vec::Vec;

    /// The host's map between device addresses and host memory and code.
    pub trait AddressSpace {
        /// The device address of the host object at `p`.
        fn of_host(&self, p: *const u8) -> Option<u32>;
        /// The device address of the host static at `p`, `len` bytes: the one it has, or a new one (a static lives as long as the program, so it may be placed on first use).
        fn of_host_static(&self, p: *const u8, len: usize) -> u32;
        /// The device address of the host function at `f`.
        fn of_host_fn(&self, f: usize) -> u32;
        /// The host pointer of the device address `a`, or `None` when no mapping covers it.
        fn to_host(&self, a: u32) -> Option<*mut u8>;
        /// The host function at the device address `a`, or `None` when none was interned.
        fn to_host_fn(&self, a: u32) -> Option<usize>;
    }

    /// An installed space: borrowed for a scope (`install`), or shared with its guard (`install_shared`, for a space that lives as long as its guard and no longer than the thread).
    #[derive(Clone)]
    enum Installed {
        Borrowed(*const dyn AddressSpace),
        Shared(Rc<dyn AddressSpace>),
    }

    std::thread_local! {
        /// The spaces of this thread, the newest last (each cargo test runs on its own thread, so tests do not see each other's spaces). A conversion asks the newest.
        static SPACES: RefCell<Vec<(u64, Installed)>> = const { RefCell::new(Vec::new()) };
        static NEXT_ID: Cell<u64> = const { Cell::new(0) };
    }

    /// The installed space of this thread until dropped. It borrows the space (`install`) or shares it (`install_shared`), so it cannot outlive it. Each guard removes its own
    /// entry, so guards may drop in any order (a fake core that lives as long as its test installs one; two cores of a test drop in the order the test says); the newest space
    /// still installed answers. The list is the thread's, so the guard is `!Send`: it cannot be dropped on another thread, where it would leave its entry behind.
    pub struct SpaceGuard<'a> {
        id: u64,
        _space: PhantomData<(&'a dyn AddressSpace, *const ())>,
    }

    impl Drop for SpaceGuard<'_> {
        fn drop(&mut self) {
            // a guard held by a thread-local drops while the thread ends, when the list may be gone already
            let _ = SPACES.try_with(|s| s.borrow_mut().retain(|(id, _)| *id != self.id));
        }
    }

    fn push(space: Installed) -> u64 {
        let id = NEXT_ID.with(|n| {
            n.set(n.get() + 1);
            n.get()
        });
        SPACES.with(|s| s.borrow_mut().push((id, space)));
        id
    }

    /// Make `space` this thread's address space until the guard drops; installs nest.
    pub fn install(space: &dyn AddressSpace) -> SpaceGuard<'_> {
        // SAFETY: the transmute only erases the borrow's lifetime. The guard carries the borrow (`'a`), so `space` outlives it, and the guard removes its entry when it drops, so the
        // stored pointer never outlives `space`.
        let erased: *const dyn AddressSpace =
            unsafe { core::mem::transmute::<&dyn AddressSpace, &'static dyn AddressSpace>(space) };
        SpaceGuard {
            id: push(Installed::Borrowed(erased)),
            _space: PhantomData,
        }
    }

    /// Make `space` this thread's address space until the guard drops, and keep it alive until then: for an owner that holds the space and its guard together (a fake core).
    pub fn install_shared(space: Rc<dyn AddressSpace>) -> SpaceGuard<'static> {
        SpaceGuard {
            id: push(Installed::Shared(space)),
            _space: PhantomData,
        }
    }

    /// Run `body` with `space` as this thread's address space, then take it away again (also when `body` unwinds); calls nest.
    pub fn with_space<R>(space: &dyn AddressSpace, body: impl FnOnce() -> R) -> R {
        let _guard = install(space);
        body()
    }

    /// Run `f` on the installed space, or give `None` when this thread installed none.
    fn current<R>(f: impl FnOnce(&dyn AddressSpace) -> R) -> Option<R> {
        // the entry is copied out so that `f` may install or read spaces itself
        let newest = SPACES.with(|s| s.borrow().last().map(|(_, e)| e.clone()))?;
        Some(match newest {
            // SAFETY: `install` stored the pointer and its guard keeps the space alive until the entry is removed.
            Installed::Borrowed(p) => f(unsafe { &*p }),
            Installed::Shared(s) => f(&*s),
        })
    }

    impl DevAddr {
        /// The device address of the object `p` points to.
        #[inline(always)]
        pub fn of_ptr<T>(p: *const T) -> DevAddr {
            if p.is_null() {
                return DevAddr::NULL;
            }
            match current(|s| s.of_host(p as *const u8)) {
                Some(Some(a)) => DevAddr(a),
                Some(None) => panic!("host pointer {:#x} is in no mapped range", p as usize),
                None => panic!(
                    "DevAddr::of_ptr({:#x}) on a host thread with no address space installed",
                    p as usize
                ),
            }
        }

        /// The device address of a static of the image (`.bss`, `.data`, a linker symbol), which no object owns: the address the space has for it, or a new one on its first use (a
        /// static lives as long as the program, so placing it cannot leave a stale mapping). A pointer to anything else goes through `of_ptr`, which refuses what nobody placed.
        #[inline(always)]
        pub fn of_static<T>(p: *const T) -> DevAddr {
            if p.is_null() {
                return DevAddr::NULL;
            }
            match current(|s| s.of_host_static(p as *const u8, core::mem::size_of::<T>())) {
                Some(a) => DevAddr(a),
                None => panic!(
                    "DevAddr::of_static({:#x}) on a host thread with no address space installed",
                    p as usize
                ),
            }
        }

        /// The device address of the slice `s`, as `of_static` for the whole extent of `s`.
        #[inline(always)]
        pub fn of_static_slice<T>(s: *const [T]) -> DevAddr {
            match current(|sp| sp.of_host_static(s as *const u8, s.len() * core::mem::size_of::<T>())) {
                Some(a) => DevAddr(a),
                None => panic!(
                    "DevAddr::of_static_slice({:#x}) on a host thread with no address space installed",
                    s as *const u8 as usize
                ),
            }
        }

        /// The device address of the function whose code address is `f` (`f as usize`).
        #[inline(always)]
        pub fn of_fn(f: usize) -> DevAddr {
            if f == 0 {
                return DevAddr::NULL;
            }
            match current(|s| s.of_host_fn(f)) {
                Some(a) => DevAddr(a),
                None => panic!(
                    "DevAddr::of_fn({f:#x}) on a host thread with no address space installed"
                ),
            }
        }

        /// The device address that module code passed as a pointer argument of the C ABI (`dk_service_declare_*`, a glyph, a callback's argument): the pointer's value is the
        /// address. A value wider than 32 bits is a host pointer or function, which is no device address: it panics. The caller that holds a host function converts it with `of_code`
        /// first.
        #[inline(always)]
        pub fn of_abi_addr<T>(p: *const T) -> DevAddr {
            match u32::try_from(p as usize) {
                Ok(a) => DevAddr(a),
                Err(_) => panic!(
                    "DevAddr::of_abi_addr({:#x}): a host pointer passed as a device address; convert a function with DevAddr::of_code and an object with of_ptr",
                    p as usize
                ),
            }
        }

        /// The pointer to the object at this address. It is `*mut T` for reads too: the caller keeps its own access kind (plain or volatile). The address 0 is the null pointer. An unmapped address panics.
        #[inline(always)]
        pub fn ptr<T>(self) -> *mut T {
            if self.0 == 0 {
                return core::ptr::null_mut();
            }
            match current(|s| s.to_host(self.0)) {
                Some(Some(p)) => p as *mut T,
                Some(None) => panic!("device address {:#010x} is not mapped", self.0),
                None => panic!(
                    "DevAddr::ptr({:#010x}) on a host thread with no address space installed",
                    self.0
                ),
            }
        }

        /// The code address of the host function that the word `word` names in the installed space, for `dev_fn!`: a word wider than 32 bits is a host pointer, which is no device
        /// address, and the word 0 or an address that is no interned function is an error of the test: all panic. With `null_ok` the word 0 gives 0 (`dev_fn_or_none!`).
        #[doc(hidden)]
        pub fn host_code(word: usize, null_ok: bool) -> usize {
            if word == 0 && null_ok {
                return 0;
            }
            assert!(word != 0, "dev_fn! on the address 0: no function is bound");
            match u32::try_from(word) {
                Ok(a) => DevAddr(a).code_addr(),
                Err(_) => panic!(
                    "dev_fn!({word:#x}): a host pointer passed as a device address; name a host function with DevAddr::of_code"
                ),
            }
        }

        /// The code address of the function at this address (0 for `NULL`). An address that is no interned function panics.
        #[inline(always)]
        fn code_addr(self) -> usize {
            if self.0 == 0 {
                return 0;
            }
            match current(|s| s.to_host_fn(self.0)) {
                Some(Some(f)) => f,
                Some(None) => panic!("device address {:#010x} is no function", self.0),
                None => panic!(
                    "DevAddr::code_addr({:#010x}) on a host thread with no address space installed",
                    self.0
                ),
            }
        }
    }
}

#[cfg(not(target_pointer_width = "32"))]
pub use host::{install, install_shared, with_space, AddressSpace, SpaceGuard};

impl DevAddr {
    /// The device address of the function `f` points to (`dks_knob as *const ()`): the one way to take the address of a function without an integer cast.
    #[inline(always)]
    pub fn of_code(f: *const ()) -> DevAddr {
        DevAddr::of_fn(f as usize)
    }
}

/// The function at the device address `$word` (a `u32` or `usize` word of a module's table or an adapter entry, or `DevAddr::get()`), as the function pointer type the context asks
/// for: the one way to turn an address into something callable, with no integer `transmute` at the caller. On the device the word is the code address and the expansion is that one
/// `transmute`, a macro and not a function so that the code of the caller is the code it had (a generic function moved the register allocation of the runtime objects). On the host
/// the word is looked up in the installed space (`host_code`): an address that is no interned function, 0 included, panics.
///
/// # Safety
/// The context is `unsafe`: the type is the signature of the code at the address, and the address is not 0.
#[macro_export]
macro_rules! dev_fn {
    ($word:expr) => {{
        #[cfg(target_pointer_width = "32")]
        let code: usize = ($word) as usize;
        #[cfg(not(target_pointer_width = "32"))]
        let code: usize = $crate::dev_addr::DevAddr::host_code(($word) as usize, false);
        core::mem::transmute(code)
    }};
}

/// As `dev_fn!`, an `Option` of the function that is `None` for the word 0 (a word nobody bound).
#[macro_export]
macro_rules! dev_fn_or_none {
    ($word:expr) => {{
        #[cfg(target_pointer_width = "32")]
        let code: usize = ($word) as usize;
        #[cfg(not(target_pointer_width = "32"))]
        let code: usize = $crate::dev_addr::DevAddr::host_code(($word) as usize, true);
        core::mem::transmute(code)
    }};
}

/// The address of a function, kept as a runtime value (`black_box`): the compiler may not assume which function a stored pointer names.
#[inline(always)]
pub fn fn_addr(f: unsafe extern "C" fn()) -> usize {
    core::hint::black_box(f as *const () as usize)
}
