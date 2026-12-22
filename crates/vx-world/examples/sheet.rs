//! Writes the drawings to PPM files for a look: `cargo run -p vx-world --example sheet -- <dir>`.
use std::io::Write;

fn save(dir: &str, name: &str, width: u32, height: u32, rgb: impl Iterator<Item = u8>) {
    let mut out = format!("P6 {width} {height} 255\n").into_bytes();
    out.extend(rgb);
    std::fs::File::create(format!("{dir}/{name}.ppm"))
        .and_then(|mut f| f.write_all(&out))
        .unwrap_or_else(|e| eprintln!("{name}: {e}"));
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let over_grey = |p: &vx_world::Rgba| -> Vec<u8> {
        p.data
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|c| {
                [0, 1, 2].map(|i| {
                    ((u32::from(c[i]) * u32::from(c[3]) + 90 * (255 - u32::from(c[3]))) / 255) as u8
                })
            })
            .collect()
    };
    for name in vx_world::islands::BIG {
        for variant in 0..3 {
            let start = std::time::Instant::now();
            let island = vx_world::iso::island(name, variant, 420);
            println!(
                "{name}~{variant} {:?} {:?}",
                start.elapsed(),
                (island.picture.width, island.picture.height)
            );
            let p = &island.picture;
            save(
                &dir,
                &format!("{name}-{variant}"),
                p.width,
                p.height,
                over_grey(p).into_iter(),
            );
        }
    }
    for name in [
        "s0",
        "s1",
        "s2",
        "s3",
        "s4",
        "h0",
        "h1",
        "z0",
        "z1",
        "z2",
        "z3",
        "c0",
        "c1",
        "block:ice",
        "block:lamp",
    ] {
        let p = vx_world::iso::island(name, 0, 210).picture;
        save(
            &dir,
            &name.replace(':', "-"),
            p.width,
            p.height,
            over_grey(&p).into_iter(),
        );
    }
    let palette = vx_world::palette::bundled("tropical-cove").expect("bundled");
    let start = std::time::Instant::now();
    let g = vx_world::ground::ground(&palette, 34);
    println!("ground {:?}", start.elapsed());
    save(
        &dir,
        "ground",
        g.earth.width,
        g.earth.height,
        g.earth.data.into_iter(),
    );
    save(
        &dir,
        "map",
        g.map.width,
        g.map.height,
        over_grey(&g.map).into_iter(),
    );
}
