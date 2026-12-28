#![allow(dead_code)]

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ControllerProfile {
    #[default]
    Auto,
    Ps5,
    Xbox,
    Generic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResolvedProfile {
    Ps5,
    Xbox,
    #[default]
    Generic,
}

impl ResolvedProfile {
    pub fn short_label(self) -> &'static str {
        match self {
            Self::Ps5 => "PS5",
            Self::Xbox => "XBOX",
            Self::Generic => "GEN",
        }
    }

    pub fn menu_play_prompt(self, configured: ControllerProfile, connected: bool) -> &'static str {
        if !connected && configured == ControllerProfile::Auto {
            return "FREE PLAY: START OR CROSS";
        }
        match self {
            Self::Ps5 => "FREE PLAY: OPT OR CROSS",
            Self::Xbox => "FREE PLAY: MENU OR A",
            Self::Generic => "FREE PLAY: START OR BTN1",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ControllerStatusSnapshot {
    pub configured_profile: ControllerProfile,
    pub active_profile: ResolvedProfile,
    pub connected_count: usize,
    pub primary_name: String,
}
