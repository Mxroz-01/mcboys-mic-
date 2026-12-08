use std::f32::consts::PI;

const FFT_SIZE: usize = 512;
pub const BAND_COUNT: usize = 32;

pub struct FastFft {
    hann: [f32; FFT_SIZE],
    cos_tbl: [f32; FFT_SIZE / 2],
    sin_tbl: [f32; FFT_SIZE / 2],
    real: [f32; FFT_SIZE],
    imag: [f32; FFT_SIZE],
    cached_sr: u32,
    bin_start: [usize; BAND_COUNT],
    bin_end: [usize; BAND_COUNT],
}

impl Default for FastFft {
    fn default() -> Self {
        let mut hann = [0.0f32; FFT_SIZE];
        for i in 0..FFT_SIZE {
            hann[i] = 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_SIZE - 1) as f32).cos());
        }
        let mut cos_tbl = [0.0f32; FFT_SIZE / 2];
        let mut sin_tbl = [0.0f32; FFT_SIZE / 2];
        for i in 0..(FFT_SIZE / 2) {
            let a = -2.0 * PI * i as f32 / FFT_SIZE as f32;
            cos_tbl[i] = a.cos();
            sin_tbl[i] = a.sin();
        }
        Self {
            hann,
            cos_tbl,
            sin_tbl,
            real: [0.0; FFT_SIZE],
            imag: [0.0; FFT_SIZE],
            cached_sr: 0,
            bin_start: [1; BAND_COUNT],
            bin_end: [1; BAND_COUNT],
        }
    }
}

impl FastFft {
    fn ensure_bins(&mut self, sr: u32) {
        if self.cached_sr == sr {
            return;
        }
        self.cached_sr = sr;
        let sr_f = sr.max(8000) as f32;
        let min_f = 60.0f32;
        let max_f = 14000.0f32.min(sr_f * 0.45);
        let ratio = max_f / min_f;
        let max_bin = (FFT_SIZE / 2) - 1;
        for b in 0..BAND_COUNT {
            let f0 = min_f * ratio.powf(b as f32 / BAND_COUNT as f32);
            let f1 = min_f * ratio.powf((b + 1) as f32 / BAND_COUNT as f32);
            let b0 = ((f0 * FFT_SIZE as f32 / sr_f) as usize).clamp(1, max_bin);
            let b1 = ((f1 * FFT_SIZE as f32 / sr_f) as usize).clamp(b0, max_bin);
            self.bin_start[b] = b0;
            self.bin_end[b] = b1;
        }
    }

    pub fn compute_bands(&mut self, samples: &[f32], out: &mut [f32; BAND_COUNT], sr: u32) {
        self.ensure_bins(sr);
        let n = samples.len().min(FFT_SIZE);
        for i in 0..FFT_SIZE {
            self.real[i] = (if i < n { samples[i] } else { 0.0 }) * self.hann[i];
            self.imag[i] = 0.0;
        }

        let mut j = 0usize;
        for i in 1..FFT_SIZE {
            let mut bit = FFT_SIZE >> 1;
            while (j & bit) != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j ^= bit;
            if i < j {
                self.real.swap(i, j);
                self.imag.swap(i, j);
            }
        }

        let mut len = 2usize;
        while len <= FFT_SIZE {
            let half = len >> 1;
            let step = FFT_SIZE / len;
            for i in (0..FFT_SIZE).step_by(len) {
                let mut tbl_idx = 0usize;
                for k in 0..half {
                    let even = i + k;
                    let odd = even + half;
                    let wr = self.cos_tbl[tbl_idx];
                    let wi = self.sin_tbl[tbl_idx];
                    tbl_idx += step;

                    let tr = self.real[odd] * wr - self.imag[odd] * wi;
                    let ti = self.real[odd] * wi + self.imag[odd] * wr;
                    self.real[odd] = self.real[even] - tr;
                    self.imag[odd] = self.imag[even] - ti;
                    self.real[even] += tr;
                    self.imag[even] += ti;
                }
            }
            len <<= 1;
        }

        let scale = 1.0 / (FFT_SIZE as f32 * 0.25);
        for b in 0..BAND_COUNT {
            let mut max_sq = 0.0f32;
            for bin in self.bin_start[b]..=self.bin_end[b] {
                let sq = self.real[bin] * self.real[bin] + self.imag[bin] * self.imag[bin];
                if sq > max_sq {
                    max_sq = sq;
                }
            }
            let db = 20.0 * (max_sq.sqrt() * scale + 1e-6).log10();
            out[b] = ((db + 54.0) / 54.0).clamp(0.0, 1.0);
        }
    }
}
