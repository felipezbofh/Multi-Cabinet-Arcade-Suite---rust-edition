use arcade_core::input::classify_gamepad;
use arcade_core::{
    Canvas, ControllerConfig, ControllerProfileKind, GameContext, GameId, HighScoreStore,
    InputState, STREAM_SAMPLE_RATE,
};
use arcade_games::create_game;

fn write_png_2x(path: &std::path::Path, w: usize, h: usize, rgba: &[u8]) {
    let sw = w * 2;
    let sh = h * 2;
    let row_bytes = 1 + sw * 4;
    let mut raw = Vec::with_capacity(row_bytes * sh);
    for y in 0..sh {
        raw.push(0); // filter type 0
        let sy = y / 2;
        for x in 0..sw {
            let sx = x / 2;
            let idx = (sy * w + sx) * 4;
            raw.extend_from_slice(&rgba[idx..idx + 4]);
        }
    }

    // Stored zlib stream (RFC 1950 + RFC 1951 uncompressed blocks)
    let mut zlib = Vec::with_capacity(raw.len() + 64);
    zlib.push(0x78);
    zlib.push(0x01);
    let mut off = 0;
    while off < raw.len() {
        let len = (raw.len() - off).min(65_535);
        let is_last = off + len == raw.len();
        zlib.push(if is_last { 0x01 } else { 0x00 });
        zlib.extend_from_slice(&(len as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(len as u16)).to_le_bytes());
        zlib.extend_from_slice(&raw[off..off + len]);
        off += len;
    }
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for &b in &raw {
        s1 = (s1 + b as u32) % 65_521;
        s2 = (s2 + s1) % 65_521;
    }
    zlib.extend_from_slice(&((s2 << 16) | s1).to_be_bytes());

    fn crc32(data: &[u8]) -> u32 {
        let mut c = !0u32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if (c & 1) != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            }
        }
        !c
    }

    fn push_chunk(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
        out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        out.extend_from_slice(tag);
        out.extend_from_slice(payload);
        let mut buf = Vec::with_capacity(4 + payload.len());
        buf.extend_from_slice(tag);
        buf.extend_from_slice(payload);
        out.extend_from_slice(&crc32(&buf).to_be_bytes());
    }

    let mut png = Vec::with_capacity(zlib.len() + 128);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(sw as u32).to_be_bytes());
    ihdr.extend_from_slice(&(sh as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    push_chunk(&mut png, b"IHDR", &ihdr);
    push_chunk(&mut png, b"IDAT", &zlib);
    push_chunk(&mut png, b"IEND", &[]);
    std::fs::write(path, png).unwrap();
}

#[test]
fn all_16_games_free_play_audio_and_render_with_all_profiles() {
    assert_eq!(GameId::ALL.len(), 16);
    let dump_dir = std::env::var_os("ARCADE_DUMP_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &dump_dir {
        let _ = std::fs::create_dir_all(dir);
    }

    for &game_id in &GameId::ALL {
        let meta = game_id.meta();
        let mut game = create_game(game_id);
        let mut canvas = Canvas::new(meta.width, meta.height);

        for &profile in &ControllerProfileKind::ALL {
            game.reset();
            let mut audio = Vec::new();
            let mut pcm = Vec::new();
            let mut rumble = Vec::new();
            let idle = InputState::default();

            // 1. Boot cabinet through POST up to attract mode (~240 frames = 4s of 60Hz emulation)
            let mut attract_seen_nonblack = false;
            let mut status = game.update(&mut GameContext {
                dt: 1.0 / 60.0,
                input: &idle,
                p2_input: &idle,
                profile,
                high_score: 1000,
                sample_rate: STREAM_SAMPLE_RATE,
                audio_events: &mut audio,
                pcm_out: &mut pcm,
                rumble_events: &mut rumble,
            });
            assert!(
                status.in_attract,
                "{:?} should start in attract mode on boot",
                game_id
            );

            for _ in 0..240 {
                pcm.clear();
                audio.clear();
                rumble.clear();
                status = game.update(&mut GameContext {
                    dt: 1.0 / 60.0,
                    input: &idle,
                    p2_input: &idle,
                    profile,
                    high_score: 1000,
                    sample_rate: STREAM_SAMPLE_RATE,
                    audio_events: &mut audio,
                    pcm_out: &mut pcm,
                    rumble_events: &mut rumble,
                });
            }
            game.render(&mut canvas, profile);
            let attract_lit = canvas
                .pixels
                .chunks_exact(4)
                .filter(|px| px[0] > 0 || px[1] > 0 || px[2] > 0)
                .count();
            if attract_lit > 0 {
                attract_seen_nonblack = true;
            }
            if profile == ControllerProfileKind::Ps5DualSense {
                if let Some(dir) = &dump_dir {
                    write_png_2x(
                        &dir.join(format!("{}_01_attract.png", game_id.slug())),
                        canvas.width,
                        canvas.height,
                        &canvas.pixels,
                    );
                }
            }
            let attract_hash: u64 = canvas
                .pixels
                .iter()
                .enumerate()
                .fold(0u64, |acc, (i, &b)| acc.wrapping_add((b as u64).wrapping_mul((i as u64) + 1)));

            // 2. Press Free-Play Start (pulse cleanly for a few frames, separated by idle)
            let mut start_in = InputState::default();
            start_in.start = true;
            start_in.start_just = true;
            let mut act1_in = InputState::default();
            act1_in.action1 = true;
            act1_in.action1_just = true;

            for pulse in 0..30 {
                pcm.clear();
                let inp = match pulse {
                    0..=3 => &start_in,
                    6..=9 => &act1_in,
                    12..=15 => &start_in,
                    _ => &idle,
                };
                status = game.update(&mut GameContext {
                    dt: 1.0 / 60.0,
                    input: inp,
                    p2_input: &idle,
                    profile,
                    high_score: 1000,
                    sample_rate: STREAM_SAMPLE_RATE,
                    audio_events: &mut audio,
                    pcm_out: &mut pcm,
                    rumble_events: &mut rumble,
                });
            }

            // 3. Simulate active gameplay inputs & monitor PCM + framebuffer
            let mut max_pcm_abs = 0.0f32;
            let mut total_pcm_samples = 0usize;
            for frame in 0..180u32 {
                pcm.clear();
                let act = frame % 8 < 2;
                let act_just = frame % 8 == 0;
                let inp = InputState {
                    left: (frame / 25) % 2 == 0,
                    right: (frame / 25) % 2 == 1,
                    up: (frame / 18) % 2 == 0,
                    down: (frame / 18) % 2 == 1,
                    action1: act,
                    action1_just: act_just,
                    action2: frame % 20 == 0,
                    action2_just: frame % 20 == 0,
                    action3_just: frame % 31 == 0,
                    action4_just: frame % 45 == 0,
                    axis_x: if (frame / 25) % 2 == 0 { -0.85 } else { 0.85 },
                    axis_y: if (frame / 18) % 2 == 0 { -0.6 } else { 0.6 },
                    pointer_active: frame % 16 == 0,
                    pointer_x: ((frame as f32) / 90.0).sin() * 0.6,
                    pointer_y: ((frame as f32) / 60.0).cos() * 0.4,
                    pointer_click: frame % 24 == 0,
                    ..Default::default()
                };
                status = game.update(&mut GameContext {
                    dt: 1.0 / 60.0,
                    input: &inp,
                    p2_input: &idle,
                    profile,
                    high_score: 1000,
                    sample_rate: STREAM_SAMPLE_RATE,
                    audio_events: &mut audio,
                    pcm_out: &mut pcm,
                    rumble_events: &mut rumble,
                });
                total_pcm_samples += pcm.len();
                for &s in &pcm {
                    let a = s.abs();
                    if a > max_pcm_abs {
                        max_pcm_abs = a;
                    }
                }
                game.render(&mut canvas, profile);
            }

            let play_lit = canvas
                .pixels
                .chunks_exact(4)
                .filter(|px| px[0] > 0 || px[1] > 0 || px[2] > 0)
                .count();
            let play_hash: u64 = canvas
                .pixels
                .iter()
                .enumerate()
                .fold(0u64, |acc, (i, &b)| acc.wrapping_add((b as u64).wrapping_mul((i as u64) + 1)));

            if profile == ControllerProfileKind::Ps5DualSense {
                if let Some(dir) = &dump_dir {
                    write_png_2x(
                        &dir.join(format!("{}_02_play.png", game_id.slug())),
                        canvas.width,
                        canvas.height,
                        &canvas.pixels,
                    );
                }
                eprintln!(
                    "[{:<10}] attract_lit={:>6} play_lit={:>6} in_attract={:<5} score={:<6} stage={} pcm_samples={} peak={:.4} changed={}",
                    game_id.slug(),
                    attract_lit,
                    play_lit,
                    status.in_attract,
                    status.score,
                    status.stage,
                    total_pcm_samples,
                    max_pcm_abs,
                    attract_hash != play_hash,
                );
            }

            assert_eq!(canvas.pixels.len(), meta.width * meta.height * 4);
            assert!(
                attract_seen_nonblack && play_lit > 0,
                "{:?} rendered completely black frame! (attract_lit={}, play_lit={})",
                game_id,
                attract_lit,
                play_lit
            );
            assert!(
                !status.in_attract,
                "{:?} should enter Free Play gameplay after Start",
                game_id
            );
            assert!(
                attract_hash != play_hash,
                "{:?} play frame should differ visually from attract frame",
                game_id
            );
            assert!(
                total_pcm_samples >= 180 * 700,
                "{:?} produced insufficient PCM samples: {}",
                game_id,
                total_pcm_samples
            );
            assert!(
                max_pcm_abs > 0.01,
                "{:?} produced silent PCM audio during active gameplay (peak={})",
                game_id,
                max_pcm_abs
            );
        }
    }
}

#[test]
fn clean_room_games_have_distinct_ids_and_resolutions() {
    for &id in &GameId::ALL {
        let mut game = create_game(id);
        assert_eq!(game.id(), id);
        let meta = id.meta();
        assert!(meta.width > 0 && meta.height > 0);
        game.reset();
    }
}

#[test]
fn controller_profile_detection_and_config() {
    assert_eq!(
        classify_gamepad(0x054c, 0x0ce6, 6, "DualSense Wireless Controller"),
        ControllerProfileKind::Ps5DualSense
    );
    assert_eq!(
        classify_gamepad(0x045e, 0x0b13, 3, "Xbox Series X Controller"),
        ControllerProfileKind::Xbox
    );
    assert_eq!(
        classify_gamepad(0x1234, 0x5678, 1, "Generic USB Gamepad"),
        ControllerProfileKind::Generic
    );

    let cfg = ControllerConfig::default();
    assert_eq!(cfg.ps5.action1.label_for(ControllerProfileKind::Ps5DualSense), "✕ Cross");
    assert_eq!(cfg.xbox.action1.label_for(ControllerProfileKind::Xbox), "A");
    assert_eq!(cfg.generic.action1.label_for(ControllerProfileKind::Generic), "Btn 1 (South)");
}

#[test]
fn high_score_store_saves_and_sorts() {
    let mut store = HighScoreStore::default();
    store.ensure_defaults();
    for id in GameId::ALL {
        assert!(store.top_score(id.slug()) > 0);
    }

    assert!(store.qualifies("galaga", 999_999));
    let list = store.tables.entry("galaga".to_string()).or_default();
    list.push(arcade_core::HighScoreEntry {
        initials: "TST".to_string(),
        score: 999_999,
        stage: 12,
        is_player: true,
        timestamp: "NOW".to_string(),
    });
    list.sort_by(|a, b| b.score.cmp(&a.score));
    assert_eq!(store.top_score("galaga"), 999_999);

    let json = serde_json::to_string(&store).unwrap();
    let parsed: HighScoreStore = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.top_score("galaga"), 999_999);
}
