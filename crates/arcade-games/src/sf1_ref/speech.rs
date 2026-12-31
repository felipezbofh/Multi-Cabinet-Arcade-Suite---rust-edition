//! The announcer and the fighters' calls, spoken by the macOS `say` voices. They are
//! made once in the background at start-up; elsewhere the game is simply wordless.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// Text and voice of every spoken line.
pub const LINES: &[(&str, &str)] = &[
    ("Round one", "Daniel"),
    ("Round two", "Daniel"),
    ("Round three", "Daniel"),
    ("Round four", "Daniel"),
    ("Final round", "Daniel"),
    ("Fight!", "Daniel"),
    ("You win!", "Daniel"),
    ("You lose!", "Daniel"),
    ("Japan", "Daniel"),
    ("U S A", "Daniel"),
    ("China", "Daniel"),
    ("England", "Daniel"),
    ("Thailand", "Daniel"),
    ("Ember shot!", "Fred"),
    ("Rising star!", "Fred"),
    ("Cyclone!", "Fred"),
];

type Clips = Mutex<HashMap<&'static str, Arc<Vec<f32>>>>;

fn clips() -> &'static Clips {
    static CLIPS: OnceLock<Clips> = OnceLock::new();
    CLIPS.get_or_init(Clips::default)
}

pub fn clip(text: &str) -> Option<Arc<Vec<f32>>> {
    clips().lock().ok()?.get(text).cloned()
}

/// Starts making the lines in the background. Does nothing without `say`.
pub fn prepare() {
    static STARTED: OnceLock<()> = OnceLock::new();
    if !cfg!(target_os = "macos") || STARTED.set(()).is_err() {
        return;
    }
    std::thread::spawn(|| {
        let stamp = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!("global-brawl-speech-{}-{stamp}", std::process::id()));
        // Fails if the directory already exists, so nothing planted gets read.
        if std::fs::create_dir(&dir).is_err() {
            return;
        }
        for &(text, voice) in LINES {
            let rate = if voice == "Fred" { "245" } else { "225" };
            let path = dir.join("line.wav");
            let done = std::process::Command::new("/usr/bin/say")
                .args(["-v", voice, "-r", rate, "--data-format=LEI16@22050", "-o"])
                .arg(&path)
                .arg(text)
                .status()
                .is_ok_and(|s| s.success());
            if let Some(clip) = done.then(|| std::fs::read(&path).ok()).flatten().and_then(|w| decode(&w)) {
                if let Ok(mut map) = clips().lock() {
                    map.insert(text, Arc::new(clip));
                }
            }
            let _ = std::fs::remove_file(&path);
        }
        let _ = std::fs::remove_dir(&dir);
    });
}

/// Reads the samples of a 16-bit mono WAV, trims the silence and sets the level.
fn decode(wav: &[u8]) -> Option<Vec<f32>> {
    let mut at = 12;
    while at + 8 <= wav.len() {
        let size = u32::from_le_bytes(wav[at + 4..at + 8].try_into().ok()?) as usize;
        if &wav[at..at + 4] == b"data" {
            let data = &wav[at + 8..wav.len().min((at + 8).saturating_add(size))];
            let samples: Vec<f32> = data.chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]]))).collect();
            let peak = samples.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
            let first = samples.iter().position(|v| v.abs() > peak * 0.03)?;
            let last = samples.iter().rposition(|v| v.abs() > peak * 0.03)?;
            return Some(samples[first..=last].iter().map(|v| v / peak * 0.8).collect());
        }
        at += 8 + size + (size & 1);
    }
    None
}
