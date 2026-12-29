//! Sound inside the page: 16-bit WAV as a data address.

use std::fmt::Write;

fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let word = chunk
            .iter()
            .enumerate()
            .fold(0_u32, |w, (i, &b)| w | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() {
                char::from(DIGITS[(word >> (18 - 6 * i)) as usize & 63])
            } else {
                '='
            });
        }
    }
    out
}

/// A 16-bit WAV at 48 kHz of one or two channels.
fn wav16(channels: &[&[f32]]) -> Vec<u8> {
    let count = channels.len() as u32;
    let frames = channels.first().map_or(0, |c| c.len());
    let data = (frames * channels.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&(count as u16).to_le_bytes());
    out.extend_from_slice(&48_000_u32.to_le_bytes());
    out.extend_from_slice(&(48_000 * 2 * count).to_le_bytes());
    out.extend_from_slice(&(2 * count as u16).to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for n in 0..frames {
        for channel in channels {
            let sample = (channel[n].clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16;
            out.extend_from_slice(&sample.to_le_bytes());
        }
    }
    out
}

/// A labelled player that holds the sound.
pub(super) fn player(out: &mut String, label: &str, channels: &[&[f32]]) {
    let _ = write!(
        out,
        r#"<figure><figcaption>{label}</figcaption><audio controls preload="none" src="data:audio/wav;base64,{}"></audio></figure>"#,
        base64(&wav16(channels))
    );
}
