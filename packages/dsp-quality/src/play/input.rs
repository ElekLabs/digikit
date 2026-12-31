//! The input of an effect, block by block, and the files of tables beside a test file.

use super::FS;
use crate::{plan::Input, py_random::PyRandom};
use std::{f64::consts::TAU, fs, path::Path};

const SEED: u64 = 0xd1617;

pub(super) struct Source<'a> {
    input: &'a Input,
    table: Vec<f32>,
    rng: PyRandom,
}

impl<'a> Source<'a> {
    pub(super) fn open(input: &'a Input, dir: &Path) -> Result<Self, String> {
        let table = match input {
            Input::Recording { file } => read_f32(dir, file)?,
            Input::Note { .. } => return Err("An effect plays no note.".into()),
            _ => Vec::new(),
        };
        Ok(Self {
            input,
            table,
            rng: PyRandom::new(SEED),
        })
    }

    pub(super) fn block(&mut self, k: usize) -> Result<[f32; 64], String> {
        let wave = |f: f64, i: usize| (TAU * f * (k * 32 + i) as f64 / FS).sin();
        Ok(match *self.input {
            Input::Sine { hz, dbfs, amp } => {
                let amp = amp
                    .or_else(|| dbfs.map(|db| 10f64.powf(db / 20.0)))
                    .unwrap_or(0.5);
                std::array::from_fn(|i| (amp * wave(hz, i % 32)) as f32)
            }
            Input::SquareNoise { amp } => std::array::from_fn(|i| {
                let sign = if i < 32 {
                    let sample = wave(997.0, i);
                    if sample == 0.0 {
                        sample
                    } else {
                        sample.signum()
                    }
                } else {
                    self.rng.sign()
                };
                (amp * sign) as f32
            }),
            Input::Recording { ref file } => self
                .table
                .as_chunks::<64>()
                .0
                .get(k)
                .copied()
                .ok_or_else(|| format!("the input table {file} has no complete block {k}"))?,
            Input::Unrepeating => std::array::from_fn(|i| (0.25 * ((k + i) as f64).sin()) as f32),
            Input::Note { .. } => return Err("An effect plays no note.".into()),
        })
    }
}

pub(super) fn read_f32(dir: &Path, file: &str) -> Result<Vec<f32>, String> {
    let path = dir.join(file);
    let bytes = fs::read(&path).map_err(|err| format!("{}: {err}", path.display()))?;
    Ok(bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&word| f32::from_le_bytes(word))
        .collect())
}
