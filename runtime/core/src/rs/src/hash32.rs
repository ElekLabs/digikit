//! The +Drive content hash (`dksample::content_hash`: a lookup3 variant over big-endian words), streaming: the one file hash of the store
//! (DATA, END, VERIFY, the load checks). The table's 32-byte slot holds `hash | 1` as 4 big-endian bytes and 28 zeros (`slot`).
//!
//! The firmware variant keeps its last block of 1 to 12 bytes for the tail (`while n > 12`), so `update` mixes a block only when more than
//! 12 bytes are known. Up to 12 bytes are carried between updates. DATA chunks are multiples of 512 bytes, so the carry is a multiple of 4
//! and the words of a chunk stay 4-byte aligned (a long read on the big-endian ColdFire).

const SEED: u32 = 0x43fa_243a;

#[inline(always)]
fn rot(x: u32, n: u32) -> u32 {
    x.rotate_left(n)
}

/// One lookup3 mix of the block words `k0 k1 k2` (the same function as `dksample::hash`, written out as a chain).
#[inline(always)]
fn mix(a: &mut u32, b: &mut u32, c: &mut u32, k0: u32, k1: u32, k2: u32) {
    let c1 = c.wrapping_add(k2);
    let t2 = k1.wrapping_add(*b).wrapping_add(c1);
    let u1 = rot(c1, 4) ^ k0.wrapping_add(*a).wrapping_sub(c1);
    let t3 = t2.wrapping_add(u1);
    let u2 = k1.wrapping_add(*b).wrapping_sub(u1) ^ rot(u1, 6);
    let t4 = t3.wrapping_add(u2);
    let u3 = t2.wrapping_sub(u2) ^ rot(u2, 8);
    let t2b = t4.wrapping_add(u3);
    let u4 = t3.wrapping_sub(u3) ^ rot(u3, 16);
    let a2 = t2b.wrapping_add(u4);
    let u5 = t4.wrapping_sub(u4) ^ rot(u4, 19);
    *a = a2;
    *b = a2.wrapping_add(u5);
    *c = t2b.wrapping_sub(u5) ^ rot(u5, 4);
}

fn finalise(a: u32, b: u32, c: u32) -> u32 {
    let u1 = (b ^ c).wrapping_sub(rot(b, 14));
    let u2 = (u1 ^ a).wrapping_sub(rot(u1, 11));
    let u3 = (u2 ^ b).wrapping_sub(rot(u2, 25));
    let u4 = (u3 ^ u1).wrapping_sub(rot(u3, 16));
    let a2 = (u4 ^ u2).wrapping_sub(rot(u4, 4));
    let b2 = (a2 ^ u3).wrapping_sub(rot(a2, 14));
    (b2 ^ u4).wrapping_sub(rot(b2, 24))
}

#[inline(always)]
unsafe fn be_bytes(p: *const u8) -> u32 {
    ((*p as u32) << 24) | ((*p.add(1) as u32) << 16) | ((*p.add(2) as u32) << 8) | (*p.add(3) as u32)
}

/// The big-endian word at `p` (one long read when `p` is 4-byte aligned on the big-endian ColdFire).
#[inline(always)]
unsafe fn word(p: *const u8) -> u32 {
    if cfg!(target_endian = "big") && (p as usize) & 3 == 0 {
        *(p as *const u32)
    } else {
        be_bytes(p)
    }
}

/// `n` (0 to 3) bytes at `p` as the high bytes of a big-endian word.
unsafe fn tail(p: *const u8, n: usize) -> u32 {
    let mut w = 0u32;
    let mut i = 0;
    while i < n {
        w |= (*p.add(i) as u32) << (24 - 8 * i as u32);
        i += 1;
    }
    w
}

#[repr(C)]
pub struct Hash32 {
    a: u32,
    b: u32,
    c: u32,
    /// Bytes carried (0 to 12; 0 only before the first byte).
    n: u32,
    buf: [u8; 12],
}

/// `dk_hash32` of <dk/platform/hash32.h> (the SDK's `hash32_*` calls work on a caller-owned state of this layout).
const _: () = assert!(core::mem::size_of::<Hash32>() == 28);

impl Hash32 {
    pub const fn new() -> Hash32 {
        Hash32 { a: SEED, b: SEED, c: SEED, n: 0, buf: [0; 12] }
    }

    #[inline(always)]
    unsafe fn block(&mut self, p: *const u8) {
        let (mut a, mut b, mut c) = (self.a, self.b, self.c);
        mix(&mut a, &mut b, &mut c, word(p), word(p.add(4)), word(p.add(8)));
        self.a = a;
        self.b = b;
        self.c = c;
    }

    /// Feed `n` bytes from `p`.
    pub unsafe fn update(&mut self, mut p: *const u8, mut n: u32) {
        if n == 0 {
            return;
        }
        let have = self.n;
        if have + n <= 12 {
            let mut i = 0;
            while i < n {
                self.buf[(have + i) as usize] = *p.add(i as usize);
                i += 1;
            }
            self.n = have + n;
            return;
        }
        // more than 12 bytes are known: the carried block (completed from `p`) is not the last one
        if have > 0 {
            let take = 12 - have;
            let mut i = 0;
            while i < take {
                self.buf[(have + i) as usize] = *p.add(i as usize);
                i += 1;
            }
            let b = self.buf.as_ptr();
            self.block(b);
            p = p.add(take as usize);
            n -= take;
        }
        // the whole blocks that leave 1 to 12 bytes: the state stays in registers and the alignment is decided once
        let blocks = (n - 1) / 12;
        if blocks > 0 {
            let (mut a, mut b, mut c) = (self.a, self.b, self.c);
            let end = p.add(12 * blocks as usize);
            if (p as usize) & 3 == 0 {
                let mut q = p as *const u32;
                let qend = end as *const u32;
                while q != qend {
                    mix(&mut a, &mut b, &mut c, u32::from_be(*q), u32::from_be(*q.add(1)), u32::from_be(*q.add(2)));
                    q = q.add(3);
                }
            } else {
                let mut q = p;
                while q != end {
                    mix(&mut a, &mut b, &mut c, be_bytes(q), be_bytes(q.add(4)), be_bytes(q.add(8)));
                    q = q.add(12);
                }
            }
            self.a = a;
            self.b = b;
            self.c = c;
            p = end;
            n -= 12 * blocks;
        }
        // 1 to 12 bytes left: carried
        let mut i = 0;
        while i < n {
            self.buf[i as usize] = *p.add(i as usize);
            i += 1;
        }
        self.n = n;
    }

    pub fn finish(self) -> u32 {
        let (mut a, mut b, mut c) = (self.a, self.b, self.c);
        let n = self.n as usize;
        if n == 0 {
            return c;
        }
        let p = self.buf.as_ptr();
        unsafe {
            if n <= 4 {
                a = a.wrapping_add(tail(p, n));
            } else if n <= 8 {
                a = a.wrapping_add(word(p));
                b = b.wrapping_add(tail(p.add(4), n - 4));
            } else {
                a = a.wrapping_add(word(p));
                b = b.wrapping_add(word(p.add(4)));
                c = c.wrapping_add(tail(p.add(8), n - 8));
            }
        }
        finalise(a, b, c)
    }
}

/// The hash slot of the file hash `h`: `h | 1` (never 0: a folder's slot is all zero), big-endian, then 28 zeros.
pub fn slot(h: u32) -> [u8; 32] {
    let mut s = [0u8; 32];
    s[..4].copy_from_slice(&(h | 1).to_be_bytes());
    s
}

/// The hash slot of `n` bytes at `p`.
pub unsafe fn slot_of(p: *const u8, n: u32) -> [u8; 32] {
    let mut h = Hash32::new();
    h.update(p, n);
    slot(h.finish())
}

#[cfg(test)]
mod tests;
