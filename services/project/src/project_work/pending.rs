//! The hooks' record: what the six hooks of the stock project paths wrote since the last tick, and how the tick takes it.
use super::save_fact::SaveFact;
use crate::env::Env;
use crate::open_project::Pair;
use core::cell::UnsafeCell;

/// The hooks' record (`repr(C)`, written by `hooks.s`): the slot the setter was called with and whether it was, the slot of a successful real save and whether there was one, one
/// bit for each slot cleared or pasted over (byte `slot / 8`, bit `slot % 8`), the live stamp at the moment of the setter and of the save exit, and the live name of the save. A flag is written after its slot,
/// its stamp and its name. A pass takes the last setter call and the last save of the pass. The tick takes the record with interrupts masked and zeroes it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Pending {
    pub slot_val: u32,
    pub slot_flag: u32,
    pub save_slot: u32,
    pub save_flag: u32,
    pub clear: [u8; 16],
    pub paste: [u8; 16],
    pub slot_stamp: u32,
    pub save_stamp: u32,
    pub start_slot: u32,
    pub start_flag: u32,
    pub start_stamp: u32,
    pub save_name: [u8; 16],
    pub start_name: [u8; 16],
}

impl Pending {
    pub const fn new() -> Pending {
        Pending {
            slot_val: 0,
            slot_flag: 0,
            save_slot: 0,
            save_flag: 0,
            clear: [0; 16],
            paste: [0; 16],
            slot_stamp: 0,
            save_stamp: 0,
            start_slot: 0,
            start_flag: 0,
            start_stamp: 0,
            save_name: [0; 16],
            start_name: [0; 16],
        }
    }
}

impl Default for Pending {
    fn default() -> Self {
        Self::new()
    }
}

/// What the hooks recorded since the last tick, as plain values (a copy of [`Pending`]).
pub struct HookRecords {
    /// The slot the stock setter was called with, and the live stamp of that moment.
    pub slot_set: Option<Pair>,
    /// A stock save started, as it was at the entry.
    pub starting: Option<SaveFact>,
    /// A successful stock save, as it was at the exit (see [`SaveFact`]).
    pub saved: Option<SaveFact>,
    /// One bit per cleared slot.
    pub cleared: [u8; 16],
    /// One bit per pasted slot.
    pub pasted: [u8; 16],
}

/// The shared hooks' record: a [`Pending`] in an `UnsafeCell`, because a hook writes it from another task while the UI task holds a shared reference. Every access of the UI task runs
/// with interrupts masked (`Env::irq_mask`), as the hooks' assembler expects. `repr(transparent)`: the layout is that of `Pending` (`hooks.s`).
#[repr(transparent)]
pub struct HookRecord(UnsafeCell<Pending>);

// SAFETY: the record is plain words. The hooks write it in their task; the UI task reads and writes it only with interrupts masked, so the two never overlap.
unsafe impl Sync for HookRecord {}

impl HookRecord {
    pub const fn new(record: Pending) -> HookRecord {
        HookRecord(UnsafeCell::new(record))
    }

    /// Put `from` into this record (UI task, interrupts masked: a hook may write it): the record of a copy of the service that was taken down. Each flag is written after its slot.
    pub fn put_back<E: Env + ?Sized>(&self, env: &E, from: &Pending) {
        let sr = env.irq_mask();
        let hooks = self.0.get();
        // SAFETY: plain words that a hook writes from another task, written here with interrupts masked.
        unsafe {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*hooks).slot_val), from.slot_val);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*hooks).slot_flag), from.slot_flag);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*hooks).save_slot), from.save_slot);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*hooks).save_flag), from.save_flag);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*hooks).clear), from.clear);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*hooks).paste), from.paste);
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*hooks).slot_stamp),
                from.slot_stamp,
            );
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*hooks).save_stamp),
                from.save_stamp,
            );
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*hooks).start_slot),
                from.start_slot,
            );
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*hooks).start_flag),
                from.start_flag,
            );
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*hooks).start_stamp),
                from.start_stamp,
            );
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*hooks).save_name), from.save_name);
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*hooks).start_name),
                from.start_name,
            );
        }
        env.irq_restore(sr);
    }

    /// A copy of the record as it is now (UI task, interrupts masked while it is read).
    pub fn read<E: Env + ?Sized>(&self, env: &E) -> Pending {
        let sr = env.irq_mask();
        let hooks = self.0.get();
        // SAFETY: as in `put_back`, read.
        let record = unsafe {
            Pending {
                slot_val: core::ptr::read_volatile(core::ptr::addr_of!((*hooks).slot_val)),
                slot_flag: core::ptr::read_volatile(core::ptr::addr_of!((*hooks).slot_flag)),
                save_slot: core::ptr::read_volatile(core::ptr::addr_of!((*hooks).save_slot)),
                save_flag: core::ptr::read_volatile(core::ptr::addr_of!((*hooks).save_flag)),
                clear: core::ptr::read_volatile(core::ptr::addr_of!((*hooks).clear)),
                paste: core::ptr::read_volatile(core::ptr::addr_of!((*hooks).paste)),
                slot_stamp: core::ptr::read_volatile(core::ptr::addr_of!((*hooks).slot_stamp)),
                save_stamp: core::ptr::read_volatile(core::ptr::addr_of!((*hooks).save_stamp)),
                start_slot: core::ptr::read_volatile(core::ptr::addr_of!((*hooks).start_slot)),
                start_flag: core::ptr::read_volatile(core::ptr::addr_of!((*hooks).start_flag)),
                start_stamp: core::ptr::read_volatile(core::ptr::addr_of!((*hooks).start_stamp)),
                save_name: core::ptr::read_volatile(core::ptr::addr_of!((*hooks).save_name)),
                start_name: core::ptr::read_volatile(core::ptr::addr_of!((*hooks).start_name)),
            }
        };
        env.irq_restore(sr);
        record
    }

    /// Read and zero the record (UI task, interrupts masked while it runs). A recorded save becomes a [`SaveFact`] here, after the record is given back;
    pub fn take<E: Env + ?Sized>(&self, env: &E) -> HookRecords {
        let sr = env.irq_mask();
        let hooks = self.0.get();
        // SAFETY: as in `put_back`; the flags and bitmaps are cleared in the same masked section as they are read.
        let (mut records, saved, starting) = unsafe {
            let starting =
                if core::ptr::read_volatile(core::ptr::addr_of!((*hooks).start_flag)) != 0 {
                    let pair = Pair::new(
                        core::ptr::read_volatile(core::ptr::addr_of!((*hooks).start_slot)),
                        core::ptr::read_volatile(core::ptr::addr_of!((*hooks).start_stamp)),
                    );
                    Some((
                        pair,
                        core::ptr::read_volatile(core::ptr::addr_of!((*hooks).start_name)),
                    ))
                } else {
                    None
                };
            let saved = if core::ptr::read_volatile(core::ptr::addr_of!((*hooks).save_flag)) != 0 {
                let pair = Pair::new(
                    core::ptr::read_volatile(core::ptr::addr_of!((*hooks).save_slot)),
                    core::ptr::read_volatile(core::ptr::addr_of!((*hooks).save_stamp)),
                );
                Some((
                    pair,
                    core::ptr::read_volatile(core::ptr::addr_of!((*hooks).save_name)),
                ))
            } else {
                None
            };
            let records = HookRecords {
                slot_set: if core::ptr::read_volatile(core::ptr::addr_of!((*hooks).slot_flag)) != 0
                {
                    Some(Pair::new(
                        core::ptr::read_volatile(core::ptr::addr_of!((*hooks).slot_val)),
                        core::ptr::read_volatile(core::ptr::addr_of!((*hooks).slot_stamp)),
                    ))
                } else {
                    None
                },
                starting: None,
                saved: None,
                cleared: core::ptr::read_volatile(core::ptr::addr_of!((*hooks).clear)),
                pasted: core::ptr::read_volatile(core::ptr::addr_of!((*hooks).paste)),
            };
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*hooks).slot_flag), 0);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*hooks).save_flag), 0);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*hooks).start_flag), 0);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*hooks).clear), [0; 16]);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*hooks).paste), [0; 16]);
            (records, saved, starting)
        };
        env.irq_restore(sr);
        records.saved = saved.map(|(pair, name)| SaveFact::taken(env, pair, name));
        // the mirror's own save (slot 0x80, which a load makes) is no save of a project: the hook skips it, and so does a slot that is none
        records.starting = starting
            .filter(|(pair, _)| pair.slot().is_some())
            .map(|(pair, name)| SaveFact::taken(env, pair, name));
        records
    }
}

impl Default for HookRecord {
    fn default() -> Self {
        HookRecord::new(Pending::new())
    }
}
