//! sound.js: interface sounds synthesized from a few notes, no audio files. Off by default (`ui.sound`); Lite mutes
//! them. This is the plan table, the gain law, the preference gate, the click de-bounce and a PCM renderer (mono f32)
//! that the shell hands to the audio device. The device sink itself is a gap (see U2-NOTES): `Player` takes any sink.

pub const MASTER: f64 = 0.22;
pub const CLICK_GAP_MS: u64 = 45;
pub const RATE: u32 = 44_100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Triangle,
    Square,
    Sawtooth,
}

/// A note: start (s), start and end pitch (Hz), length (s), wave, relative gain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Note {
    pub t: f64,
    pub f: f64,
    pub to: f64,
    pub d: f64,
    pub wave: Wave,
    pub g: f64,
}

const fn n(t: f64, f: f64, to: f64, d: f64, wave: Wave, g: f64) -> Note {
    Note {
        t,
        f,
        to,
        d,
        wave,
        g,
    }
}

pub const CUES: [&str; 7] = [
    "click",
    "toggle-on",
    "toggle-off",
    "success",
    "error",
    "launch",
    "ready",
];

pub fn plan(name: &str) -> Option<&'static [Note]> {
    use Wave::*;
    static CLICK: [Note; 1] = [n(0.0, 520.0, 660.0, 0.06, Triangle, 0.5)];
    static ON: [Note; 2] = [
        n(0.0, 600.0, 760.0, 0.05, Triangle, 0.45),
        n(0.045, 900.0, 900.0, 0.05, Sine, 0.3),
    ];
    static OFF: [Note; 2] = [
        n(0.0, 760.0, 600.0, 0.05, Triangle, 0.45),
        n(0.045, 480.0, 480.0, 0.05, Sine, 0.3),
    ];
    static OK: [Note; 2] = [
        n(0.0, 587.0, 587.0, 0.12, Sine, 0.45),
        n(0.09, 880.0, 880.0, 0.2, Sine, 0.45),
    ];
    static ERR: [Note; 1] = [n(0.0, 220.0, 150.0, 0.22, Square, 0.2)];
    static LAUNCH: [Note; 2] = [
        n(0.0, 180.0, 520.0, 0.34, Sawtooth, 0.18),
        n(0.05, 360.0, 1040.0, 0.3, Sine, 0.35),
    ];
    static READY: [Note; 2] = [
        n(0.0, 660.0, 660.0, 0.14, Sine, 0.5),
        n(0.1, 880.0, 880.0, 0.2, Sine, 0.5),
    ];
    Some(match name {
        "click" => &CLICK,
        "toggle-on" => &ON,
        "toggle-off" => &OFF,
        "success" => &OK,
        "error" => &ERR,
        "launch" => &LAUNCH,
        "ready" => &READY,
        _ => return None,
    })
}

/// Peak gain for a volume 0..1: quadratic, so the low settings are really quiet.
pub fn sound_gain(volume: f64) -> f64 {
    MASTER * volume.clamp(0.0, 1.0).powi(2)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prefs {
    pub on: bool,
    pub volume: f64,
}

/// `ui.sound` on and not Lite; `ui.sound_volume` is a percent (default 40).
pub fn sound_prefs(ui: &serde_json::Value) -> Prefs {
    let on = ui
        .get("sound")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
        && ui.get("lite").and_then(serde_json::Value::as_bool) != Some(true);
    let vol = ui
        .get("sound_volume")
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(40.0);
    Prefs {
        on,
        volume: if on {
            (vol / 100.0).clamp(0.0, 1.0)
        } else {
            0.0
        },
    }
}

fn osc(wave: Wave, phase: f64) -> f64 {
    let p = phase.rem_euclid(1.0);
    match wave {
        Wave::Sine => (p * std::f64::consts::TAU).sin(),
        Wave::Triangle => 1.0 - 4.0 * (p - 0.5).abs(),
        Wave::Square => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        Wave::Sawtooth => 2.0 * p - 1.0,
    }
}

/// Render a cue to mono samples: the pitch ramps exponentially, the gain rises over 15 ms and decays to silence
/// (exponential ramps, like the Web Audio graph of the JS). None for an unknown cue or silence.
pub fn render(name: &str, volume: f64) -> Option<Vec<f32>> {
    let notes = plan(name)?;
    let peak = sound_gain(volume);
    if peak <= 0.0 {
        return None;
    }
    let total = notes.iter().map(|n| n.t + n.d + 0.02).fold(0.0, f64::max);
    let len = (total * f64::from(RATE)).ceil() as usize + 1;
    let mut out = vec![0f32; len];
    for note in notes {
        let start = (note.t * f64::from(RATE)) as usize;
        let count = ((note.d + 0.02) * f64::from(RATE)) as usize;
        let mut phase = 0.0;
        for i in 0..count {
            let x = i as f64 / f64::from(RATE);
            let hz = if x <= note.d {
                note.f * (note.to / note.f).powf(x / note.d)
            } else {
                note.to
            };
            phase += hz / f64::from(RATE);
            let amp = peak * note.g;
            let env = if x < 0.015 {
                // 0.0001 -> amp over 15 ms
                0.0001 * (amp / 0.0001).powf(x / 0.015)
            } else if x <= note.d {
                amp * (0.0001 / amp).powf((x - 0.015) / (note.d - 0.015).max(1e-6))
            } else {
                0.0
            };
            if let Some(s) = out.get_mut(start + i) {
                *s += (osc(note.wave, phase) * env) as f32;
            }
        }
    }
    Some(out)
}

/// The app-wide cue gate: settings, volume and the click de-bounce (a burst of clicks plays once).
#[derive(Default)]
pub struct Player {
    last_click: Option<u64>,
}

impl Player {
    /// Samples to play now, or None (off, silent, unknown, or debounced).
    pub fn cue(&mut self, name: &str, ui: &serde_json::Value, now_ms: u64) -> Option<Vec<f32>> {
        let p = sound_prefs(ui);
        if !p.on {
            return None;
        }
        if name == "click" {
            if self
                .last_click
                .is_some_and(|l| now_ms.saturating_sub(l) < CLICK_GAP_MS)
            {
                return None;
            }
            self.last_click = Some(now_ms);
        }
        render(name, p.volume)
    }
}

/// Which elements click: buttons, menu rows, tabs, segmented buttons, filter chips (never disabled ones).
pub fn clicks(role: &str, disabled: bool) -> bool {
    !disabled
        && matches!(
            role,
            "button"
                | "menuitem"
                | "menuitemradio"
                | "menuitemcheckbox"
                | "option"
                | "tab"
                | "segment"
                | "chip"
        )
}

/// A switch toggled: on/off cue.
pub fn toggle_cue(on: bool) -> &'static str {
    if on {
        "toggle-on"
    } else {
        "toggle-off"
    }
}

/// A toast of this kind sounds: only success and error.
pub fn toast_cue(kind: &str) -> Option<&'static str> {
    match kind {
        "success" => Some("success"),
        "error" => Some("error"),
        _ => None,
    }
}

/// RIFF/WAVE, 16-bit mono PCM, from samples in -1..1 (what a system player takes on the command line).
pub fn wav(samples: &[f32]) -> Vec<u8> {
    let data = (samples.len() * 2) as u32;
    let mut v = Vec::with_capacity(44 + data as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes()); // PCM
    v.extend_from_slice(&1u16.to_le_bytes()); // mono
    v.extend_from_slice(&RATE.to_le_bytes());
    v.extend_from_slice(&(RATE * 2).to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        v.extend_from_slice(&((s.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16).to_le_bytes());
    }
    v
}

/// The system players to try, in order (no audio crate: nothing new to link, and nothing runs until a cue plays).
pub fn players(file: &str) -> Vec<(&'static str, Vec<String>)> {
    if cfg!(windows) {
        let ps = format!("(New-Object Media.SoundPlayer '{file}').PlaySync()");
        vec![(
            "powershell",
            vec!["-NoProfile".into(), "-Command".into(), ps],
        )]
    } else if cfg!(target_os = "macos") {
        vec![("afplay", vec![file.into()])]
    } else {
        vec![
            ("pw-play", vec![file.into()]),
            ("paplay", vec![file.into()]),
            ("aplay", vec!["-q".into(), file.into()]),
        ]
    }
}

/// Play on a plain thread: write the WAV to the temp folder, run the first player that starts, delete the file. A cue
/// that cannot play is dropped silently (sound is a nicety, never an error).
pub fn play_async(samples: Vec<f32>) {
    std::thread::spawn(move || {
        let path = std::env::temp_dir().join(format!(
            "vortexmc-cue-{}-{}.wav",
            std::process::id(),
            samples.len()
        ));
        if std::fs::write(&path, wav(&samples)).is_err() {
            return;
        }
        let file = path.to_string_lossy().into_owned();
        for (cmd, args) in players(&file) {
            if let Ok(mut child) = std::process::Command::new(cmd)
                .args(args)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
            {
                let _ = child.wait();
                break;
            }
        }
        let _ = std::fs::remove_file(path);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_cue_has_a_plan_and_the_table_matches_the_js() {
        for c in CUES {
            assert!(plan(c).is_some(), "{c}");
        }
        assert!(plan("nope").is_none());
        assert_eq!(
            plan("click").unwrap()[0],
            Note {
                t: 0.0,
                f: 520.0,
                to: 660.0,
                d: 0.06,
                wave: Wave::Triangle,
                g: 0.5
            }
        );
        assert_eq!(plan("launch").unwrap().len(), 2);
        assert_eq!(plan("error").unwrap()[0].wave, Wave::Square);
        assert_eq!(plan("ready").unwrap()[1].t, 0.1);
    }

    #[test]
    fn gain_is_quadratic_and_clamped() {
        assert_eq!(sound_gain(0.0), 0.0);
        assert!((sound_gain(1.0) - 0.22).abs() < 1e-12);
        assert!((sound_gain(0.5) - 0.055).abs() < 1e-12);
        assert!((sound_gain(9.0) - 0.22).abs() < 1e-12);
        assert_eq!(sound_gain(-1.0), 0.0);
    }

    #[test]
    fn prefs_off_by_default_and_lite_mutes() {
        assert_eq!(
            sound_prefs(&json!({})),
            Prefs {
                on: false,
                volume: 0.0
            }
        );
        assert_eq!(
            sound_prefs(&json!({"sound": true})),
            Prefs {
                on: true,
                volume: 0.4
            }
        );
        assert_eq!(
            sound_prefs(&json!({"sound": true, "sound_volume": 150})).volume,
            1.0
        );
        assert_eq!(
            sound_prefs(&json!({"sound": true, "lite": true})),
            Prefs {
                on: false,
                volume: 0.0
            }
        );
    }

    #[test]
    fn render_is_bounded_nonsilent_and_finite() {
        for c in CUES {
            let s = render(c, 1.0).unwrap();
            let peak = s.iter().fold(0f32, |m, x| m.max(x.abs()));
            assert!(
                peak > 0.01 && peak <= 0.22 * 1.0 * 1.0 + 0.001,
                "{c} peak {peak}"
            );
            assert!(s.iter().all(|x| x.is_finite()));
            // ends in silence (no click at the end)
            assert!(s[s.len() - 5..].iter().all(|x| x.abs() < 1e-3), "{c}");
        }
        assert!(render("click", 0.0).is_none());
        assert!(render("nope", 1.0).is_none());
        // length follows the plan: error is 0.22 s + 20 ms
        let e = render("error", 1.0).unwrap();
        assert!((e.len() as f64 / f64::from(RATE) - 0.24).abs() < 0.01);
    }

    #[test]
    fn quieter_volume_is_quieter() {
        let loud = render("success", 1.0)
            .unwrap()
            .iter()
            .fold(0f32, |m, x| m.max(x.abs()));
        let soft = render("success", 0.3)
            .unwrap()
            .iter()
            .fold(0f32, |m, x| m.max(x.abs()));
        assert!(soft < loud * 0.2);
    }

    #[test]
    fn player_gates_on_prefs_and_debounces_clicks() {
        let on = json!({"sound": true, "sound_volume": 50});
        let mut p = Player::default();
        assert!(p.cue("click", &json!({}), 0).is_none());
        assert!(p.cue("click", &on, 1000).is_some());
        assert!(p.cue("click", &on, 1044).is_none());
        assert!(p.cue("click", &on, 1045).is_some());
        // only clicks are debounced
        assert!(p.cue("success", &on, 1045).is_some());
        assert!(p.cue("success", &on, 1046).is_some());
        assert!(p.cue("nope", &on, 5000).is_none());
    }

    #[test]
    fn hooks() {
        assert!(
            clicks("button", false)
                && clicks("tab", false)
                && !clicks("button", true)
                && !clicks("label", false)
        );
        assert_eq!(
            (toggle_cue(true), toggle_cue(false)),
            ("toggle-on", "toggle-off")
        );
        assert_eq!(
            (toast_cue("success"), toast_cue("error"), toast_cue("info")),
            (Some("success"), Some("error"), None)
        );
    }

    #[test]
    fn wav_header_and_samples() {
        let w = wav(&[0.0, 1.0, -1.0, 2.0]);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()), 36 + 8);
        assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()), RATE);
        assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()), 8);
        assert_eq!(i16::from_le_bytes(w[46..48].try_into().unwrap()), i16::MAX);
        assert_eq!(i16::from_le_bytes(w[48..50].try_into().unwrap()), -i16::MAX);
        assert_eq!(i16::from_le_bytes(w[50..52].try_into().unwrap()), i16::MAX); // clipped, never wrapped
        assert_eq!(w.len(), 44 + 8);
    }

    #[test]
    fn a_player_command_exists_for_this_platform() {
        let p = players("/tmp/x.wav");
        assert!(!p.is_empty() && p.iter().all(|(c, a)| !c.is_empty() && !a.is_empty()));
    }
}
