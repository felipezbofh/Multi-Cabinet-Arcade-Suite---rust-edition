use crate::audio::AudioEvent;
use crate::canvas::{Canvas, Color};
use crate::input::{ControllerProfileKind, InputState};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub enum GameId {
    Asteroids,
    Centipede,
    Defender,
    DigDug,
    DonkeyKong,
    Frogger,
    Galaga,
    Galaxian,
    SpaceInvaders,
    MissileCommand,
    MsPacMan,
    PacMan,
    QBert,
    StarWars,
    Tempest,
    Tmnt,
}

impl GameId {
    pub const ALL: [GameId; 16] = [
        GameId::Asteroids,
        GameId::Centipede,
        GameId::Defender,
        GameId::DigDug,
        GameId::DonkeyKong,
        GameId::Frogger,
        GameId::Galaga,
        GameId::Galaxian,
        GameId::SpaceInvaders,
        GameId::MissileCommand,
        GameId::MsPacMan,
        GameId::PacMan,
        GameId::QBert,
        GameId::StarWars,
        GameId::Tempest,
        GameId::Tmnt,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::Asteroids => "asteroids",
            Self::Centipede => "centipede",
            Self::Defender => "defender",
            Self::DigDug => "digdug",
            Self::DonkeyKong => "dkong",
            Self::Frogger => "frogger",
            Self::Galaga => "galaga",
            Self::Galaxian => "galaxian",
            Self::SpaceInvaders => "invaders",
            Self::MissileCommand => "missile",
            Self::MsPacMan => "mspacman",
            Self::PacMan => "pacman",
            Self::QBert => "qbert",
            Self::StarWars => "starwars",
            Self::Tempest => "tempest",
            Self::Tmnt => "tmnt",
        }
    }

    pub fn meta(self) -> GameMeta {
        match self {
            Self::Asteroids => GameMeta {
                id: self,
                title: "Asteroids",
                year: 1979,
                maker: "Atari",
                genre: "Vector Space Shooter",
                accent: Color::rgb(90, 230, 255),
                width: 1024,
                height: 768,
                is_vector: true,
                description: "Pilot a nimble triangular vector fighter through drifting asteroid fields and UFO ambushes.",
                controls: [
                    "Rotate Left/Right",
                    "Fire Laser",
                    "Thrust / Up",
                    "Hyperspace",
                ],
            },
            Self::Centipede => GameMeta {
                id: self,
                title: "Centipede",
                year: 1981,
                maker: "Atari",
                genre: "Fixed Arcade Shooter",
                accent: Color::rgb(120, 255, 110),
                width: 240,
                height: 256,
                is_vector: false,
                description: "Blast winding centipedes, dodging spiders, fleas, and scorpions in a mushroom garden.",
                controls: ["Move (2D)", "Rapid Fire", "Focus Slow", "Start"],
            },
            Self::Defender => GameMeta {
                id: self,
                title: "Defender",
                year: 1981,
                maker: "Williams",
                genre: "Scrolling Shoot 'Em Up",
                accent: Color::rgb(255, 140, 50),
                width: 304,
                height: 256,
                is_vector: false,
                description: "Patrol the wraparound alien planet with scanner radar, rescue humanoids, and unleash smart bombs.",
                controls: ["Thrust / Up-Down", "Laser Fire", "Smart Bomb", "Reverse / Hyper"],
            },
            Self::DigDug => GameMeta {
                id: self,
                title: "Dig Dug",
                year: 1982,
                maker: "Namco",
                genre: "Maze Action",
                accent: Color::rgb(255, 200, 60),
                width: 224,
                height: 288,
                is_vector: false,
                description: "Tunnel beneath strata of earth, inflate Pookas and Fygars until they pop, or crush them under boulders.",
                controls: ["Move / Dig", "Pump Harpoon", "Start", "Pause"],
            },
            Self::DonkeyKong => GameMeta {
                id: self,
                title: "Donkey Kong",
                year: 1981,
                maker: "Nintendo",
                genre: "Arcade Platformer",
                accent: Color::rgb(255, 70, 90),
                width: 224,
                height: 256,
                is_vector: false,
                description: "Climb girders, elevators, conveyor belts, and rivet stages to rescue Pauline from Donkey Kong.",
                controls: ["Move / Climb", "Jump", "Start", "Pause"],
            },
            Self::Frogger => GameMeta {
                id: self,
                title: "Frogger",
                year: 1981,
                maker: "Konami / Sega",
                genre: "Arcade Action",
                accent: Color::rgb(80, 240, 110),
                width: 224,
                height: 256,
                is_vector: false,
                description: "Cross five lanes of roaring traffic and ride logs and diving turtles across the treacherous river.",
                controls: ["Hop 4-Way", "Start", "Pause", "—"],
            },
            Self::Galaga => GameMeta {
                id: self,
                title: "Galaga",
                year: 1981,
                maker: "Namco",
                genre: "Fixed Space Shooter",
                accent: Color::rgb(80, 170, 255),
                width: 224,
                height: 288,
                is_vector: false,
                description: "Defeat formation waves, master Challenging Stages, and rescue captured fighters for Dual Fighter firepower.",
                controls: ["Move Left/Right", "Twin Laser", "Start", "Pause"],
            },
            Self::Galaxian => GameMeta {
                id: self,
                title: "Galaxian",
                year: 1979,
                maker: "Namco",
                genre: "Fixed Space Shooter",
                accent: Color::rgb(255, 95, 190),
                width: 224,
                height: 256,
                is_vector: false,
                description: "Classic formation space shooter with swooping flagships and escalating dive-bomb runs.",
                controls: ["Move Left/Right", "Fire Laser", "Start", "Pause"],
            },
            Self::SpaceInvaders => GameMeta {
                id: self,
                title: "Space Invaders",
                year: 1978,
                maker: "Taito / Midway",
                genre: "Fixed Shooter",
                accent: Color::rgb(90, 255, 120),
                width: 224,
                height: 256,
                is_vector: false,
                description: "Defend Earth behind destructible bunkers as the alien armada marches faster with every ship destroyed.",
                controls: ["Move Left/Right", "Fire Cannon", "Start", "Pause"],
            },
            Self::MissileCommand => GameMeta {
                id: self,
                title: "Missile Command",
                year: 1980,
                maker: "Atari",
                genre: "Trackball Defense",
                accent: Color::rgb(255, 90, 90),
                width: 256,
                height: 231,
                is_vector: false,
                description: "Command Alpha, Delta, and Omega missile batteries to intercept MIRVs, bombers, and smart bombs.",
                controls: ["Aim Crosshair", "Center Battery", "Left Battery", "Right Battery"],
            },
            Self::MsPacMan => GameMeta {
                id: self,
                title: "Ms. Pac-Man",
                year: 1982,
                maker: "Midway / GCC",
                genre: "Maze Chase",
                accent: Color::rgb(255, 225, 45),
                width: 224,
                height: 288,
                is_vector: false,
                description: "Chomp pellets across 4 unique mazes with bouncing fruits, intermissions, and Blinky, Pinky, Inky & Sue.",
                controls: ["4-Way Turn", "Start", "Pause", "—"],
            },
            Self::PacMan => GameMeta {
                id: self,
                title: "Pac-Man",
                year: 1980,
                maker: "Namco / Midway",
                genre: "Maze Chase",
                accent: Color::rgb(255, 225, 45),
                width: 224,
                height: 288,
                is_vector: false,
                description: "Navigate the classic maze, gobble dots and Power Pellets, and outsmart Blinky, Pinky, Inky, and Clyde.",
                controls: ["4-Way Turn", "Start (1P)", "Start (2P)", "Pause"],
            },
            Self::QBert => GameMeta {
                id: self,
                title: "Q*bert",
                year: 1982,
                maker: "Gottlieb",
                genre: "Isometric Puzzle",
                accent: Color::rgb(255, 165, 50),
                width: 240,
                height: 256,
                is_vector: false,
                description: "Hop across the isometric cube pyramid to match target colors while dodging Coily, Ugg, and Wrongway.",
                controls: ["Diagonal / 4-Way Hop", "Toggle Diag Mode", "Start", "Pause"],
            },
            Self::StarWars => GameMeta {
                id: self,
                title: "Star Wars",
                year: 1983,
                maker: "Atari",
                genre: "3D Vector Rail Shooter",
                accent: Color::rgb(255, 215, 65),
                width: 768,
                height: 640,
                is_vector: true,
                description: "Pilot Red Five through TIE Fighter dogfights, Death Star surface towers, and the Trench Exhaust Port.",
                controls: ["Aim Crosshair", "Quad Lasers", "Proton Torpedo", "Start"],
            },
            Self::Tempest => GameMeta {
                id: self,
                title: "Tempest",
                year: 1981,
                maker: "Atari",
                genre: "Vector Tube Shooter",
                accent: Color::rgb(70, 175, 255),
                width: 768,
                height: 640,
                is_vector: true,
                description: "Skim around 16 geometric 3D webs firing down lanes at Flippers, Pulsars, Spikers, and Fuseballs.",
                controls: ["Rotate Web (Stick/Bumpers)", "Rapid Blaster", "Superzapper", "Start"],
            },
            Self::Tmnt => GameMeta {
                id: self,
                title: "Teenage Mutant Ninja Turtles",
                year: 1989,
                maker: "Konami",
                genre: "Arcade Beat 'Em Up",
                accent: Color::rgb(75, 235, 95),
                width: 320,
                height: 224,
                is_vector: false,
                description: "Battle the Foot Clan, Bebop, Rocksteady, Krang, and Shredder as Leo, Mike, Don, or Raph (1P/2P Co-op).",
                controls: ["Move 8-Way", "Attack / Spin", "Jump / Jump-Kick", "Special Sweep"],
            },
        }
    }
}

#[derive(Clone, Debug)]
pub struct GameMeta {
    pub id: GameId,
    pub title: &'static str,
    pub year: u16,
    pub maker: &'static str,
    pub genre: &'static str,
    pub accent: Color,
    pub width: usize,
    pub height: usize,
    pub is_vector: bool,
    pub description: &'static str,
    pub controls: [&'static str; 4],
}

/// Request controller rumble from inside a game.
#[derive(Clone, Copy, Debug)]
pub struct RumbleRequest {
    pub player: usize,
    pub low_freq: f32,
    pub high_freq: f32,
    pub duration_ms: u32,
}

/// Per-frame context passed into `ArcadeGame::update`.
pub struct GameContext<'a> {
    pub dt: f32,
    pub input: &'a InputState,
    pub p2_input: &'a InputState,
    pub profile: ControllerProfileKind,
    pub high_score: u64,
    pub sample_rate: u32,
    pub pcm_out: &'a mut Vec<f32>,
    pub audio_events: &'a mut Vec<AudioEvent>,
    pub rumble_events: &'a mut Vec<RumbleRequest>,
}

impl<'a> GameContext<'a> {
    pub fn sfx(&mut self, event: AudioEvent) {
        self.audio_events.push(event);
    }

    pub fn rumble(&mut self, low: f32, high: f32, duration_ms: u32) {
        self.rumble_events.push(RumbleRequest {
            player: 0,
            low_freq: low.clamp(0.0, 1.0),
            high_freq: high.clamp(0.0, 1.0),
            duration_ms,
        });
    }
}

/// Result emitted each frame so the frontend can manage high-score entry & HUD status.
#[derive(Clone, Debug, Default)]
pub struct FrameStatus {
    pub score: u64,
    pub stage: u32,
    pub lives: i32,
    pub is_game_over: bool,
    pub in_attract: bool,
    pub score_submitted_prompt_ready: bool,
}

pub trait ArcadeGame: Send {
    fn id(&self) -> GameId;
    fn reset(&mut self);
    fn update(&mut self, ctx: &mut GameContext<'_>) -> FrameStatus;
    fn render(&self, canvas: &mut Canvas, profile: ControllerProfileKind);
}
