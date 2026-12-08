const THRESHOLD_DB: f32 = -24.0;
const RATIO: f32 = 4.0;
const ATTACK_SECS: f32 = 0.010;
const RELEASE_SECS: f32 = 0.250;
const BYPASS_SECS: f32 = 0.020;

/// Hard-knee feed-forward compressor (the "volume leveling" stage). No makeup gain.
pub struct Compressor {
    attack: f32,
    release: f32,
    bypass: f32,
    reduction_db: f32,
}

fn coeff(secs: f32, rate: u32) -> f32 {
    1.0 - (-1.0 / (secs * rate as f32)).exp()
}

impl Compressor {
    pub fn new(rate: u32) -> Compressor {
        let mut c = Compressor {
            attack: 0.0,
            release: 0.0,
            bypass: 0.0,
            reduction_db: 0.0,
        };
        c.set_rate(rate);
        c
    }

    pub fn set_rate(&mut self, rate: u32) {
        self.attack = coeff(ATTACK_SECS, rate);
        self.release = coeff(RELEASE_SECS, rate);
        self.bypass = coeff(BYPASS_SECS, rate);
    }

    pub fn process(&mut self, buf: &mut [f32], enabled: bool) {
        if !enabled && self.reduction_db > -0.01 {
            self.reduction_db = 0.0;
            return;
        }
        for frame in buf.as_chunks_mut::<2>().0.iter_mut() {
            let (target, smoothing) = if enabled {
                let level = frame[0].abs().max(frame[1].abs()).max(1e-9);
                let over = 20.0 * level.log10() - THRESHOLD_DB;
                let target = if over > 0.0 {
                    -over * (1.0 - 1.0 / RATIO)
                } else {
                    0.0
                };
                (
                    target,
                    if target < self.reduction_db {
                        self.attack
                    } else {
                        self.release
                    },
                )
            } else {
                (0.0, self.bypass)
            };
            self.reduction_db += (target - self.reduction_db) * smoothing;
            let gain = 10f32.powf(self.reduction_db / 20.0);
            frame[0] *= gain;
            frame[1] *= gain;
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/dsp/compressor.rs"]
mod tests;
