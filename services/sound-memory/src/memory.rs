//! `Memory`: what a user of the sound memory sees. Four verbs for a region (`reserve`, `fill`, `state`, `release`), the room left and the
//! tick that moves the work on.
use crate::region::Region;
use dkrt_abi::core_api::CoreApi;

/// Why a call gave nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refused {
    /// No contiguous run of that many bytes is free, or no more regions can be held.
    Full,
    /// No bytes, or more than the whole memory.
    TooLarge,
    /// The DSP stopped answering: nothing more can be filled until a boot.
    NoAnswer,
    /// The region was released.
    Gone,
}

/// Why a fill failed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fault {
    /// The source could not read its bytes, or the fill could not start.
    Read,
    /// The DSP rejected a page.
    Rejected,
    /// The DSP did not answer.
    NoAnswer,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    /// Reserved: no bytes yet.
    Waiting,
    /// Its source is read and its pages go out.
    Filling,
    /// All of its bytes are in the DSP's memory.
    Ready,
    Failed(Fault),
    /// Released, and nothing touches its bytes or its source any more.
    Gone,
}

pub trait Memory {
    /// What gives the bytes of a fill.
    type Source;

    /// A region of `bytes` contiguous bytes.
    fn reserve(&mut self, bytes: u32) -> Result<Region, Refused>;

    /// Fill `region` from `source`; fills run one at a time, in the order of the calls. A region takes one source: a later call changes
    /// nothing.
    fn fill(&mut self, region: Region, source: Self::Source) -> Result<(), Refused>;

    fn state(&self, region: Region) -> State;

    /// Give `region` back; a released region is left as it is. One that is filling stays `Filling` until its page in flight is settled, and
    /// is `Gone` then.
    fn release(&mut self, region: Region);

    /// The bytes of the largest region that could be reserved once the regions of `also` were released.
    fn room(&self, also: &[Region]) -> u32;

    /// One step, on the UI task: a finished fill is taken, and the next one starts.
    fn tick<C: CoreApi>(&mut self, core: &C);
}

#[cfg(test)]
mod tests;
