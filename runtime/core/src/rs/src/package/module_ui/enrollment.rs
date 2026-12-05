//! One module's enrollment: the descriptor it registered, its instance and revisions, its pending request and the completions kept for retried tickets.

use super::completion::{Completion, Outcome, RETAINED};
use super::descriptor::{Descriptor, FIELDS_MAX};
use super::kind::TEXT_MAX;
use super::query_table::QueryTable;
use super::request::{take_word, Request, DESCRIBE, GET, POLL, PUT, RESET};
use dkrt_sdk::proto::{E_MSG, E_SET_KEY, E_SET_VALUE};
use dkrt_sdk::{E_BUSY, E_NOT_FOUND};

/// The (size, alignment) of the settings part that a module's arena block reserves behind its record (`RecordBlock`): one enrollment.
pub(crate) const PART: (usize, usize) = (
    core::mem::size_of::<Enrollment>(),
    core::mem::align_of::<Enrollment>(),
);

/// Make the part at `at` an empty enrollment, before its record is enrolled.
///
/// # Safety
/// `at` is valid for a write of an `Enrollment`, aligned (`RecordBlock::lay` gives it).
pub(crate) unsafe fn format_part(at: *mut u8) {
    (at as *mut Enrollment).write(Enrollment::EMPTY);
}

// The ColdFire size is the number the host fit counts with (`RECORD_UI_BYTES`); the host's pointers are wider.
#[cfg(target_pointer_width = "32")]
const _: () = {
    assert!(core::mem::size_of::<Enrollment>() == dkheader::RECORD_UI_BYTES as usize);
    assert!(core::mem::align_of::<Enrollment>() == dkheader::RECORD_ALIGN as usize);
};

pub(super) struct Enrollment {
    pub(super) descriptor: Descriptor,
    pub(super) instance: u32,
    pub(super) scope_revision: u32,
    pub(super) field_revisions: [u32; FIELDS_MAX],
    pub(super) pending: Request,
    pub(super) completions: [Completion; RETAINED],
    pub(super) next: usize,
    pub(super) queries: QueryTable,
}

impl Enrollment {
    pub(super) const EMPTY: Self = Self {
        descriptor: Descriptor::EMPTY,
        instance: 0,
        scope_revision: 0,
        field_revisions: [0; FIELDS_MAX],
        pending: Request::NONE,
        completions: [Completion::EMPTY; RETAINED],
        next: 0,
        queries: QueryTable::EMPTY,
    };

    pub(super) fn rescope(&mut self, revision: u32) {
        self.scope_revision = revision;
        self.field_revisions.fill(0);
    }

    pub(super) fn matches(&self, instance: u32) -> bool {
        self.instance != 0 && self.instance == instance
    }

    pub(super) fn revision(&self, index: u8) -> u32 {
        let rev = self.field_revisions[index as usize];
        if rev == 0 {
            self.scope_revision
        } else {
            rev
        }
    }

    pub(super) fn completed(&self, ticket: u32) -> Option<&Completion> {
        self.completions
            .iter()
            .find(|entry| entry.request.ticket == ticket)
    }

    pub(super) fn submit(&mut self, request: Request, draining: bool) -> Result<usize, i32> {
        if let Some(previous) = self
            .completed(request.ticket)
            .map(|entry| entry.request)
            .or_else(|| (self.pending.ticket == request.ticket).then_some(self.pending))
        {
            return if previous == request {
                Ok(0)
            } else {
                Err(E_MSG)
            };
        }
        if draining || self.pending.ticket != 0 {
            return Err(E_BUSY);
        }
        let field = self.descriptor.field(request.index).ok_or(E_SET_KEY)?;
        let value = request.value();
        if request.verb == PUT && !field.accepts(self.descriptor.bytes(), value) {
            return Err(E_SET_VALUE);
        }
        self.pending = request;
        Ok(0)
    }

    pub(super) fn complete(&mut self, outcome: Outcome) {
        self.completions[self.next] = Completion {
            request: self.pending,
            outcome,
        };
        self.next = (self.next + 1) % RETAINED;
        self.pending = Request::NONE;
    }

    pub(super) fn poll(&self, ticket: u32, out: &mut [u8]) -> Result<usize, i32> {
        if let Some(entry) = self.completed(ticket) {
            Ok(entry.outcome.encode(out))
        } else if self.pending.ticket == ticket {
            out[0] = 1;
            Ok(1)
        } else {
            Err(E_NOT_FOUND)
        }
    }

    pub(super) fn handle(
        &mut self,
        verb: u8,
        tail: &[u8],
        out: &mut [u8],
        draining: bool,
    ) -> Result<usize, i32> {
        if verb == DESCRIBE && tail.is_empty() {
            let bytes = self.descriptor.bytes();
            out[..bytes.len()].copy_from_slice(bytes);
            return Ok(bytes.len());
        }
        let mut rest = tail;
        let ticket = take_word(&mut rest)?;
        if ticket == 0 {
            return Err(E_MSG);
        }
        if verb == POLL && rest.is_empty() {
            return self.poll(ticket, out);
        }
        if !(GET..=RESET).contains(&verb) {
            return Err(E_MSG);
        }
        let (&index, mut rest) = rest.split_first().ok_or(E_MSG)?;
        let revision = take_word(&mut rest)?;
        if verb != PUT && !rest.is_empty() {
            return Err(E_MSG);
        }
        if rest.len() > TEXT_MAX {
            return Err(E_SET_VALUE);
        }
        let mut request = Request {
            ticket,
            verb,
            index,
            revision,
            len: rest.len() as u8,
            value: [0; TEXT_MAX],
        };
        request.value[..rest.len()].copy_from_slice(rest);
        self.submit(request, draining)
    }
}
