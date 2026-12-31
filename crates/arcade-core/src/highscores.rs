use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HighScoreEntry {
    pub initials: String,
    pub score: u64,
    pub stage: u32,
    pub is_player: bool,
    pub timestamp: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct HighScoreStore {
    pub tables: BTreeMap<String, Vec<HighScoreEntry>>,
}

impl HighScoreStore {
    pub fn data_path() -> PathBuf {
        let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("rust-arcade").join("highscores.json")
    }

    pub fn load() -> Self {
        let path = Self::data_path();
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(mut store) = serde_json::from_str::<Self>(&text) {
                store.ensure_defaults();
                return store;
            }
        }
        let mut store = Self::default();
        store.ensure_defaults();
        store
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::data_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("json.tmp");
        let body = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&tmp, body).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn ensure_defaults(&mut self) {
        let seeds: &[(&str, &[(&str, u64, u32)])] = &[
            ("asteroids", &[("ATA", 15000, 4), ("EDL", 10000, 3), ("LYL", 6500, 2)]),
            ("centipede", &[("DON", 18500, 5), ("EDI", 12400, 4), ("ATA", 8000, 3)]),
            ("defender", &[("WIL", 24000, 5), ("EUG", 16500, 4), ("LAR", 9200, 2)]),
            ("digdug", &[("NAM", 22000, 5), ("TAI", 14000, 3), ("POOK", 7500, 2)]),
            ("dingodash", &[("DIN", 12500, 4), ("ROO", 8400, 3), ("EMU", 4200, 2)]),
            ("dkong", &[("NIN", 28000, 4), ("MIY", 17500, 3), ("MAR", 9500, 2)]),
            ("dkongjr", &[("HAM", 7650, 4), ("MIY", 6100, 3), ("ZOO", 5950, 2)]),
            ("frogger", &[("KON", 12000, 5), ("SEG", 8400, 3), ("HOP", 4500, 2)]),
            ("galaga", &[("NAM", 32000, 7), ("FIG", 20000, 5), ("ACE", 11000, 3)]),
            ("galaxian", &[("NAM", 16000, 5), ("FLG", 10500, 4), ("GAL", 5400, 2)]),
            ("invaders", &[("TAI", 8500, 4), ("NIS", 5200, 3), ("UFO", 2800, 2)]),
            ("missile", &[("ATA", 21000, 6), ("THU", 14200, 4), ("MIR", 7800, 3)]),
            ("mk2", &[("MID", 180000, 8), ("SCORP", 120000, 5), ("SUB", 65000, 3)]),
            ("mspacman", &[("MID", 35000, 6), ("GCC", 22500, 4), ("PAC", 12000, 2)]),
            ("pacman", &[("NAM", 35000, 5), ("TOR", 22000, 3), ("PAC", 11000, 2)]),
            ("qbert", &[("GOT", 19500, 4), ("WAR", 13200, 3), ("QBT", 6800, 2)]),
            ("starwars", &[("ATA", 65000, 4), ("JED", 42000, 3), ("R2D", 25000, 2)]),
            ("sf1", &[("RYU", 125000, 6), ("KEN", 88000, 4), ("SAG", 52000, 2)]),
            ("sf2", &[("CAP", 240000, 8), ("RYU", 165000, 5), ("CHU", 95000, 3)]),
            ("tempest", &[("ATA", 38000, 8), ("DAV", 24500, 5), ("ZAP", 12000, 3)]),
            ("simpsons", &[("HOM", 620, 4), ("BRT", 440, 3), ("LIS", 240, 2)]),
            ("tmnt", &[("KON", 520, 4), ("LEO", 360, 3), ("PIZ", 180, 2)]),
        ];
        for (id, rows) in seeds {
            let entry = self.tables.entry((*id).to_string()).or_default();
            if entry.is_empty() {
                for &(ini, sc, st) in *rows {
                    entry.push(HighScoreEntry {
                        initials: ini.chars().take(3).collect(),
                        score: sc,
                        stage: st,
                        is_player: false,
                        timestamp: "ARCADE DEFAULT".to_string(),
                    });
                }
                entry.sort_by(|a, b| b.score.cmp(&a.score));
            }
        }
    }

    pub fn top_score(&self, game_id: &str) -> u64 {
        self.tables
            .get(game_id)
            .and_then(|v| v.first())
            .map(|e| e.score)
            .unwrap_or(0)
    }

    pub fn qualifies(&self, game_id: &str, score: u64) -> bool {
        if score == 0 {
            return false;
        }
        let table = match self.tables.get(game_id) {
            Some(t) => t,
            None => return true,
        };
        table.len() < 10 || table.last().map(|e| score > e.score).unwrap_or(true)
    }

    pub fn submit(&mut self, game_id: &str, initials: &str, score: u64, stage: u32, timestamp: String) {
        if score == 0 {
            return;
        }
        let clean: String = initials
            .to_uppercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(3)
            .collect();
        let initials = if clean.is_empty() { "AAA".to_string() } else { clean };
        let list = self.tables.entry(game_id.to_string()).or_default();
        list.push(HighScoreEntry {
            initials,
            score,
            stage,
            is_player: true,
            timestamp,
        });
        list.sort_by(|a, b| b.score.cmp(&a.score));
        list.truncate(10);
        let _ = self.save();
    }

    pub fn reset_player_scores(&mut self, game_id: Option<&str>) {
        match game_id {
            Some(id) => {
                self.tables.remove(id);
            }
            None => {
                self.tables.clear();
            }
        }
        self.ensure_defaults();
        let _ = self.save();
    }
}
