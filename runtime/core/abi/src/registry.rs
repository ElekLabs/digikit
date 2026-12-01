//! The walk over a validated `register` section. The words of `rows_info` and the machines registry's state are the services' (`dkrt_svc_rows::rows_info`).
use crate::mem::rd32;

/// Walk the records of a validated section. Calls `f(service, kind, body)` for each: the service that owns the record and its local kind.
pub unsafe fn each_record(reg: *const u8, mut f: impl FnMut(u32, u32, *const u8)) {
    let n = rd32(reg.add(12));
    let mut at = 16usize;
    let mut i = 0;
    while i < n {
        let service = rd32(reg.add(at));
        let kind_len = rd32(reg.add(at + 4));
        let (kind, len) = (kind_len >> 16, (kind_len & 0xffff) as usize);
        f(service, kind, reg.add(at + 8));
        at += len;
        i += 1;
    }
}

/// Walk the records of a validated section that belong to `service` (its `name_hash`). Calls `f(kind, body)` for each: a kind number is local to its service, so a service never
/// sees the records of another.
pub unsafe fn each_of(reg: *const u8, service: u32, mut f: impl FnMut(u32, *const u8)) {
    each_record(reg, |owner, kind, body| {
        if owner == service {
            f(kind, body);
        }
    });
}
