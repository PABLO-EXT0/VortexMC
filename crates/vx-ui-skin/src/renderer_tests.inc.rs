#[cfg(test)]
mod tests {
    use super::*;

    fn skin(h: usize) -> Texture {
        // a recognisable skin: every pixel opaque, colour by position
        let w = 64;
        let mut d = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                d[i..i + 4].copy_from_slice(&[(x * 4) as u8, (y * 4) as u8, 128, 255]);
            }
        }
        Texture::from_rgba(d, w, h)
    }

    fn covered(b: &Buffer) -> usize {
        b.px.as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] == 255)
            .count()
    }

    /// The picture has the screen's pixels: made at the window's scale, redrawn when it changes, capped by the tier.
    #[test]
    fn the_picture_follows_the_window_scale() {
        let tex = Texture::from_rgba(vec![0; 64 * 64 * 4], 64, 64);
        let mut f = Figure::new(200.0, 400.0, 1.5, tex, false, "", None, 0.0, 0.85, 0.0);
        assert_eq!(f.size(), (300, 600));
        assert!(!f.set_dpr(1.5));
        assert!(f.set_dpr(1.25));
        assert_eq!(f.size(), (250, 500));
        f.resize(0.0, 100.0, 200.0);
        assert_eq!(f.size(), (125, 250));
        assert!(f.set_dpr(3.0));
        assert_eq!(f.size(), (150, 300), "normal tier stops at 1.5");
    }

    #[test]
    fn face_counts_match_the_js_model() {
        // modern: 6 parts + hat + 5 overlays = 12 boxes * 6 faces; legacy: 6 parts (+ no solid hat) ; cape adds one box
        assert_eq!(build_faces(&skin(64), false, None).len(), 12 * 6);
        let legacy = build_faces(&skin(32), false, None).len();
        assert!(legacy == 6 * 6 || legacy == 7 * 6, "{legacy}");
        assert_eq!(build_faces(&skin(64), true, Some(&skin(32))).len(), 13 * 6);
        // a legacy skin with a solid (opaque) hat area has no hat layer; one with a see-through area keeps it
        assert_eq!(build_faces(&skin(32), false, None).len(), 6 * 6);
        let mut open = skin(32);
        open.data[40 * 4 + 3] = 0;
        assert_eq!(build_faces(&open, false, None).len(), 7 * 6);
    }

    #[test]
    fn a_frame_draws_the_figure_inside_its_box_and_nothing_outside() {
        let t = skin(64);
        let faces = build_faces(&t, false, None);
        let mut b = Buffer::default();
        b.size(200, 300);
        let pose = Pose {
            yaw: -0.6,
            pitch: -0.14,
            bones: [None; 7],
            fit: 0.85,
            lift: 0.0,
            rim: [1.0; 3],
        };
        draw_frame(&mut b, &faces, &t, None, false, &pose);
        let n = covered(&b);
        assert!(n > 4000 && n < 200 * 300 / 2, "covered {n}");
        // the corners stay empty
        for (x, y) in [(0, 0), (199, 0), (0, 299), (199, 299)] {
            assert_eq!(b.px[(y * 200 + x) * 4 + 3], 0);
        }
        // the middle row of the figure (the body) is drawn
        assert_eq!(b.px[(150 * 200 + 100) * 4 + 3], 255);
    }

    #[test]
    fn turning_around_shows_the_back_and_is_deterministic() {
        let t = skin(64);
        let faces = build_faces(&t, false, None);
        let pose = |yaw| Pose {
            yaw,
            pitch: 0.0,
            bones: [None; 7],
            fit: 0.85,
            lift: 0.0,
            rim: [1.0; 3],
        };
        let (mut a, mut c, mut d) = (Buffer::default(), Buffer::default(), Buffer::default());
        for b in [&mut a, &mut c, &mut d] {
            b.size(120, 180);
        }
        draw_frame(&mut a, &faces, &t, None, false, &pose(0.0));
        draw_frame(&mut c, &faces, &t, None, false, &pose(std::f64::consts::PI));
        draw_frame(&mut d, &faces, &t, None, false, &pose(0.0));
        assert_eq!(a.px, d.px);
        assert_ne!(a.px, c.px);
        assert!(
            (covered(&a) as i64 - covered(&c) as i64).abs() < 400,
            "front and back have about the same outline"
        );
    }

    #[test]
    fn the_base_layer_ignores_alpha_and_the_second_layer_is_alpha_tested() {
        let mut t = skin(64);
        for y in 0..64 {
            for x in 0..64 {
                t.data[(y * 64 + x) * 4 + 3] = 0;
            }
        }
        let faces = build_faces(&t, false, None);
        let mut b = Buffer::default();
        b.size(100, 150);
        draw_frame(
            &mut b,
            &faces,
            &t,
            None,
            false,
            &Pose {
                yaw: 0.0,
                pitch: 0.0,
                bones: [None; 7],
                fit: 0.85,
                lift: 0.0,
                rim: [1.0; 3],
            },
        );
        let see_through = covered(&b);
        assert!(see_through > 2000, "the base layer is opaque whatever its alpha");
        let opaque = skin(64);
        let faces = build_faces(&opaque, false, None);
        draw_frame(&mut b, &faces, &opaque, None, false, &Pose { yaw: 0.0, pitch: 0.0, bones: [None; 7], fit: 0.85, lift: 0.0, rim: [1.0; 3] });
        assert!(covered(&b) > see_through, "an opaque second layer is drawn outside the base");
    }

    /// endman.png (a real imported 64x64 skin: black suit, hat, white eyes) drawn small, front on.
    #[test]
    fn a_real_skin_shows_its_eyes_and_its_hat() {
        let skin = Texture::decode_png(include_bytes!("../fixtures/skin-endman.png")).unwrap();
        let faces = build_faces(&skin, false, None);
        let (w, h) = (160usize, 320usize);
        let mut b = Buffer::default();
        b.size(w, h);
        let pose = Pose { yaw: 0.0, pitch: 0.0, bones: [None; 7], fit: 0.9, lift: 0.0, rim: [1.0; 3] };
        draw_frame(&mut b, &faces, &skin, None, false, &pose);
        let at = |x: usize, y: usize| {
            let o = (y * w + x) * 4;
            [b.px[o], b.px[o + 1], b.px[o + 2], b.px[o + 3]]
        };
        // the figure is 32 skin px tall in fit*h pixels: head spans y 0..8, eyes sit on skin row 12 of the head sheet
        // the front face is 4 skin px nearer the camera than the origin, so it is drawn 100/96 larger
        let ppx = 0.9 * (h as f64 / 32.0).min(w as f64 / 20.0) * 100.0 / 96.0;
        let skin_px = |sx: f64, sy: f64| {
            ((w as f64 / 2.0 + (sx - 4.0) * ppx) as usize, (h as f64 / 2.0 + (sy - 16.0) * ppx) as usize)
        };
        // eyes: texels (9..10,12) and (13..14,12) of the sheet, i.e. head columns 1-2 and 5-6, row 4
        let (ex, ey) = skin_px(1.5, 4.5);
        assert!(at(ex, ey)[..3].iter().all(|&c| c > 150), "left-eye texel is white: {:?}", at(ex, ey));
        let (ex, ey) = skin_px(5.5, 4.5);
        assert!(at(ex, ey)[..3].iter().all(|&c| c > 150), "right-eye texel is white: {:?}", at(ex, ey));
        // between the eyes the face is dark
        let (mx, my) = skin_px(4.0, 4.5);
        assert!(at(mx, my)[..3].iter().all(|&c| c < 60), "{:?}", at(mx, my));
        // the hat band (sheet row 11, grey 51) is drawn over the base (grey 34): lit front face, 0.775 of it
        let (bx, by) = skin_px(4.0, 3.5);
        let band = at(bx, by);
        assert!((37..=42).contains(&band[0]), "the hat overlay covers the head's own texel: {band:?}");
        // the overlay is inflated: the band sticks out past the head's side, the transparent rows above do not
        let (ox, oy) = skin_px(-0.3, 3.5);
        assert_eq!(at(ox, oy)[3], 255, "the hat is wider than the head");
        let (ox, oy) = skin_px(-0.3, 1.5);
        assert_eq!(at(ox, oy)[3], 0, "transparent hat texels are discarded");
        // outside the figure nothing is drawn
        assert_eq!(at(2, 2)[3], 0);
        assert_eq!(at(w - 3, h - 3)[3], 0);
    }

    #[test]
    fn look_follows_the_cursor_with_a_soft_edge() {
        let rect = (400.0, 200.0, 200.0, 400.0);
        let (y0, p0) = look_target(500.0, 280.0, rect, (1100.0, 800.0));
        assert!(
            y0.abs() < 1e-9 && p0.abs() < 1e-9,
            "cursor on the eyes: no turn"
        );
        let (y, _) = look_target(1100.0, 280.0, rect, (1100.0, 800.0));
        assert!((y - MAX_YAW).abs() < 1e-9, "the far edge is a full turn");
        let (yl, _) = look_target(-50.0, 280.0, rect, (1100.0, 800.0));
        assert!(yl < 0.0);
        let mut s = Look {
            tyaw: 0.8,
            ..Look::default()
        };
        for _ in 0..240 {
            step_look(&mut s, 1.0 / 60.0);
        }
        assert!(
            look_settled(&s)
                && (s.yaw.x - 0.8).abs() < 0.01
                && (s.body.x - 0.8 * BODY_SHARE).abs() < 0.01
        );
    }

    #[test]
    fn gestures() {
        assert!(
            is_clean_click(2.0, 2.0, 100.0)
                && !is_clean_click(10.0, 0.0, 100.0)
                && !is_clean_click(1.0, 1.0, 400.0)
        );
        assert_eq!(wave_envelope(0.0), 0.0);
        assert_eq!(wave_envelope(0.5), 1.0);
        assert!(wave_envelope(0.1) < 1.0 && (wave_envelope(0.9) - wave_envelope(0.1)).abs() < 1e-9);
    }

    #[test]
    fn figure_runs_only_when_active_and_gives_memory_back() {
        let mut f = Figure::new(
            200.0,
            300.0,
            1.0,
            skin(64),
            false,
            "#6e8ce6",
            None,
            -0.6,
            0.78,
            0.0,
        );
        assert!(f.buffer_bytes() >= 200 * 300 * 4);
        assert!(f.tick(100.0));
        assert!(!f.tick(101.0), "too early: paced at 30 fps idle");
        f.drag_start(200.0, 0.0, 0.0);
        f.drag_move(216.0, 40.0, 10.0);
        let yaw = f.yaw();
        assert!(yaw > -0.6 + 0.4);
        assert!(f.tilt() < PITCH, "dragging down tilts");
        f.drag_end(220.0);
        assert!(f.tick(240.0));
        assert!(f.yaw() > yaw, "inertia keeps turning after release");
        let (px, w, h) = f.render(250.0);
        assert_eq!((w, h, px.len()), (200, 300, 200 * 300 * 4));
        assert!(px.as_chunks::<4>().0.iter().any(|p| p[3] == 255));
        f.set_active(300.0, false);
        assert!(!f.wants_frame(10_000.0), "paused while hidden");
        f.set_active(400.0, true);
        assert!(f.wants_frame(400.0));
        f.dispose();
        assert_eq!(f.buffer_bytes(), 0, "closing the viewer frees the buffers");
    }

    /// Frames a 16 ms timer gets out of the figure between `from` and `to` ms, as the app drives it.
    fn frames(f: &mut Figure, from: u32, to: u32) -> usize {
        (from..to)
            .step_by(16)
            .filter(|t| !f.asleep() && f.tick(f64::from(*t)))
            .count()
    }

    /// The owner saw the walk stutter after two seconds and then stop: it must keep going, evenly, for as long as it shows.
    #[test]
    fn the_walk_never_stops_while_the_figure_is_shown() {
        let mut f = Figure::new(
            200.0,
            300.0,
            1.0,
            skin(64),
            false,
            "",
            None,
            -0.6,
            0.78,
            0.0,
        );
        f.wake(0.0, 0.0);
        frames(&mut f, 16, 60_000);
        let late = frames(&mut f, 60_000, 70_000);
        assert!(
            (300..=330).contains(&late),
            "30 fps after a minute: {late} in 10 s"
        );
        let stride = f.phase;
        frames(&mut f, 70_000, 70_100);
        assert!(f.phase > stride && !f.asleep());
        f.set_active(71_000.0, false);
        assert_eq!(
            frames(&mut f, 71_000, 72_000),
            0,
            "hidden: nothing is drawn"
        );
    }

    #[test]
    fn a_still_figure_draws_only_what_the_player_changes() {
        let mut f = Figure::new(
            200.0,
            300.0,
            1.0,
            skin(64),
            false,
            "",
            None,
            -0.6,
            0.78,
            0.0,
        );
        f.set_still(true);
        assert_eq!(frames(&mut f, 16, 10_000), 1, "one picture, then asleep");
        assert!(f.asleep() && f.phase == 0.0);
        f.look_at(10_000.0, 0.5, 0.1);
        f.do_wave(10_000.0);
        assert!(f.asleep(), "no head following and no wave");
        f.turn(10_016.0, 0.3);
        assert_eq!(frames(&mut f, 10_032, 12_000), 1, "a turn is drawn once");
        f.drag_start(12_000.0, 0.0, 0.0);
        f.drag_move(12_016.0, 40.0, 0.0);
        f.drag_end(12_020.0);
        assert_eq!(
            frames(&mut f, 12_032, 14_000),
            1,
            "and no inertia after a drag"
        );
    }

    #[test]
    fn slow_frames_step_the_resolution_down_and_fast_ones_up() {
        let mut f = Figure::new(200.0, 300.0, 2.0, skin(64), false, "", None, 0.0, 0.8, 0.0);
        assert_eq!((f.tier, f.size()), (Tier::Normal, (300, 450)));
        for _ in 0..20 {
            f.measure(30.0);
        }
        assert_eq!((f.tier, f.size()), (Tier::Low, (200, 300)));
        for _ in 0..20 {
            f.measure(1.0);
        }
        assert_eq!(f.tier, Tier::Low, "low never climbs back on its own");
        assert_eq!(render_scale(3.0, Tier::High), 2.0);
        assert_eq!(render_scale(1.0, Tier::High), 1.25);
        assert_eq!(rim_of("#ff8000"), [1.0, 128.0 / 255.0, 0.0]);
        assert_eq!(rim_of("nope"), [1.0; 3]);
    }

    #[test]
    fn png_bytes_decode_to_rgba() {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, 64, 32);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            let mut px = vec![0u8; 64 * 32 * 4];
            px[3] = 255;
            px[0] = 9;
            w.write_image_data(&px).unwrap();
        }
        let t = Texture::decode_png(&out).unwrap();
        assert_eq!(
            (t.w, t.h, t.k, t.data[0], t.alpha(0, 0)),
            (64, 32, 1, 9, 255)
        );
        assert!(Texture::decode_png(b"not a png").is_err());
    }
    /// Every limb of a complete skin is drawn: alone it covers a real area in the front, side and 3/4 views,
    /// and in the front view the centre of each limb is opaque in the whole figure.
    #[test]
    fn every_limb_of_a_complete_skin_is_drawn() {
        let skin = Texture::decode_png(include_bytes!("../fixtures/skin-endman.png")).unwrap();
        let quarter = std::f64::consts::FRAC_PI_4;
        for slim in [false, true] {
            let faces = build_faces(&skin, slim, None);
            for yaw in [0.0, quarter, std::f64::consts::FRAC_PI_2] {
                for bone in [
                    Bone::Head,
                    Bone::Body,
                    Bone::ArmR,
                    Bone::ArmL,
                    Bone::LegR,
                    Bone::LegL,
                ] {
                    let only: Vec<Face> =
                        faces.iter().filter(|f| f.bone == bone).cloned().collect();
                    let mut b = Buffer::default();
                    b.size(400, 800);
                    let pose = Pose {
                        yaw,
                        pitch: 0.0,
                        bones: [None; 7],
                        fit: 0.85,
                        lift: 0.0,
                        rim: [1.0; 3],
                    };
                    draw_frame(&mut b, &only, &skin, None, slim, &pose);
                    let n = covered(&b);
                    assert!(
                        n > 1000,
                        "{bone:?} slim={slim} yaw={yaw:.2}: only {n} px drawn"
                    );
                }
            }
            // front view, whole figure: 17 px per skin pixel at this size; the centre of each limb is opaque
            let mut b = Buffer::default();
            b.size(400, 800);
            let pose = Pose {
                yaw: 0.0,
                pitch: 0.0,
                bones: [None; 7],
                fit: 0.85,
                lift: 0.0,
                rim: [1.0; 3],
            };
            draw_frame(&mut b, &faces, &skin, None, slim, &pose);
            let at = |x: f64, y: f64| {
                let i = ((y as usize) * 400 + x as usize) * 4;
                b.px[i + 3]
            };
            let arm = if slim { 5.5 } else { 6.0 };
            for (name, x, y) in [
                ("right arm", 200.0 - arm * 17.0, 400.0 - 2.0 * 17.0),
                ("left arm", 200.0 + arm * 17.0, 400.0 - 2.0 * 17.0),
                ("right leg", 200.0 - 2.0 * 17.0, 400.0 + 10.0 * 17.0),
                ("left leg", 200.0 + 2.0 * 17.0, 400.0 + 10.0 * 17.0),
            ] {
                assert_eq!(at(x, y), 255, "{name} centre is transparent (slim={slim})");
            }
        }
    }

    fn near_m3(a: M3, b: M3) -> bool {
        a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 1e-9)
    }

    /// The pose math at given times: the breath lifts the torso 1 px, the wave raises the right arm and wags it
    /// twice, the walk share eases in and out, and reduced motion holds the pose still.
    #[test]
    fn the_pose_breathes_waves_and_walks_on_time() {
        use crate::motion::{BREATH_MS, BREATH_PX};
        let mut f = Figure::new(200.0, 300.0, 1.0, skin(64), false, "", None, 0.0, 0.8, 0.0);
        let px_per_skin = f.fit * f.buf.h as f64 / 32.0;
        let (high, low) = (f.pose(0.25 * BREATH_MS).lift, f.pose(0.75 * BREATH_MS).lift);
        assert!(((low - high) * px_per_skin - 2.0 * BREATH_PX).abs() < 1e-9, "a breath is 2 px peak to peak");
        assert!((f.pose(0.0).lift - f.pose(BREATH_MS).lift).abs() < 1e-9, "the breath repeats");

        // the raised arm: straight up (0.86 pi) at the middle of the wave, plus the wag at each point
        let arm = |f: &Figure, now: f64| f.pose(now).bones[Bone::ArmR as usize].expect("arm");
        f.do_wave(1000.0);
        let up = std::f64::consts::PI * 0.86;
        // the arm eases up with wave_envelope (0 at the ends, full between 0.2 and 0.8 of the gesture), then wags
        let raised = |t: f64| {
            let e = wave_envelope(t);
            mul(&rz(0.09 * (1.0 - e) + (up + motion::wave_swing(t)) * e), &rx(0.0))
        };
        assert!(near_m3(arm(&f, 1000.0 + 0.5 * WAVE_MS), raised(0.5)), "middle: arm up");
        assert!(near_m3(arm(&f, 1000.0 + 0.125 * WAVE_MS), raised(0.125)), "first wave peak, arm still easing up");
        assert!((wave_envelope(0.125) - 0.625).abs() < 1e-9);
        assert!(near_m3(arm(&f, 1000.0 + 0.375 * WAVE_MS), raised(0.375)), "first wave trough");
        assert!((motion::wave_swing(0.375) + motion::WAG).abs() < 1e-9, "the trough is a full wag down");
        // after the wave the arm is back in the idle pose: the wave has ended and the pose no longer has the raise
        f.tick(1000.0 + WAVE_MS + 40.0);
        // the x column of the arm matrix is cos(angle): about 1 at rest, about -0.85 when raised
        assert!(arm(&f, 1000.0 + WAVE_MS + 40.0)[0] > 0.9, "back to the idle arm");

        // walk share: eases up while the pointer is over the figure, back down after it leaves
        let mut g = Figure::new(200.0, 300.0, 1.0, skin(64), false, "", None, 0.0, 0.8, 0.0);
        g.set_walking(0.0, true);
        let mut t = 16.0;
        while t < 2000.0 {
            g.tick(t);
            t += 16.0;
        }
        assert!(g.walk() > 0.9, "walks after two seconds over the figure: {}", g.walk());
        g.set_walking(2000.0, false);
        while t < 6000.0 {
            g.tick(t);
            t += 16.0;
        }
        assert!(g.walk() < 0.1, "back to the idle sway: {}", g.walk());

        // reduced motion: no breath, no wave, no walk
        let mut still = Figure::new(200.0, 300.0, 1.0, skin(64), false, "", None, 0.0, 0.8, 0.0);
        still.set_still(true);
        still.do_wave(1000.0);
        still.set_walking(1000.0, true);
        assert!((still.pose(0.25 * BREATH_MS).lift - still.pose(0.75 * BREATH_MS).lift).abs() < 1e-9, "no breath when still");
        assert!(arm(&still, 1000.0 + 0.5 * WAVE_MS)[0] > 0.9, "no wave when still");
        assert_eq!(still.walk(), 0.0, "no walk when still");
    }
}
