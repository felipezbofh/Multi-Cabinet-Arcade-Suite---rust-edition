use arcade_core::{Canvas, ControllerProfileKind, GameContext, GameId, InputState, STREAM_SAMPLE_RATE};
use arcade_games::common::{dir_4_maze, move_pac_grid, try_pac_turn};
use arcade_games::create_game;

fn tick_game(
    game: &mut Box<dyn arcade_core::ArcadeGame>,
    input: InputState,
    frames: usize,
    dt: f32,
) -> u64 {
    let mut pcm = Vec::new();
    let mut audio = Vec::new();
    let mut rumbles = Vec::new();
    let p2 = InputState::default();
    let mut last_score = 0;
    for _ in 0..frames {
        pcm.clear();
        audio.clear();
        rumbles.clear();
        let mut ctx = GameContext {
            dt,
            sample_rate: STREAM_SAMPLE_RATE,
            input: &input,
            p2_input: &p2,
            profile: ControllerProfileKind::Ps5DualSense,
            high_score: 1000,
            audio_events: &mut audio,
            pcm_out: &mut pcm,
            rumble_events: &mut rumbles,
        };
        let st = game.update(&mut ctx);
        last_score = st.score;
    }
    last_score
}

#[test]
fn pac_grid_corners_never_snag_cw_and_ccw() {
    // 7x7 outer corridor ring with a central 3x3 wall block
    // Open ring at r in 1..=5, c in 1..=5 EXCEPT center (2..=4, 2..=4) is walls:
    let walkable = |c: i32, r: i32| -> bool {
        (1..=5).contains(&c)
            && (1..=5).contains(&r)
            && !((2..=4).contains(&c) && (2..=4).contains(&r))
    };

    for &dt in &[1.0 / 120.0, 1.0 / 60.0, 1.0 / 30.0] {
        // Start mid-corridor at (2.0, 1.0) moving Right so leg 1 buffers Down cleanly around corner (5, 1),
        // then buffers Left around corner (5, 5), then Up around (1, 5), then Right around (1, 1).
        let mut x = 2.0f32;
        let mut y = 1.0f32;
        let mut dx = 1i32;
        let mut dy = 0i32;

        let legs = [
            ((1, 0), (0, 1)),   // turn Down at (5, 1)
            ((0, 1), (-1, 0)),  // turn Left at (5, 5)
            ((-1, 0), (0, -1)), // turn Up at (1, 5)
            ((0, -1), (1, 0)),  // turn Right at (1, 1)
        ];
        for &(expected_init, (wx, wy)) in &legs {
            let mut turned = false;
            // Advance at least 1.5 tiles past the previous corner before buffering next perpendicular turn
            for step in 0..160 {
                let did_turn = if step > 10 {
                    try_pac_turn(x, y, &mut dx, &mut dy, wx, wy, 0.47, walkable)
                } else {
                    false
                };
                move_pac_grid(&mut x, &mut y, dx, dy, 9.0 * dt, 7, walkable);
                // Must NEVER enter a non-walkable wall cell!
                assert!(
                    walkable(x.round() as i32, y.round() as i32),
                    "Pac snagged into wall at ({x}, {y}) dt={dt}"
                );
                if did_turn {
                    assert_ne!((dx, dy), expected_init);
                    turned = true;
                    break;
                }
            }
            assert!(
                turned,
                "Failed to turn corner from ({x}, {y}) wanting ({wx}, {wy}) at dt={dt}"
            );
        }
    }
}

#[test]
fn dir_4_maze_prioritizes_perpendicular_turn_on_diagonal_overlap() {
    let mut inp = InputState::default();
    inp.right = true;
    inp.down = true;
    assert_eq!(dir_4_maze(&inp, 1, 0), (0, 1));
    assert_eq!(dir_4_maze(&inp, 0, 1), (1, 0));
}

#[test]
fn pacman_and_mspacman_corner_turns_and_render_clean() {
    for &id in &[GameId::PacMan, GameId::MsPacMan] {
        let mut game = create_game(id);
        let mut start_inp = InputState::default();
        start_inp.start_just = true;
        tick_game(&mut game, start_inp, 1, 1.0 / 60.0);
        // Pass READY! / StartIntro phase (~4.2s on authentic Pac-Man, ~2.6s on Ms. Pac-Man)
        let ready_frames = if id == GameId::PacMan { 255 } else { 165 };
        tick_game(&mut game, InputState::default(), ready_frames, 1.0 / 60.0);

        // Move Left along starting corridor, then test diagonal overlap turn & reversal
        let mut left = InputState::default();
        left.left = true;
        let s1 = tick_game(&mut game, left, 45, 1.0 / 60.0);
        assert!(s1 > 0, "{id:?} failed to move left and score dots (score={s1})");

        // Now turn Down while holding Left+Down diagonal overlap, then reverse Right -> must keep scoring cleanly!
        let mut diag_down = InputState::default();
        diag_down.left = true;
        diag_down.down = true;
        tick_game(&mut game, diag_down, 25, 1.0 / 60.0);

        let mut right = InputState::default();
        right.right = true;
        let s2 = tick_game(&mut game, right, 35, 1.0 / 60.0);
        assert!(s2 >= s1, "{id:?} stalled after turning corner");

        let mut canvas = Canvas::new(224, 288);
        game.render(&mut canvas, ControllerProfileKind::Ps5DualSense);
        assert!(
            canvas.pixels.iter().step_by(4).any(|&r| r > 40),
            "{id:?} rendered blank frame"
        );
    }
}

#[test]
fn frogger_and_qbert_buffer_rapid_hops_cleanly() {
    // Frogger: tap Up, then tap Up again mid-hop (frame 2) -> both hops must execute and score >= 20 pts!
    let mut frogger = create_game(GameId::Frogger);
    let mut start = InputState::default();
    start.start_just = true;
    tick_game(&mut frogger, start, 1, 1.0 / 60.0);
    // Pass Ready intro jingle (~100 frames)
    tick_game(&mut frogger, InputState::default(), 105, 1.0 / 60.0);

    let mut up_tap = InputState::default();
    up_tap.up_just = true;
    up_tap.up = true;
    tick_game(&mut frogger, up_tap.clone(), 1, 1.0 / 60.0);
    // Tap second time 2 frames later while first hop (~0.10s) is still in flight
    tick_game(&mut frogger, InputState::default(), 2, 1.0 / 60.0);
    tick_game(&mut frogger, up_tap, 1, 1.0 / 60.0);
    let f_score = tick_game(&mut frogger, InputState::default(), 20, 1.0 / 60.0);
    assert!(f_score >= 20, "Frogger dropped buffered second hop (score={f_score})");

    // Q*bert: tap Right (Down-Right jump), then tap Right mid-arc -> chains both cube flips (50 pts)!
    let mut qbert = create_game(GameId::QBert);
    let mut start = InputState::default();
    start.start_just = true;
    tick_game(&mut qbert, start, 1, 1.0 / 60.0);
    // Pass Ready round-start tune (~65 frames)
    tick_game(&mut qbert, InputState::default(), 70, 1.0 / 60.0);

    let mut right_tap = InputState::default();
    right_tap.right_just = true;
    right_tap.right = true;
    tick_game(&mut qbert, right_tap.clone(), 1, 1.0 / 60.0);
    tick_game(&mut qbert, InputState::default(), 4, 1.0 / 60.0);
    tick_game(&mut qbert, right_tap, 1, 1.0 / 60.0);
    let q_score = tick_game(&mut qbert, InputState::default(), 30, 1.0 / 60.0);
    assert!(q_score >= 50, "Q*bert dropped buffered second hop (score={q_score})");
}
