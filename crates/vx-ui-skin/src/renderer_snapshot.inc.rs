#[cfg(test)]
mod snapshot {
    use super::*;

    /// Writes the figure at several yaw angles to PNG files for a visual check.
    /// Run: `cargo test -p vx-ui-skin -- --ignored write_figure_snapshots` (files go to /tmp/skin-render).
    #[test]
    #[ignore]
    fn write_figure_snapshots() {
        let dir = std::path::Path::new("/tmp/skin-render");
        std::fs::create_dir_all(dir).unwrap();
        let skin = Texture::decode_png(include_bytes!("../fixtures/skin-endman.png")).unwrap();
        let (w, h) = (240usize, 400usize);
        for slim in [false, true] {
            let faces = build_faces(&skin, slim, None);
            for (tag, yaw) in [
                ("front", 0.0),
                ("q1", std::f64::consts::FRAC_PI_4),
                ("side", std::f64::consts::FRAC_PI_2),
                ("back", std::f64::consts::PI),
            ] {
                let mut b = Buffer::default();
                b.size(w, h);
                let pose = Pose {
                    yaw,
                    pitch: 0.0,
                    bones: [None; 7],
                    fit: 0.85,
                    lift: 0.0,
                    rim: [1.0; 3],
                };
                draw_frame(&mut b, &faces, &skin, None, slim, &pose);
                let name = dir.join(format!("{}-{tag}.png", if slim { "slim" } else { "classic" }));
                let file = std::fs::File::create(&name).unwrap();
                let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                enc.write_header().unwrap().write_image_data(&b.px).unwrap();
            }
        }
    }

    /// The real pipeline: the Figure the Skin page (240x292) and Home hero (165x295) draw, after a few
    /// seconds of walking, for each fixture skin. Files: /tmp/skin-render/page-<skin>-<t>.png
    #[test]
    #[ignore]
    fn write_pipeline_snapshots() {
        let dir = std::path::Path::new("/tmp/skin-render");
        std::fs::create_dir_all(dir).unwrap();
        let skins: [(&str, &[u8]); 2] = [
            ("pablo", include_bytes!("../fixtures/skin-endman.png")),
            ("scout", include_bytes!("../fixtures/skin-scout.png")),
        ];
        for (name, bytes) in skins {
            for slim in [false, true] {
                let tex = Texture::decode_png(bytes).unwrap();
                let mut f = Figure::new(240.0, 292.0, 1.0, tex, slim, "#FFBC79", None, -0.6, 0.78, 0.0);
                let mut now = 0.0;
                for step in 0..4 {
                    for _ in 0..200 {
                        now += 16.0;
                        f.tick(now);
                    }
                    let (rgba, w, h) = f.render(now);
                    let file = std::fs::File::create(dir.join(format!(
                        "page-{name}-{}-{step}.png",
                        if slim { "slim" } else { "classic" }
                    )))
                    .unwrap();
                    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
                    enc.set_color(png::ColorType::Rgba);
                    enc.set_depth(png::BitDepth::Eight);
                    enc.write_header().unwrap().write_image_data(rgba).unwrap();
                }
            }
        }
    }

    /// Poses the page can reach: head turned by the pointer, the held pose, the wave at its peak, the drag tilt.
    #[test]
    #[ignore]
    fn write_pose_snapshots() {
        let dir = std::path::Path::new("/tmp/skin-render");
        std::fs::create_dir_all(dir).unwrap();
        let bytes: &[u8] = include_bytes!("../fixtures/skin-scout.png");
        type Act = fn(&mut Figure, f64) -> f64;
        let cases: [(&str, Act); 4] = [
            ("look-left", |f, now| {
                f.look_at(now, -1.2, -0.3);
                now
            }),
            ("held", |f, now| {
                f.toggle_pose(now);
                now
            }),
            ("wave", |f, now| {
                f.do_wave(now);
                now + 700.0
            }),
            ("drag-tilt", |f, now| {
                f.drag_start(now, 0.0, 0.0);
                f.drag_move(now + 16.0, 60.0, 120.0);
                now + 16.0
            }),
        ];
        for (tag, act) in cases {
            let tex = Texture::decode_png(bytes).unwrap();
            let mut f = Figure::new(240.0, 292.0, 1.0, tex, false, "#FFBC79", None, -0.6, 0.78, 0.0);
            let mut now = 1000.0;
            for _ in 0..200 { now += 16.0; f.tick(now); }
            let t = act(&mut f, now);
            let mut at = t;
            if tag != "wave" { for _ in 0..300 { at += 16.0; f.tick(at); } }
            let (rgba, w, h) = f.render(at);
            let file = std::fs::File::create(dir.join(format!("pose-{tag}.png"))).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(rgba).unwrap();
        }
    }

    #[test]
    #[ignore]
    fn write_head_snapshot() {
        let dir = std::path::Path::new("/tmp/skin-render");
        std::fs::create_dir_all(dir).unwrap();
        for name in ["pablo", "scout", "raven"] {
            let bytes: &[u8] = match name {
                "pablo" => include_bytes!("../fixtures/skin-endman.png"),
                "scout" => include_bytes!("../fixtures/skin-scout.png"),
                _ => include_bytes!("../fixtures/skin-raven.png"),
            };
            let tex = Texture::decode_png(bytes).unwrap();
            let img = crate::head::head_pixels(&tex, 64).unwrap();
            let file = std::fs::File::create(dir.join(format!("head-{name}.png"))).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), 64, 64);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(img.as_bytes()).unwrap();
        }
    }
}

#[cfg(test)]
mod yaw_probe {
    use super::*;
    #[test]
    #[ignore]
    fn probe_yaw() {
        let skin = Texture::decode_png(include_bytes!("../fixtures/skin-endman.png")).unwrap();
        for y in [-0.8, -1.0, -1.2] {
            let mut f = Figure::new(240.0, 320.0, 1.0, skin.clone(), false, "#FFBC79", None, y, 0.88, 0.0);
            f.set_head(0.3, 0.0);
            let (px, w, h) = f.render(0.0);
            let file = std::fs::File::create(format!("/tmp/probe{y}.png")).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(px).unwrap();
        }
    }
}
