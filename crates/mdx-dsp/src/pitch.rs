const BUF_SIZE: usize = 4096;
const MASK: usize = BUF_SIZE - 1;

pub struct PitchShifter {
    buffer: [f32; BUF_SIZE],
    write_idx: usize,
    phase: f32,
}

impl Default for PitchShifter {
    fn default() -> Self {
        Self {
            buffer: [0.0; BUF_SIZE],
            write_idx: 0,
            phase: 0.0,
        }
    }
}

impl PitchShifter {
    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_idx = 0;
        self.phase = 0.0;
    }

    #[inline]
    pub fn process(&mut self, input: f32, semitones: f32) -> f32 {
        self.buffer[self.write_idx] = input;
        if semitones.abs() < 0.05 {
            self.write_idx = (self.write_idx + 1) & MASK;
            return input;
        }

        const GRAIN: f32 = 1536.0;
        let ratio = 2.0f32.powf(semitones.clamp(-16.0, 12.0) / 12.0);
        self.phase += (1.0 - ratio) / GRAIN;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        } else if self.phase < 0.0 {
            self.phase += 1.0;
        }

        let p0 = self.phase;
        let mut p1 = p0 + 0.5;
        if p1 >= 1.0 {
            p1 -= 1.0;
        }

        let s0 = self.read_interp(p0 * GRAIN + 4.0);
        let s1 = self.read_interp(p1 * GRAIN + 4.0);
        let w0 = 1.0 - (2.0 * p0 - 1.0).abs();
        let w1 = 1.0 - (2.0 * p1 - 1.0).abs();

        self.write_idx = (self.write_idx + 1) & MASK;
        s0 * w0 + s1 * w1
    }

    #[inline]
    fn read_interp(&self, delay: f32) -> f32 {
        let mut pos = self.write_idx as f32 - delay;
        while pos < 0.0 {
            pos += BUF_SIZE as f32;
        }
        let i0 = (pos as usize) & MASK;
        let i1 = (i0 + 1) & MASK;
        let frac = pos - (pos as usize as f32);
        self.buffer[i0] + (self.buffer[i1] - self.buffer[i0]) * frac
    }
}
