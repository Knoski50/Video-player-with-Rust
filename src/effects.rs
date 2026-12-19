use serde::{Deserialize, Serialize};

pub const BANDS: [u32; 10] = [60, 170, 310, 600, 1000, 3000, 6000, 12000, 14000, 16000];
pub const PRESETS: [(&str, [i8; 10]); 20] = [
    ("Club", [0, 0, 3, 5, 5, 5, 3, 0, 0, 0]),
    ("Live", [-3, 0, 3, 4, 5, 4, 3, 2, 1, 0]),
    ("Reggae", [0, 0, 0, -3, 0, 3, 3, 0, 0, 0]),
    ("Techno", [5, 4, 0, -4, -3, 0, 5, 6, 5, 4]),
    ("Ska", [-2, -3, -3, 0, 3, 4, 5, 5, 6, 5]),
    ("Soft", [3, 1, 0, -2, 0, 3, 5, 6, 7, 7]),
    ("Metal", [4, 3, 0, -2, -1, 2, 4, 3, 2, 1]),
    ("Vocal", [-3, -1, 0, 2, 4, 5, 3, 1, 0, -2]),
    ("Flat", [0; 10]),
    ("Dialogue", [-5, -3, -1, 1, 3, 4, 2, 0, -1, -2]),
    ("Cinema", [5, 3, 0, -2, 1, 3, 2, 3, 2, 1]),
    ("Bass", [7, 5, 3, 1, 0, 0, 0, 0, 0, 0]),
    ("Treble", [0, 0, 0, 0, 1, 2, 3, 5, 6, 6]),
    ("Rock", [5, 3, -2, -4, -1, 2, 4, 5, 5, 4]),
    ("Pop", [-1, 2, 4, 5, 3, 0, -1, -1, 1, 2]),
    ("Jazz", [4, 2, 1, -1, -2, 0, 2, 3, 4, 4]),
    ("Classical", [2, 1, 0, 0, 0, 0, -1, -2, -2, -3]),
    ("Dance", [6, 4, 0, -2, -2, 0, 2, 4, 3, 1]),
    ("Acoustic", [3, 2, 1, 0, 2, 3, 2, 2, 1, 1]),
    ("Electronic", [5, 4, 0, -3, -1, 1, 3, 4, 4, 5]),
];
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Audio {
    pub bypass: bool,
    pub eq: bool,
    pub double: bool,
    pub gain: f64,
    pub bands: [f64; 10],
    pub compressor: bool,
    pub threshold: f64,
    pub ratio: f64,
    pub attack: f64,
    pub release: f64,
    pub makeup: f64,
    pub normalize: bool,
    pub limiter: bool,
    pub pitch: f64,
    pub balance: f64,
    pub width: f64,
    pub channels: usize,
    pub headphones: bool,
    pub widen: bool,
    pub wide_delay: f64,
    pub feedback: f64,
    pub crossfeed: f64,
    pub dry: f64,
    pub knee: f64,
    pub peak: bool,
    pub replay: usize,
    pub spatial: bool,
    pub rotate_hz: f64,
    pub karaoke: bool,
    pub reverb: f64,
    pub room: f64,
    pub echo: f64,
    pub chorus: bool,
    pub phaser: bool,
    pub tremolo: bool,
    pub bass: f64,
    pub highpass: f64,
    pub lowpass: f64,
}
impl Default for Audio {
    fn default() -> Self {
        Self {
            bypass: false,
            eq: false,
            double: false,
            gain: 0.,
            bands: [0.; 10],
            compressor: false,
            threshold: -18.,
            ratio: 4.,
            attack: 15.,
            release: 180.,
            makeup: 2.,
            normalize: false,
            limiter: true,
            pitch: 0.,
            balance: 0.,
            width: 100.,
            channels: 0,
            headphones: false,
            widen: false,
            wide_delay: 20.,
            feedback: 30.,
            crossfeed: 30.,
            dry: 80.,
            knee: 2.8,
            peak: false,
            replay: 0,
            spatial: false,
            rotate_hz: 0.2,
            karaoke: false,
            reverb: 0.,
            room: 45.,
            echo: 0.,
            chorus: false,
            phaser: false,
            tremolo: false,
            bass: 0.,
            highpass: 0.,
            lowpass: 0.,
        }
    }
}
impl Audio {
    pub fn graph(&self) -> String {
        if self.bypass {
            return String::new();
        }
        let mut f = Vec::new();
        if self.eq {
            if self.gain != 0. {
                f.push(format!("volume={}dB", self.gain.clamp(-24., 12.)))
            }
            for _ in 0..if self.double { 2 } else { 1 } {
                for (hz, db) in BANDS.into_iter().zip(self.bands) {
                    if db != 0. {
                        f.push(format!(
                            "equalizer=f={hz}:t=o:w=1:g={}",
                            db.clamp(-20., 20.)
                        ))
                    }
                }
            }
        }
        if self.bass != 0. {
            f.push(format!("bass=g={}", self.bass.clamp(-12., 12.)))
        }
        if self.highpass > 0. {
            f.push(format!("highpass=f={}", self.highpass.clamp(20., 500.)))
        }
        if self.lowpass > 0. {
            f.push(format!("lowpass=f={}", self.lowpass.clamp(500., 20000.)))
        }
        if self.pitch != 0. {
            let rate = (48000. * 2f64.powf(self.pitch.clamp(-12., 12.) / 12.)).round();
            f.push(format!(
                "aresample=48000,asetrate={rate},aresample=48000,atempo={:.8}",
                48000. / rate
            ));
        }
        if self.channels != 0
            || self.balance != 0.
            || self.karaoke
            || self.width != 100.
            || self.headphones
            || self.widen
        {
            f.push("aformat=channel_layouts=stereo".into());
            let mode = if self.karaoke {
                10
            } else {
                [0, 5, 3, 4, 6][self.channels.min(4)]
            };
            f.push(format!(
                "stereotools=mode={mode}:balance_out={}",
                self.balance.clamp(-100., 100.) / 100.
            ));
            if self.width != 100. {
                f.push(format!(
                    "extrastereo=m={}",
                    self.width.clamp(0., 250.) / 100.
                ))
            }
            if self.widen {
                f.push(format!(
                    "stereowiden=delay={}:feedback={}:crossfeed={}:drymix={}",
                    self.wide_delay.clamp(1., 100.),
                    self.feedback.clamp(0., 90.) / 100.,
                    self.crossfeed.clamp(0., 80.) / 100.,
                    self.dry.clamp(0., 100.) / 100.
                ))
            }
            if self.headphones {
                f.push("earwax".into())
            }
        }
        if self.spatial {
            f.push(format!(
                "apulsator=hz={}:amount=0.8",
                self.rotate_hz.clamp(0.1, 5.)
            ))
        }
        if self.chorus {
            f.push("chorus=0.6:0.8:45:0.35:0.3:2".into())
        }
        if self.phaser {
            f.push("aphaser".into())
        }
        if self.tremolo {
            f.push("tremolo=f=5:d=0.45".into())
        }
        if self.reverb > 0. {
            let r = self.room.clamp(10., 100.);
            let d = self.reverb.clamp(0., 100.) / 200.;
            f.push(format!(
                "aecho=0.85:0.85:{r}|{}|{}|{}:{d}|{}|{}|{}",
                r * 1.7,
                r * 2.6,
                r * 3.7,
                d * 0.7,
                d * 0.45,
                d * 0.2
            ));
        }
        if self.echo > 0. {
            f.push(format!(
                "aecho=0.8:0.9:350:{}",
                self.echo.clamp(0., 100.) / 125.
            ))
        }
        if self.compressor {
            f.push(format!(
                "acompressor=threshold={:.6}:ratio={}:attack={}:release={}:makeup={:.5}:knee={}:detection={}",
                10f64.powf(self.threshold.clamp(-50., 0.) / 20.),
                self.ratio.clamp(1., 20.),
                self.attack.clamp(0.1, 500.),
                self.release.clamp(5., 2000.),
                10f64.powf(self.makeup.clamp(0., 24.) / 20.),self.knee.clamp(1.,8.),if self.peak{"peak"}else{"rms"}
            ))
        }
        if self.normalize {
            f.push("dynaudnorm=f=80:g=5:m=5".into())
        }
        if f.is_empty() {
            return String::new();
        }
        if self.limiter {
            f.push("alimiter=limit=0.97:level=false:latency=true".into())
        }
        format!("lavfi=[{}]", f.join(","))
    }
}
#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Picture {
    pub brightness: f64,
    pub contrast: f64,
    pub saturation: f64,
    pub hue: f64,
    pub gamma: f64,
    pub zoom: f64,
    pub rotate: usize,
    pub deinterlace: bool,
    pub flip: bool,
    pub mirror: bool,
    pub negative: bool,
    pub sharpen: f64,
    pub gray: bool,
    pub sepia: bool,
    pub crop: f64,
    pub denoise: bool,
}
