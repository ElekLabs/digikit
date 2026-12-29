//! Integrated loudness (ITU-R BS.1770-4): K-weighting, 400 ms blocks every 100 ms, a gate at -70 LUFS and one 10 LU under the
//! mean of what passes it.

const BLOCK: usize = 19_200;
const HOP: usize = 4800;
/// The two stages of the K weighting at 48 kHz: `b0 b1 b2 a1 a2`.
const STAGES: [[f64; 5]; 2] = [
    [
        1.535_124_859_586_97,
        -2.691_696_189_406_38,
        1.198_392_810_852_85,
        -1.690_659_293_182_41,
        0.732_480_774_215_85,
    ],
    [1.0, -2.0, 1.0, -1.990_047_454_833_98, 0.990_072_250_366_21],
];

fn weighted(x: &[f32]) -> Vec<f64> {
    let mut y: Vec<f64> = x.iter().map(|&v| f64::from(v)).collect();
    for [b0, b1, b2, a1, a2] in STAGES {
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        for v in &mut y {
            let out = b0 * *v + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
            (x2, x1) = (x1, *v);
            (y2, y1) = (y1, out);
            *v = out;
        }
    }
    y
}

/// LUFS of the channels (left and right, or one); `None` when every block is under the gate or the signal is under 400 ms.
pub fn loudness(channels: &[Vec<f32>]) -> Option<f64> {
    let weighted: Vec<Vec<f64>> = channels.iter().map(|c| weighted(c)).collect();
    let length = weighted.iter().map(Vec::len).min()?;
    let energies: Vec<f64> = (0..length.saturating_sub(BLOCK - 1))
        .step_by(HOP)
        .map(|start| {
            weighted
                .iter()
                .map(|c| c[start..start + BLOCK].iter().map(|v| v * v).sum::<f64>() / BLOCK as f64)
                .sum()
        })
        .collect();
    let lufs = |energy: f64| -0.691 + 10.0 * energy.log10();
    let mean = |gate: f64| {
        let held: Vec<f64> = energies
            .iter()
            .copied()
            .filter(|&e| lufs(e) > gate)
            .collect();
        (!held.is_empty()).then(|| held.iter().sum::<f64>() / held.len() as f64)
    };
    let relative = lufs(mean(-70.0)?) - 10.0;
    mean(relative.max(-70.0)).map(lufs)
}
