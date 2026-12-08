use signalsmith_stretch::Stretch;

/// Pitch-preserving time stretch for stereo audio. `speed` > 1 plays faster.
pub struct Stretcher {
    inner: Stretch,
    rate: u32,
    in_total: u64,
    out_total: u64,
    skip: usize,
}

impl Stretcher {
    pub fn new(rate: u32) -> Stretcher {
        let inner = Stretch::preset_default(2, rate);
        let skip = inner.output_latency() + inner.input_latency();
        Stretcher {
            inner,
            rate,
            in_total: 0,
            out_total: 0,
            skip,
        }
    }

    pub fn reset(&mut self) {
        self.inner.reset();
        self.in_total = 0;
        self.out_total = 0;
        self.skip = self.inner.output_latency() + self.inner.input_latency();
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Stretches interleaved stereo `input`, appending the result to `out`.
    pub fn process(&mut self, input: &[f32], speed: f32, out: &mut Vec<f32>) {
        let frames = input.len() / 2;
        self.in_total += frames as u64;
        let wanted = (self.in_total as f64 / f64::from(speed)).round() as u64;
        let n = wanted.saturating_sub(self.out_total) as usize;
        self.out_total += n as u64;
        if n == 0 {
            self.inner.process(input, &mut []);
            return;
        }
        let start = out.len();
        out.resize(start + n * 2, 0.0);
        self.inner.process(input, &mut out[start..]);
        self.trim_startup(out, start);
    }

    /// Emits the audio still held inside the stretcher.
    pub fn flush(&mut self, out: &mut Vec<f32>) {
        let n = self.inner.output_latency();
        let start = out.len();
        out.resize(start + n * 2, 0.0);
        self.inner.flush(&mut out[start..]);
        self.trim_startup(out, start);
    }

    fn trim_startup(&mut self, out: &mut Vec<f32>, from: usize) {
        if self.skip == 0 {
            return;
        }
        let have = (out.len() - from) / 2;
        let cut = self.skip.min(have);
        out.drain(from..from + cut * 2);
        self.skip -= cut;
    }
}

#[cfg(test)]
#[path = "../tests/unit/stretch.rs"]
mod tests;
