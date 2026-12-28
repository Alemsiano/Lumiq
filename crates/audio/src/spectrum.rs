//! Analizador para el ensayo sintético. Nunca guarda las muestras de entrada.
use lumiq_audio::Packet;
use std::f64::consts::TAU;

pub const N: usize = 24_000;
const PERIOD: usize = 96;

pub struct Window {
    // Dos frecuencias por dos canales. Las componentes se suman por ciclos completos.
    basis: [[(f64, f64); 2]; PERIOD],
    bins: [[(f64, f64); 2]; 2],
    sum: f64,
    peak: u16,
    frames: usize,
    gaps: usize,
    errors: usize,
    next_qpc: Option<u64>,
    power: [f64; 2],
}

impl Default for Window {
    fn default() -> Self {
        Self {
            basis: std::array::from_fn(|i| {
                std::array::from_fn(|k| (TAU * (i * (k + 1)) as f64 / PERIOD as f64).sin_cos())
            }),
            bins: Default::default(),
            sum: 0.0,
            peak: 0,
            frames: 0,
            gaps: 0,
            errors: 0,
            next_qpc: None,
            power: [0.0; 2],
        }
    }
}

impl Window {
    pub fn add(&mut self, p: Packet<'_>) {
        if self.frames == N {
            return;
        }
        let take = (N - self.frames).min(p.frames as usize);
        // En loopback por proceso la posición de dispositivo puede ser siempre 0.
        // QPC está en unidades de 100 ns. Margen de redondeo de dos cuadros.
        let jump = self
            .next_qpc
            .zip(p.qpc)
            .is_some_and(|(a, b)| a.abs_diff(b) > 417);
        self.gaps += usize::from(p.discontinuity || jump);
        self.next_qpc = p
            .qpc
            .map(|q| q + (u64::from(p.frames) * 10_000_000).div_ceil(48_000));
        self.errors += usize::from(p.qpc.is_none());
        for i in 0..take {
            if let Some(frames) = p.samples {
                let frame = frames[i];
                let basis = &self.basis[self.frames % PERIOD];
                for (c, &sample) in frame.iter().enumerate() {
                    self.peak = self.peak.max(sample.unsigned_abs());
                    let x = f64::from(sample);
                    self.sum += x * x;
                    for (k, &(sin, cos)) in basis.iter().enumerate() {
                        self.bins[k][c].0 += x * sin;
                        self.bins[k][c].1 += x * cos;
                    }
                }
            }
            self.frames += 1;
            // Acumular potencias cada 20 ms para evitar cancelar fugas de fase opuesta.
            if self.frames.is_multiple_of(960) {
                for (k, pair) in self.bins.iter().enumerate() {
                    self.power[k] += pair.iter().map(|(s, c)| s * s + c * c).sum::<f64>();
                }
                self.bins = Default::default();
            }
        }
    }

    pub fn finish(self) -> Reading {
        let tone = self
            .power
            .map(|power| (power / (960 * N) as f64).sqrt() / 32768.0);
        Reading {
            tone,
            peak: self.peak as f64 / 32768.0,
            rms: (self.sum / (N * 2) as f64).sqrt() / 32768.0,
            frames: self.frames,
            gaps: self.gaps,
            errors: self.errors,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Reading {
    pub tone: [f64; 2],
    pub rms: f64,
    pub peak: f64,
    pub frames: usize,
    pub gaps: usize,
    pub errors: usize,
}

pub fn db(v: f64) -> f64 {
    20.0 * v.max(1.0e-6).log10()
}

impl Reading {
    pub fn valid(self) -> bool {
        self.frames == N && self.gaps == 0 && self.errors == 0
    }

    pub fn has_reference(self, index: usize) -> bool {
        self.valid() && self.tone[index] > 0.001 && self.tone[index] >= self.rms * 0.95
    }

    pub fn isolated(self, index: usize, baseline: [f64; 2]) -> bool {
        self.valid() && self.tone[1 - index] < baseline[1 - index] * 0.01
    }
}
