//! Read and write a digikit parameter from the flow of a click (`dk_machine_param_get`, `dk_machine_param_set`; docs/design/ui-rules.md).
//!
//! The firmware access goes through the `Fw` trait (`dkrt-abi`), so the rules are host-tested with a fake page: the call must come from the flow a
//! click started (the callback, or a list it opened: `Held`), the word must belong to the module whose callback runs, the track must be one that can hold one of our machines (`machine_tracks`: 16, on the Syntakt the 8 digital tracks), and
//! nothing is written while a mode key is held. The runtime's `Fw` (`fw.rs` of the runtime crate) calls the page's own functions, the same ones a knob turn uses.
use dkrt_abi::fw::Fw;

/// Called outside the flow of a click (the page the call needs is not known, or it got input since).
pub const E_STATE: i32 = -0x10001;
/// A track that cannot hold one of our machines (above the device's count: 15 on the Digitakt II and Digitone II, 7 on the Syntakt), or a word the calling module does not have.
pub const E_ARG: i32 = -0x10002;
/// A mode key (TRIG, FUNC, ...) is held: the stock page would record a p-lock instead of changing the base value.
pub const E_HELD: i32 = -0x10003;

/// The click that is being served: the clicked view, the page's track and the module that owns the clicked parameter row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ctx {
    pub view: usize,
    pub track: u32,
    pub owner: u8,
}

/// The click flow that may use the calls. It starts when the callback runs and ends at the next key or turn the page gets (a modal list
/// the callback opened takes the keys itself, so the page sees none until the flow is over) and when the module unloads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held(Option<Ctx>);

impl Held {
    pub const fn new() -> Self {
        Held(None)
    }
    pub fn begin(&mut self, ctx: Ctx) {
        self.0 = Some(ctx);
    }
    pub fn input(&mut self) {
        self.0 = None;
    }
    pub fn ctx(&self) -> Option<Ctx> {
        self.0
    }
}

/// The registry row of `word` of module `owner`: the `word`-th row it owns, in declaration order.
pub fn row_of_word(owners: &[u8], owner: u8, word: u32) -> Option<usize> {
    if owner == 0 {
        return None;
    }
    owners
        .iter()
        .enumerate()
        .filter(|(_, o)| **o == owner)
        .map(|(k, _)| k)
        .nth(word as usize)
}

/// What a call resolved to, decided inside the owner from its state (the flow, the row owners): the clicked view, the page's track, the parameter code and the asked track. The
/// firmware part (`read`, `write`) works on it outside the owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    ctx: Ctx,
    code: u32,
    track: u32,
}

/// Decide a call (`holds`: can `track` hold one of our machines, `machine_tracks::holds`): the target, or the status to answer (no flow, a track the device has no machine for, a word the module does not have). No firmware access.
pub fn target(
    ctx: Option<Ctx>,
    owners: &[u8],
    first: u32,
    holds: bool,
    track: u32,
    word: u32,
) -> Result<Target, i32> {
    let ctx = ctx.ok_or(E_STATE)?;
    if !holds {
        return Err(E_ARG);
    }
    let k = row_of_word(owners, ctx.owner, word).ok_or(E_ARG)?;
    Ok(Target {
        ctx,
        code: first.wrapping_add(k as u32),
        track,
    })
}

/// `param_get`, firmware part: the raw value (unit * 256) of the target (a halfword: -0x8000 to 0x7fff), or a status below -0x8000.
pub fn read(fw: &impl Fw, t: &Target) -> i32 {
    let raw = if t.track == t.ctx.track {
        fw.page_value(t.ctx.view, t.code)
    } else {
        let obj = fw.object(t.ctx.view, t.code, t.track);
        if obj == 0 {
            return E_ARG;
        }
        fw.object_value(obj, t.code)
    };
    raw as i16 as i32
}

/// `param_set`, firmware part: the stock setter with `raw` (clamped to the row range by the setter). 0 or a negative status.
pub fn write(fw: &impl Fw, t: &Target, raw: i32) -> i32 {
    if fw.mode_key_held() {
        return E_HELD;
    }
    let obj = fw.object(t.ctx.view, t.code, t.track);
    if obj == 0 {
        return E_ARG;
    }
    fw.store(obj, t.code, raw, t.track);
    0
}

/// Both halves in one call, for a caller that is not an owner (the unit tests).
pub fn get(
    fw: &impl Fw,
    ctx: Option<Ctx>,
    owners: &[u8],
    first: u32,
    holds: bool,
    track: u32,
    word: u32,
) -> i32 {
    match target(ctx, owners, first, holds, track, word) {
        Ok(t) => read(fw, &t),
        Err(e) => e,
    }
}

/// `param_set`: both halves in one call, as `get`.
pub fn set(
    fw: &impl Fw,
    ctx: Option<Ctx>,
    owners: &[u8],
    first: u32,
    holds: bool,
    (track, word): (u32, u32),
    raw: i32,
) -> i32 {
    match target(ctx, owners, first, holds, track, word) {
        Ok(t) => write(fw, &t, raw),
        Err(e) => e,
    }
}

#[cfg(test)]
mod tests;
