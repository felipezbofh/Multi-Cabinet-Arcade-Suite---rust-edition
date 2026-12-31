//! The tunes, composed for this game in a CPS-1 arcade fighting-game style.
//! Each character in `lead`, `harmony`, `bass`, and `drums` is one sixteenth-note step:
//! `0`-`9`, `a`-`e` pick a degree of the tune's scale, `.` rests, and `-` holds.
//! `chords` advances once per quarter-note beat (`(step / 4) % chords.len()`),
//! forming a triad (`d`, `d+2`, `d+4`) inside the tune's scale.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instrument {
    FmBrass,
    OverdriveGuitar,
    ShakuhachiLead,
    KotoPluck,
    SynthSaw,
    PipeOrgan,
    MuayHorns,
}

pub struct Tune {
    pub bpm: f32,
    /// Frequency of degree 0.
    pub root: f32,
    /// Semitones above the root for each degree within one octave.
    pub scale: &'static [u8],
    pub lead: &'static str,
    /// Counter-melody / 16th-note arp line.
    pub harmony: &'static str,
    /// Two octaves below the lead.
    pub bass: &'static str,
    /// Quarter-note chord roots inside `scale`.
    pub chords: &'static str,
    /// Exact 16-step pattern: `k` kick, `s` snare, `h` closed hat, `o` open hat, `t` tom.
    pub drums: &'static str,
    pub instrument: Instrument,
    pub looped: bool,
}

const ROCK: &str = "k.h.s.hok.k.s.ho";
const DRIVE: &str = "k.hhs.hhk.hhs.os";
const MARCH: &str = "k..ks.hsk.k.s.ts";
const SOFT: &str = "k...h.o.s...h.o.";
const SPRINT: &str = "khhks.hhk.hks.ts";
const BOSS: &str = "khhks.okkkhks.ts";
const SILENT: &str = "................";

macro_rules! tune {
    (
        $bpm:literal,
        $root:literal,
        $scale:expr,
        $inst:expr,
        $looped:literal,
        $drums:expr,
        $lead:expr,
        $harmony:expr,
        $bass:expr,
        $chords:expr
    ) => {
        Tune {
            bpm: $bpm as f32,
            root: $root as f32,
            scale: $scale,
            lead: $lead,
            harmony: $harmony,
            bass: $bass,
            chords: $chords,
            drums: $drums,
            instrument: $inst,
            looped: $looped,
        }
    };
}

const MINOR: &[u8] = &[0, 2, 3, 5, 7, 8, 10];
const MAJOR: &[u8] = &[0, 2, 4, 5, 7, 9, 11];
const PENTA: &[u8] = &[0, 2, 4, 7, 9];
const HIRAJOSHI: &[u8] = &[0, 2, 3, 7, 8];
const BLUES: &[u8] = &[0, 3, 5, 6, 7, 10];
const DORIAN: &[u8] = &[0, 2, 3, 5, 7, 9, 10];
const PHRYGIAN: &[u8] = &[0, 1, 4, 5, 7, 8, 10];

/// Heroic 8-bar (128-step) arcade title/attract anthem.
pub const TITLE: Tune = tune!(
    148,
    329.63,
    MINOR,
    Instrument::FmBrass,
    true,
    DRIVE,
    // A section: punchy rising brass hook -> answer; B section: soaring chorus
    concat!(
        "0-.02.3-4---2-0-3-.35.6-7-----..",
        "7-.65.4-3-2-0-2-4-5-4-3-4-----..",
        "7---9-7-a---9-7-8---7-5-7-----..",
        "5-7-8-a-b---a-8-7-6-4-2-0-----.."
    ),
    concat!(
        "4.2.4.7.4.2.4.7.5.3.5.8.5.3.5.8.",
        "4.2.4.7.3.1.3.6.4.2.4.7.4.2.4...",
        "7.4.7.9.a.5.a.c.8.5.8.a.7.4.7.9.",
        "5.3.5.8.b.7.b.d.9.7.6.4.4.2.0..."
    ),
    concat!(
        "0.0.0.0.0.0.2.0.3.3.3.3.3.3.5.3.",
        "5.5.5.5.3.3.3.3.4.4.4.4.4.4.6.4.",
        "0.0.4.0.3.3.5.3.5.5.5.5.4.4.6.4.",
        "3.3.5.3.5.5.7.5.4.4.4.4.0.0.2.0."
    ),
    "00003333553344440033554433554400"
);

/// One 8-bar (128-step) A+B theme per stage, each with its own instrument & identity.
pub const STAGE_TUNES: [Tune; 10] = [
    // 0: Japan Dojo (Bonzen) - Heroic martial-arts Hirajoshi brass
    tune!(
        148,
        440.0,
        HIRAJOSHI,
        Instrument::FmBrass,
        true,
        ROCK,
        concat!(
            "0-.23-2-0-.4-3-.5-.43-4-5---7-..",
            "8-7-5-43-.45-32-0-2-3-2-0-----..",
            "5---7-8-a---8-7-5-3-4-5-7-----..",
            "8---7-5-4-3-2-0-3-4-5-3-0-----.."
        ),
        concat!(
            "0.3.2.3.0.3.2.3.1.4.3.4.2.5.4.5.",
            "3.5.4.5.1.3.2.3.0.3.2.3.0.2.3...",
            "5.3.5.7.8.5.8.a.5.3.4.5.7.5.4.3.",
            "3.5.7.5.4.3.2.0.1.3.4.2.0.2.0..."
        ),
        concat!(
            "0.0.0.3.0.0.0.2.1.1.1.4.0.0.0.2.",
            "3.3.3.5.1.1.1.3.0.0.0.2.0.0.2.0.",
            "0.0.3.0.3.3.5.3.1.1.4.1.2.2.4.2.",
            "3.3.5.3.2.2.0.2.1.1.4.1.0.0.2.0."
        ),
        "00001122331100000033112233221100"
    ),
    // 1: Japan Temple (Kage) - Urgent shinobi koto sprint
    tune!(
        152,
        392.0,
        HIRAJOSHI,
        Instrument::KotoPluck,
        true,
        SPRINT,
        concat!(
            "5.3.5.7.5.4.3.2.3.2.3.5.4.2.0...",
            "7.5.7.8.a.8.7.5.4.3.2.3.0-------",
            "8.7.5.4.5.7.8.a.7.5.4.3.4.5.7...",
            "a.8.7.5.7.5.4.2.3.2.1.2.0-----.."
        ),
        concat!(
            "0.2.3.2.0.2.3.2.1.3.4.3.0.2.3.2.",
            "2.4.5.4.3.5.7.5.1.3.2.1.0.2.0...",
            "3.5.7.5.3.5.7.5.2.4.5.4.1.3.4.3.",
            "5.7.8.7.3.5.4.3.1.3.2.1.0.2.0..."
        ),
        concat!(
            "0.0.3.0.0.0.2.0.1.1.4.1.0.0.2.0.",
            "2.2.5.2.3.3.5.3.1.1.4.1.0.0.0.2.",
            "3.3.5.3.3.3.5.3.2.2.4.2.1.1.4.1.",
            "3.3.5.3.2.2.4.2.1.1.3.1.0.0.2.0."
        ),
        "00001100223311003333221133221100"
    ),
    // 2: USA Harbor (Duke) - High-energy 90s American rock guitar
    tune!(
        156,
        392.0,
        BLUES,
        Instrument::OverdriveGuitar,
        true,
        DRIVE,
        concat!(
            "0.0.2.3.-.4.3.2.0.0.2.3.-.6.5.4.",
            "6.6.5.4.-.3.2.0.2.3.2.0.-...0.1.",
            "6---8-6-5---3-2-3.4.5.6.8-----..",
            "9---8-6-5-3-2-0-2.3.4.3.2---0---"
        ),
        concat!(
            "0.3.4.3.0.3.4.3.0.3.4.3.2.4.5.4.",
            "2.4.6.4.0.3.4.3.4.2.0.2.0.2.3...",
            "6.4.6.8.5.3.5.7.3.5.6.8.6.4.6.8.",
            "7.5.7.9.5.3.2.0.4.2.4.2.0.2.0..."
        ),
        concat!(
            "0.0.0.0.2.2.2.2.0.0.0.0.4.4.3.2.",
            "2.2.2.2.0.0.0.0.4.4.3.3.2.2.0.1.",
            "0.0.2.0.3.3.5.3.4.4.4.4.0.0.3.0.",
            "5.5.4.4.3.3.2.2.4.4.3.2.0.0.2.0."
        ),
        "00220043220043200033440054324300"
    ),
    // 3: USA Warehouse (Tank) - Heavy syncopated funk-rock brass
    tune!(
        142,
        349.23,
        DORIAN,
        Instrument::FmBrass,
        true,
        ROCK,
        concat!(
            "0..2..4.6-..4...7..6..4.2-..4...",
            "0..2..4.6-..7...9..7..6.4-..2.1.",
            "7-..7.6.4-..2.4.6-..6.4.7-----..",
            "a-..9.7.6-..4.2.4.5.6.4.2---0---"
        ),
        concat!(
            "0.4.2.4.0.4.2.4.3.6.4.6.2.5.4.5.",
            "0.4.2.4.3.6.4.6.5.7.6.4.2.4.2...",
            "4.7.6.4.2.4.6.4.3.6.4.3.4.6.7...",
            "7.a.9.7.4.6.4.2.1.4.2.4.0.2.0..."
        ),
        concat!(
            "00.0..3.00.0..6.55.5..4.33.3..4.",
            "00.0..3.00.0..6.44.4..3.22.2..4.",
            "33.3..6.22.2..4.55.5..3.44.4..6.",
            "66.6..5.44.4..2.33.3..4.00.0..2."
        ),
        "00003322003344223322554466443300"
    ),
    // 4: China Market (Wei) - Upbeat festival koto + sparkling arps
    tune!(
        154,
        440.0,
        PENTA,
        Instrument::KotoPluck,
        true,
        DRIVE,
        concat!(
            "5.5.7.5.3.3.5.3.2.3.5.7.8---7---",
            "a.a.8.7.5.7.8.a.7.5.3.2.0-------",
            "8.7.8.a.c---a-8-7.5.7.8.a-----..",
            "c.a.8.7.5.3.5.7.8.7.5.3.5-------"
        ),
        concat!(
            "0.2.3.5.0.2.3.5.1.3.4.6.3.5.7.5.",
            "5.3.5.8.2.4.5.7.1.3.2.1.0.2.3...",
            "3.5.7.8.5.8.a.8.2.5.7.5.5.7.8...",
            "7.5.3.5.2.3.5.3.1.3.4.2.0.2.3..."
        ),
        concat!(
            "0.3.0.3.2.4.2.4.1.3.1.3.0.3.4.3.",
            "3.5.3.5.2.4.2.4.1.3.4.3.0.2.0.2.",
            "3.3.5.3.0.0.3.0.2.2.4.2.3.3.5.3.",
            "5.5.3.5.2.2.4.2.1.1.4.1.0.0.3.0."
        ),
        "00221103332211003300223355221100"
    ),
    // 5: China Mountain (Shen) - Atmospheric flowing shakuhachi master theme
    tune!(
        136,
        329.63,
        PENTA,
        Instrument::ShakuhachiLead,
        true,
        SOFT,
        concat!(
            "0---2-3-5-----3-2---3-5-7-------",
            "8---7-5-3-----2-3---2-0-0-------",
            "5---7-8-a-----8-7---5-3-5-------",
            "8---a-c-a-----8-7---5-3-2---0---"
        ),
        concat!(
            "0.2.3.2.0.2.3.2.1.3.5.3.2.4.5.4.",
            "3.5.7.5.1.3.2.1.1.3.2.0.0.2.0...",
            "2.4.5.4.5.7.8.7.2.4.5.4.2.4.5...",
            "3.5.8.5.5.7.8.7.2.4.3.2.0.2.0..."
        ),
        concat!(
            "0...0...3...3...1...1...4...4...",
            "3...3...2...2...1...4...0...0...",
            "2...2...3...3...1...1...2...4...",
            "3...5...3...3...2...1...0...0..."
        ),
        "00003333111144443322110022331100"
    ),
    // 6: England Bridge (Brutus) - Bold anthem rock march
    tune!(
        146,
        329.63,
        MAJOR,
        Instrument::OverdriveGuitar,
        true,
        MARCH,
        concat!(
            "0.0.4.4.5.5.4-..3.3.2.2.1.1.0-..",
            "4.4.3.3.2.2.1-..4.6.7.4.2.1.0-..",
            "7---5-4-7---8-7-5---4-3-4-----..",
            "9---7-5-4-5-4-2-0.2.4.7.4---0---"
        ),
        concat!(
            "0.2.4.2.3.5.4.2.1.3.2.4.1.3.0.2.",
            "4.6.3.5.2.4.1.3.4.6.4.2.1.3.0...",
            "4.7.5.4.4.7.8.7.3.5.4.3.4.6.4...",
            "5.9.7.5.4.2.4.2.0.2.4.2.0.2.0..."
        ),
        concat!(
            "0.4.0.4.3.0.3.0.4.1.4.1.0.4.0.0.",
            "4.0.3.0.2.4.1.4.4.4.2.2.0.4.0.2.",
            "0.0.4.0.3.3.5.3.4.4.4.4.0.0.4.0.",
            "5.5.3.3.4.4.2.2.0.0.4.4.0.0.4.0."
        ),
        "00334400432144000033440053420000"
    ),
    // 7: England Alley (Reeve) - Gothic high-speed pipe-organ metal
    tune!(
        152,
        293.66,
        DORIAN,
        Instrument::PipeOrgan,
        true,
        SPRINT,
        concat!(
            "0-2-3-4-7---6-4-3-4-6-3-4-------",
            "7-8-9-7-6---4-3-4-3-2-1-0-------",
            "4.6.7.9.7.6.4.2.3.4.6.7.9-----..",
            "b.9.7.6.7.6.4.3.4.2.3.1.0-----.."
        ),
        concat!(
            "0.3.4.3.4.6.4.3.2.4.6.4.0.2.4.2.",
            "4.7.6.4.3.6.4.3.1.4.2.1.0.2.0...",
            "4.2.6.4.7.4.6.4.3.1.4.3.4.6.7...",
            "7.4.9.7.4.6.4.3.2.4.3.1.0.2.0..."
        ),
        concat!(
            "0.0.4.0.3.3.6.3.0.0.4.0.6.6.4.4.",
            "3.3.6.3.2.2.5.2.1.1.4.1.0.0.4.0.",
            "4.4.6.4.3.3.5.3.2.2.4.2.3.3.6.3.",
            "5.5.4.4.3.3.2.2.1.1.4.1.0.0.4.0."
        ),
        "00330064332211004433223354321100"
    ),
    // 8: Thailand Ring (Niran) - Triumphant stadium Muay Thai horns
    tune!(
        144,
        392.0,
        MAJOR,
        Instrument::MuayHorns,
        true,
        ROCK,
        concat!(
            "4.7.9.7.6-5.4...3.5.7.5.4-3.2...",
            "4.7.9.b.a-9.7...8.7.6.5.4-------",
            "7---9-b-a---9-7-8---7-5-4-----..",
            "5---7-9-b---a-9-7.5.4.2.0-------"
        ),
        concat!(
            "0.4.2.4.3.5.4.2.1.3.5.3.2.4.2.0.",
            "0.4.2.4.5.7.5.3.4.6.5.3.4.2.4...",
            "4.7.5.7.5.8.7.5.4.6.5.3.4.2.4...",
            "3.5.7.5.5.8.7.5.4.2.3.1.0.2.0..."
        ),
        concat!(
            "0...4.0.3...0.3.4...1.4.0...4.0.",
            "0...4.0.5...3.5.4...4.2.0...4.0.",
            "4.4.0.4.5.5.3.5.4.4.2.4.0.0.4.0.",
            "3.3.5.3.5.5.3.5.4.4.2.2.0.0.4.0."
        ),
        "00334400005544004455440033554400"
    ),
    // 9: Thailand Throne (Arun Final Boss) - Relentless Phrygian organ boss anthem
    tune!(
        166,
        329.63,
        PHRYGIAN,
        Instrument::PipeOrgan,
        true,
        BOSS,
        concat!(
            "0100230-4-3-210-0100230-5-4-32..",
            "7877987-b-9-87..5-4-3-2-1-2-1-0-",
            "0.4.7.6.5.4.3.1.0.4.7.9.8-7-5-4-",
            "7.a.b.a.9.7.5.4.3.1.2.4.1-2-1-0-"
        ),
        concat!(
            "0.2.4.2.1.3.5.3.0.2.4.2.1.3.4.1.",
            "4.6.7.6.5.7.8.7.3.5.4.2.1.3.1.0.",
            "0.4.2.4.3.5.4.2.0.4.2.4.5.7.5.3.",
            "4.7.5.7.5.8.7.5.1.3.2.4.1.3.1.0."
        ),
        concat!(
            "0000000011111111000000006655441.",
            "0000444455553333222211110011001.",
            "00001111333311110000444455554444",
            "44445555333322221111222211110000"
        ),
        "00110064004455210011331144551100"
    ),
];

/// Upbeat world-map selection groove (64 steps).
pub const SELECT: Tune = tune!(
    144,
    392.0,
    MAJOR,
    Instrument::SynthSaw,
    true,
    ROCK,
    concat!(
        "0.2.4.7.6.4.2.4.1.3.5.8.7.5.3.5.",
        "4.2.4.7.9.7.4.2.3.5.4.2.1---0---"
    ),
    concat!(
        "4.2.4.2.3.1.3.1.5.3.5.3.4.2.4.2.",
        "4.2.4.7.5.3.5.3.1.3.2.0.1.3.0..."
    ),
    "0.0.4.0.1.1.4.1.3.3.5.3.4.4.0.4.",
    "0011334400334400"
);

/// Dramatic one-shot VS stinger (24 steps, non-looped).
pub const VERSUS: Tune = tune!(
    172,
    349.23,
    MINOR,
    Instrument::FmBrass,
    false,
    MARCH,
    "0.0.0.4-...3.4.7--------",
    "4.4.4.7-...6.7.b--------",
    "0.0.0.0...3.4.0---------",
    "003400"
);

/// Victorious one-shot round-clear fanfare (28 steps, finishes well under 600 frames).
pub const ROUND_WON: Tune = tune!(
    168,
    392.0,
    MAJOR,
    Instrument::FmBrass,
    false,
    MARCH,
    "0.2.4.7-..4.7-..9-7-9-------",
    "2.4.7.9-..7.9-..b-9-b-------",
    "0.......4...0...4...0-------",
    "0040400"
);

/// High-tempo bonus stage hype theme (64 steps).
pub const BONUS: Tune = tune!(
    176,
    440.0,
    PENTA,
    Instrument::SynthSaw,
    true,
    DRIVE,
    concat!(
        "0.2.3.5.3.2.0.2.3.5.7.8.7.5.3.2.",
        "5.3.5.7.8.7.5.3.2.3.5.3.2.0.2..."
    ),
    concat!(
        "2.0.2.3.0.2.3.2.5.3.5.3.2.3.2.0.",
        "3.5.3.2.5.3.2.0.1.2.3.2.0.2.0..."
    ),
    "0.0.3.3.0.0.4.4.3.3.5.5.1.1.4.4.",
    "0033004433221140"
);

/// Moody arcade Continue countdown theme (64 steps).
pub const CONTINUE: Tune = tune!(
    112,
    329.63,
    MINOR,
    Instrument::SynthSaw,
    true,
    SOFT,
    concat!(
        "4...3...2...1...0...1...2.......",
        "4...5...4...3...2...1...0-------"
    ),
    concat!(
        "0.2.4.2.0.2.3.2.0.2.4.2.1.3.2.1.",
        "0.2.4.2.3.5.4.2.1.3.2.1.0.2.0..."
    ),
    "0...0...5...5...3...3...4...4...",
    "0055334400332200"
);

/// Solemn one-shot Game Over cadence (32 steps).
pub const GAME_OVER: Tune = tune!(
    96,
    293.66,
    MINOR,
    Instrument::PipeOrgan,
    false,
    SILENT,
    "4-..3-..2-..1-..0---------------",
    "0-..2-..3-..4-..0---------------",
    "0...5...3...4...0---------------",
    "00543400"
);

/// Triumphant 8-bar (128-step) champion credits ending anthem.
pub const ENDING: Tune = tune!(
    132,
    392.0,
    MAJOR,
    Instrument::FmBrass,
    true,
    MARCH,
    concat!(
        "0...2.4.7-----4.5...4.2.4-------",
        "3...5.7.9-----7.8...7.6.7-------",
        "7...9.b.c-----b.a...9.7.9-------",
        "9...7.5.4---2-4-5...4.2.0-------"
    ),
    concat!(
        "0.2.4.2.4.7.4.2.3.5.4.2.4.2.0.2.",
        "1.3.5.3.5.9.5.3.4.6.5.4.4.7.4.2.",
        "4.7.9.7.7.c.9.7.5.8.7.5.4.7.9.7.",
        "5.9.7.5.4.2.4.2.3.5.4.2.0.2.4.2."
    ),
    concat!(
        "0.4.0.4.3.0.4.0.3.0.3.0.4.1.0.0.",
        "1.4.1.4.4.0.4.0.5.3.5.3.4.0.4.0.",
        "4.0.4.0.5.3.5.3.3.0.3.0.4.0.4.0.",
        "5.3.5.3.4.0.4.0.3.0.4.0.0.4.0.0."
    ),
    "00334400114455440033554433440000"
);

/// Retro synthwave high-score Name Entry groove (64 steps).
pub const NAME_ENTRY: Tune = tune!(
    134,
    349.23,
    PENTA,
    Instrument::SynthSaw,
    true,
    SOFT,
    concat!(
        "5.3.2.3.5.7.5...3.2.0.2.3.5.3...",
        "5.7.8.7.5.3.2...3.5.3.2.0-------"
    ),
    concat!(
        "0.2.3.2.0.2.3.2.1.3.4.3.1.3.4.3.",
        "2.4.5.4.2.4.5.4.1.3.2.1.0.2.0..."
    ),
    "0...3...1...4...2...5...1...4...",
    "0033114422551100"
);
