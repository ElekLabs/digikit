//! The FUNC step of a machine parameter (`dk_param_coarse`, `dk_param_snap`, `dk_param_step`), its fine plain turn (`dk_param_fine`) and its plain-turn function
//! (`dk_param_plain`): what the builder keeps, what `apply`
//! puts into the parameter's own value-class object, and the step the firmware's FUNC turn calls (docs/plans/machine-param-step-and-tempo.md section 1).
//!
//! A parameter code answers `cf.param.fn.value_class` with its template's class row (core/rows `pf_t2`), whose step function (`std::function` at +0x34) the FUNC turn calls
//! (`SoundParameterSet` +0x2c; with a trig held or TRK, core/plock-class-step's hooks). For a parameter with a step `apply` copies the template's row into an object of this
//! service, points its step function at `invoke` (dks/src/step.rs) and gives core/rows the object as the code's class: one jump per turn event, in the turn's direction.

/// The most points of `dk_param_snap` (`DK_PARAM_SNAPS`).
pub const SNAPS: usize = 8;

/// No FUNC step: the template's class (FUNC + turn sets the default).
pub const KIND_NONE: u8 = 0;
/// `dk_param_coarse`: `coarse` raw per event.
pub const KIND_COARSE: u8 = 1;
/// `dk_param_snap`: the next of `points` (raw).
pub const KIND_SNAP: u8 = 2;
/// `dk_param_step`: the module's function `f(arg, raw, delta)`.
pub const KIND_FN: u8 = 3;

/// The class row's second functor word (+0x38) of a parameter with a plain-turn function: core/plock-class-step's plain-turn hooks call the invoker for a plain
/// turn only where they find it ("dkpl"; not a firmware address, so no stock functor holds it).
pub const PLAIN_MARK: u32 = 0x646b_706c;
/// Or-ed into the data word of the function object the plain-turn hooks pass to the invoker: a plain turn, not a FUNC step.
pub const PLAIN_BIT: u32 = 0x8000_0000;

/// The FUNC step and the plain turn of one parameter. Values are raw (unit * 256).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub kind: u8,
    /// `dk_param_fine`: the plain turn takes the TUNE row's fine encoder steps
    pub fine: bool,
    pub n: u8,
    pub coarse: i32,
    pub points: [i32; SNAPS],
    /// `KIND_FN`: the module's function and its argument (addresses)
    pub f: u32,
    pub arg: u32,
    /// `dk_param_plain`: the module's plain-turn function and its argument (addresses; 0: a plain turn adds and clamps)
    pub pf: u32,
    pub parg: u32,
}

pub const STEP0: Step = Step {
    kind: KIND_NONE,
    fine: false,
    n: 0,
    coarse: 0,
    points: [0; SNAPS],
    f: 0,
    arg: 0,
    pf: 0,
    parg: 0,
};

impl Step {
    /// The class row needs an object of the service: a FUNC step, the fine turn or a plain-turn function.
    pub fn has_class(&self) -> bool {
        self.kind != KIND_NONE || self.fine || self.pf != 0
    }

    /// The class row's step function is the service's invoker: a FUNC step or a plain-turn function.
    pub fn has_function(&self) -> bool {
        self.kind != KIND_NONE || self.pf != 0
    }

    /// The declaration is valid for the range `min ..= max` (raw): a coarse step of at least one unit and at most the span, snap points strictly ascending inside the range.
    pub fn valid(&self, min: i32, max: i32) -> bool {
        // if chains, not a `match`: a jump table is not ColdFire code
        if self.kind == KIND_COARSE {
            self.coarse >= 256 && self.coarse <= max - min
        } else if self.kind == KIND_SNAP {
            {
                let n = self.n as usize;
                if n == 0 || n > SNAPS {
                    return false;
                }
                let mut i = 0;
                while i < n {
                    let p = self.points[i];
                    if p < min || p > max || (i > 0 && p <= self.points[i - 1]) {
                        return false;
                    }
                    i += 1;
                }
                true
            }
        } else if self.kind == KIND_FN {
            self.f != 0
        } else {
            true
        }
    }

    /// The new raw value of a FUNC turn by `delta` from `raw`, clamped to `min ..= max`, for a coarse or snap step (`KIND_FN` and none: `raw`). One jump per event: the
    /// sign of `delta` is the direction, its size (the encoder's acceleration) is not used, as the stock octave snap of TUNE.
    pub fn next(&self, raw: i32, delta: i32, min: i32, max: i32) -> i32 {
        let dir = (delta > 0) as i32 - (delta < 0) as i32;
        let v = if self.kind == KIND_COARSE {
            raw.saturating_add(dir * self.coarse)
        } else if self.kind == KIND_SNAP {
            {
                let mut v = raw;
                let n = (self.n as usize).min(SNAPS);
                if dir > 0 {
                    // the first point above
                    let mut i = 0;
                    while i < n {
                        if self.points[i] > raw {
                            v = self.points[i];
                            break;
                        }
                        i += 1;
                    }
                } else if dir < 0 {
                    // the last point below
                    let mut i = n;
                    while i > 0 {
                        i -= 1;
                        if self.points[i] < raw {
                            v = self.points[i];
                            break;
                        }
                    }
                }
                v
            }
        } else {
            raw
        };
        v.clamp(min, max)
    }
}

/// Bytes of a value-class row (`cf.param.fn.value_class`).
pub const CLASS_BYTES: usize = 0x44;
const CLASS_WORDS: usize = CLASS_BYTES / 4;
const MAX_PARAM: usize = dkrt_sdk::limits::PARAM_ROWS;

/// The class objects and steps of the service's parameter rows (row `k` of `param_owner`). Outside the owner: the firmware's turn reads them through the class row while no
/// owner call runs (one UI task), and `invoke` calls the module's function from there.
static mut CLASSES: [[u32; CLASS_WORDS]; MAX_PARAM] = [[0; CLASS_WORDS]; MAX_PARAM];
static mut STEPS: [Step; MAX_PARAM] = [STEP0; MAX_PARAM];

/// The service file's entries (dks/src/step.rs): the firmware's class accessor and the step function's invoker and manager.
#[cfg(target_arch = "m68k")]
extern "C" {
    fn dks_value_class(code: u32) -> u32;
    fn dks_step_invoke();
    fn dks_step_manager();
}

/// The class row address of stock `code`, the invoker and the manager; `None` on the host and where the firmware accessor is not bound.
#[cfg(target_arch = "m68k")]
unsafe fn entries(code: u32) -> Option<(u32, u32, u32)> {
    let row = dks_value_class(code);
    if row == 0 {
        return None;
    }
    Some((
        row,
        dks_step_invoke as usize as u32,
        dks_step_manager as usize as u32,
    ))
}
#[cfg(not(target_arch = "m68k"))]
unsafe fn entries(_: u32) -> Option<(u32, u32, u32)> {
    None
}

/// Give parameter row `k` (code `code`, registry row `reg_row`) its class: with a step or the fine turn, a copy of the template's class row with the step function pointed at
/// the service's invoker (`+0x34` the row index, `+0x3c` the manager, `+0x40` the invoker) and, for the fine turn, the TUNE row's steps and encoder curve (`+0x04 .. +0x13`);
/// else none (the template's own row). `class_off` is the byte offset of the registry row's `class` field (0: the image's rows have none, so nothing is written).
///
/// # Safety
/// `reg_row` is the code's registry row; the firmware's class rows are readable.
pub unsafe fn install(
    m: &impl dkrt_abi::mem::FwMem,
    k: usize,
    template: u32,
    tune: u32,
    reg_row: u32,
    class_off: u32,
    step: &Step,
) {
    if k >= MAX_PARAM {
        return;
    }
    let mut class = 0u32;
    if step.has_class() {
        if let Some((row, invoke, manager)) = entries(template) {
            let obj = &mut *core::ptr::addr_of_mut!(CLASSES[k]);
            let mut i = 0;
            while i < CLASS_WORDS {
                obj[i] = m.rd(row + 4 * i as u32);
                i += 1;
            }
            if step.fine && tune != 0 {
                if let Some((t, _, _)) = entries(tune) {
                    let mut i = 1;
                    while i < 5 {
                        obj[i] = m.rd(t + 4 * i as u32);
                        i += 1;
                    }
                }
            }
            if step.has_function() {
                obj[0x34 / 4] = k as u32;
                obj[0x38 / 4] = if step.pf != 0 { PLAIN_MARK } else { 0 };
                obj[0x3c / 4] = manager;
                obj[0x40 / 4] = invoke;
            }
            *core::ptr::addr_of_mut!(STEPS[k]) = *step;
            class = obj.as_ptr() as usize as u32;
        }
    }
    if class == 0 {
        *core::ptr::addr_of_mut!(STEPS[k]) = STEP0;
    }
    if class_off != 0 {
        m.wr(reg_row + class_off, class);
    }
}

/// `install` for the service's parameter row `k` after `write_param_row` wrote it (its template is the registry row's): the registry row, its `class` field (after `default`,
/// present when the image's rows are long enough) and the device's TUNE code from `rows_info`. `apply` calls it with the record's step, the unload with `STEP0`.
///
/// # Safety
/// `inf` is the words of `rows_info`.
pub unsafe fn apply_row(m: &impl dkrt_abi::mem::FwMem, inf: *const u32, k: usize, step: &Step) {
    use dkrt_abi::mem::iw;
    use dkrt_svc_rows::rows_info::w;
    let code = iw(inf, w::P_DYN0) + k as u32;
    let reg_row = iw(inf, w::P_ROWS) + (code - iw(inf, w::P_FIRST)) * iw(inf, w::P_ROW_SIZE);
    let off = iw(inf, w::P_TEMPLATE_OFF);
    let class_off = if iw(inf, w::P_ROW_SIZE) >= off + 24 {
        off + 20
    } else {
        0
    };
    install(
        m,
        k,
        m.rd(reg_row + off),
        iw(inf, w::P_TUNE),
        reg_row,
        class_off,
        step,
    );
}

/// The FUNC step of row `k` (the data word of its class's step function): the new raw value of `raw` turned by `delta`, clamped to `min ..= max`. With
/// `PLAIN_BIT` in `k` (core/plock-class-step's plain-turn hooks) a plain turn: the module's plain-turn function, or the stock add.
///
/// # Safety
/// A `KIND_FN` step or a plain-turn function calls the module: the module is loaded while its row has one (the unload clears it with `apply_row`).
pub unsafe fn invoke(k: u32, raw: i32, delta: i32, min: i32, max: i32) -> i32 {
    let plain = k & PLAIN_BIT != 0;
    let k = k & !PLAIN_BIT;
    if k as usize >= MAX_PARAM {
        return raw;
    }
    let s = *core::ptr::addr_of!(STEPS[k as usize]);
    if plain {
        if s.pf != 0 {
            let f: unsafe extern "C" fn(u32, i32, i32) -> i32 = core::mem::transmute(s.pf as usize);
            return f(s.parg, raw, delta).clamp(min, max);
        }
        return raw.saturating_add(delta).clamp(min, max);
    }
    if s.kind == KIND_FN && s.f != 0 {
        let f: unsafe extern "C" fn(u32, i32, i32) -> i32 = core::mem::transmute(s.f as usize);
        return f(s.arg, raw, delta).clamp(min, max);
    }
    s.next(raw, delta, min, max)
}

#[cfg(test)]
mod tests;
