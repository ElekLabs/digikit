//! The WAV form of a render.

/// Frames per second of the rig.
pub(crate) const RATE: u32 = 48_000;

/// A float32 WAV of interleaved `samples` at the rig rate.
pub(crate) fn wav(samples: &[f32], channels: usize) -> Vec<u8> {
    let frame_bytes = (channels * size_of::<f32>()) as u16;
    let data_bytes = size_of_val(samples) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
    wav.extend_from_slice(&(channels as u16).to_le_bytes());
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * u32::from(frame_bytes)).to_le_bytes());
    wav.extend_from_slice(&frame_bytes.to_le_bytes());
    wav.extend_from_slice(&(size_of::<f32>() as u16 * 8).to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    wav.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    wav
}


/// One channel at the rig rate as a float32 WAV file.
pub fn mono_wav(samples: &[f32]) -> Vec<u8> {
    wav(samples, 1)
}
