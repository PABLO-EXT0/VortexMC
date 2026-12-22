//! The island designs. Each instance gets one of the big ones; servers, Horizon steps and clouds use the small ones.
use crate::voxels::{Block, Crust, House, World};

/// The big designs, one per kind of instance. `pick::island_for` chooses among them.
pub const BIG: [&str; 10] = [
    "northstar",
    "meadowcraft",
    "wildisles",
    "polarnight",
    "deepend",
    "netherrush",
    "redstonelab",
    "oldschool",
    "autumn",
    "endgarden",
];
/// Small islands for saved servers.
pub const SERVERS: [&str; 7] = ["s0", "s1", "s2", "s3", "s4", "h0", "h1"];

/// Where the player stands on a design, as a block position on its surface.
pub fn stand(name: &str) -> (i32, i32) {
    match name {
        "northstar" | "redstonelab" | "oldschool" | "fresh" => (3, 4),
        "meadowcraft" => (1, 0),
        "wildisles" => (2, 3),
        "polarnight" => (4, 4),
        "deepend" => (0, 5),
        "netherrush" => (-1, 0),
        "autumn" => (2, 3),
        "endgarden" => (2, 4),
        _ => (1, 2),
    }
}

fn seed(name: &str) -> u32 {
    match name {
        "northstar" => 11,
        "meadowcraft" => 23,
        "wildisles" => 35,
        "polarnight" => 47,
        "deepend" => 59,
        "netherrush" => 61,
        "redstonelab" => 73,
        "oldschool" => 85,
        "autumn" => 97,
        "endgarden" => 109,
        "s0" => 3,
        "s1" => 9,
        "s2" => 15,
        "s3" => 21,
        "s4" => 27,
        "h0" => 33,
        "h1" => 39,
        "z0" => 45,
        "z1" => 51,
        "z2" => 57,
        "z3" => 63,
        "plate" => 69,
        "shop" => 71,
        "ore" => 97,
        "lost" => 95,
        "fresh" => 18,
        "c0" => 75,
        "c1" => 81,
        _ => 7,
    }
}

/// Builds a design. `variant` 0 is the design as drawn; odd variants are mirrored and higher ones get another
/// coastline and other plants, so two instances with one design still look different.
pub fn build(name: &str, variant: u32) -> World {
    let big = BIG.contains(&name) || name == "fresh";
    let mut w = World::new(
        if big { 7 } else { 4 },
        seed(name) + (variant / 2) * 97,
        variant % 2 == 1,
    );
    if big {
        big_island(&mut w, name);
    } else {
        small_island(&mut w, name);
    }
    w
}

fn crust(under: Block, rock: Block, ores: &[Block]) -> Crust<'_> {
    Crust {
        under,
        rock,
        ores,
        depth: 1.0,
    }
}

fn big_island(w: &mut World, name: &str) {
    match name {
        "meadowcraft" => meadow(w),
        "wildisles" => isles(w),
        "polarnight" => polar(w),
        "deepend" => deep_end(w),
        "netherrush" => nether(w),
        "redstonelab" => redstone(w),
        "oldschool" => castle(w),
        "autumn" => autumn(w),
        "endgarden" => end_garden(w),
        "fresh" => fresh(w),
        _ => northstar(w),
    }
}

/// An observatory among amethyst spires.
fn northstar(w: &mut World) {
    w.base(
        &crust("dirt", "stone", &["amethyst", "amethyst", "iron"]),
        |_, _, d| {
            if d > 6.0 {
                "stone"
            } else {
                "grass"
            }
        },
    );
    w.spike((-4, 2, 1), 8, "amethyst");
    w.spike((-5, -1, 1), 5, "amethyst");
    w.spike((-1, 5, 1), 4, "amethyst");
    w.spike((4, -5, 1), 5, "amethyst");
    w.fill((-1, -4, 1), (2, -1, 5), "white");
    w.fill((-2, -5, 6), (3, 0, 6), "dark");
    w.fill((-1, -4, 7), (2, -1, 8), "blue");
    w.fill((0, -3, 9), (1, -2, 9), "blue");
    for (x, y) in [(2, -2), (2, -3), (0, -1)] {
        w.set(x, y, 3, "window");
    }
    w.fill((0, -1, 1), (0, -1, 2), "dark");
    w.set(1, -2, 10, "lamp");
    w.fill((0, 0, 0), (0, 5, 0), "path");
    w.tree((5, 0, 1), 5, "blossom", "log");
    w.scatter(26, &["bell", "tulip", "crystal"], &["grass"]);
    w.set(1, 1, 1, "lantern");
    w.set(-1, 1, 1, "lantern");
}

/// A cottage with a chimney, a wheat field and a pond.
fn meadow(w: &mut World) {
    w.base(&crust("dirt", "stone", &["coal", "iron"]), |_, _, _| {
        "grass"
    });
    w.house(&House {
        at: (-4, -5, 1),
        size: (5, 4, 3),
        wall: "plank",
        roof: "roof",
        corner: "log",
    });
    w.fill((-2, -2, 1), (-2, -2, 2), "dark");
    w.fill((-4, -5, 4), (-4, -5, 8), "brick");
    w.tree((4, -4, 1), 5, "leaf", "log");
    w.tree((-5, 3, 1), 4, "leaf", "log");
    w.fill((2, 2, 0), (5, 3, 0), "water");
    w.fill((3, 1, 0), (4, 4, 0), "water");
    w.fill((-1, 2, 0), (0, 5, 0), "farm");
    w.fill((-1, 2, 1), (0, 5, 1), "wheat");
    w.fill((-2, -1, 0), (-2, 1, 0), "path");
    w.scatter(40, &["poppy", "daisy", "tulip", "daisy"], &["grass"]);
}

/// A beach with palms, a hut and a jetty.
fn isles(w: &mut World) {
    w.base(&crust("sand", "stone", &["copper", "moss"]), |_, _, d| {
        if d > 6.1 {
            "water"
        } else if d > 4.2 {
            "sand"
        } else {
            "grass"
        }
    });
    w.palm((-3, 3, 1), 6);
    w.palm((3, -4, 1), 7);
    w.tree((-3, -3, 1), 5, "jungle", "log");
    w.fill((-1, -2, 1), (1, 0, 1), "log");
    w.fill((-1, -2, 2), (1, 0, 3), "plank");
    w.set(1, -1, 2, "window");
    w.set(0, 0, 2, "window");
    w.fill((-2, -3, 4), (2, 1, 4), "jungle");
    w.fill((-1, -2, 5), (1, 0, 5), "jungle");
    w.fill((4, 2, 1), (7, 2, 1), "plank");
    w.set(7, 2, 2, "lantern");
    w.scatter(24, &["reed", "poppy"], &["grass"]);
}

/// An igloo, a frozen pond and snowy pines.
fn polar(w: &mut World) {
    w.base(
        &crust("dirt", "stone", &["ice", "ice", "iron"]),
        |_, _, _| "snow",
    );
    for (x, y, h) in [(-4, -3, 7), (4, -5, 6), (-5, 2, 5), (-1, -5, 5)] {
        w.pine((x, y, 1), h, "snowb");
    }
    for z in 0..4 {
        for x in -3..=3 {
            for y in -3..=3 {
                let reach = f64::from(x * x + y * y) + (f64::from(z) * 1.05).powi(2);
                if reach.sqrt() < 3.1 {
                    w.set(x + 1, y, z + 1, "white");
                }
            }
        }
    }
    w.set(1, 3, 1, "dark");
    w.fill((0, 3, 1), (0, 4, 2), "white");
    w.fill((2, 3, 1), (2, 4, 2), "white");
    w.set(1, 3, 2, "white");
    w.set(4, 0, 2, "window");
    w.fill((-4, 4, 0), (-2, 5, 0), "ice");
    w.spike((5, 2, 1), 4, "ice");
    w.set(3, 4, 1, "lantern");
    w.set(-1, 3, 1, "lantern");
}

/// A deepslate cliff with a lake that falls over the edge.
fn deep_end(w: &mut World) {
    let crust = Crust {
        under: "deep",
        rock: "deep",
        ores: &["diamond", "diamond", "gold", "emerald"],
        depth: 1.5,
    };
    w.base(
        &crust,
        |x, _, d| if d < 3.4 && x > -2 { "water" } else { "deep" },
    );
    w.fill((-5, -4, 1), (-3, 1, 3), "deep");
    w.fill((-5, -3, 4), (-4, 0, 5), "deep");
    w.set(-3, -1, 2, "diamond");
    w.set(-3, 1, 1, "gold");
    w.set(-3, -3, 3, "emerald");
    w.fill((-4, 2, 1), (-2, 2, 1), "deep");
    w.set(-3, -2, 4, "lamp");
    w.fill((4, -5, 1), (4, -5, 5), "dark");
    w.fill((0, -5, 1), (0, -5, 5), "dark");
    w.fill((0, -5, 5), (4, -5, 5), "dark");
    w.fill((2, -5, 3), (2, -5, 4), "lamp");
    w.fill((1, 3, 1), (3, 3, 1), "plank");
    w.fill((3, 2, 0), (3, 7, 0), "water");
    w.fill((3, 6, -8), (3, 6, -1), "water");
    w.spike((5, 1, 1), 4, "diamond");
    w.set(-1, 4, 1, "lantern");
    w.set(4, 4, 1, "lantern");
}

/// A portal above a lava lake.
fn nether(w: &mut World) {
    w.base(
        &crust("nether", "nether", &["magma", "gold", "magma"]),
        |x, y, d| {
            if x > 0 && y > 0 && d < 5.0 {
                "lava"
            } else if d > 5.6 {
                "nether"
            } else {
                "crimson"
            }
        },
    );
    w.fill((-2, -4, 1), (2, -4, 7), "obsidian");
    w.fill((-1, -4, 2), (1, -4, 6), "portal");
    w.tree((-5, 1, 1), 4, "cleaf", "obsidian");
    w.spike((5, -3, 1), 6, "nether");
    w.spike((-3, 4, 1), 3, "magma");
    w.fill((3, 6, -8), (3, 6, 0), "lava");
    w.fill((3, 4, 0), (3, 6, 0), "lava");
    w.fill((1, 2, 1), (4, 2, 1), "obsidian");
    w.scatter(10, &["torch"], &["crimson"]);
}

/// A white test floor with wires, lamps and an antenna.
fn redstone(w: &mut World) {
    w.base(
        &crust("stone", "deep", &["redOre", "redOre", "copper"]),
        |x, y, d| {
            if d > 5.9 {
                "stone"
            } else if (x + y) % 4 == 0 {
                "iron"
            } else {
                "white"
            }
        },
    );
    w.fill((-5, -4, 1), (-3, -2, 4), "white");
    w.fill((-5, -4, 5), (-3, -2, 5), "copper");
    w.set(-3, -3, 2, "window");
    w.set(-4, -2, 2, "window");
    w.set(-3, -3, 3, "redLamp");
    w.fill((1, -5, 1), (3, -3, 2), "copper");
    w.fill((2, -4, 3), (2, -4, 7), "iron");
    w.fill((1, -4, 8), (3, -4, 8), "iron");
    w.set(2, -4, 9, "redLamp");
    w.fill((-3, 1, 1), (4, 1, 1), "wire");
    w.fill((1, -1, 1), (1, 4, 1), "wire");
    w.fill((4, 0, 1), (5, 2, 2), "lamp");
    w.set(4, 1, 3, "redLamp");
    w.fill((-4, 3, 1), (-3, 4, 3), "iron");
    w.set(-3, 4, 2, "lamp");
    w.set(1, 5, 1, "redLamp");
}

/// A small brick keep with four cobble towers.
fn castle(w: &mut World) {
    w.base(
        &crust("dirt", "cobble", &["brick", "coal", "gold"]),
        |_, _, _| "grass",
    );
    w.fill((-4, -4, 1), (1, 1, 4), "brick");
    for (x, y) in [(-5, -5), (1, -5), (-5, 1), (1, 1)] {
        w.fill((x, y, 1), (x + 1, y + 1, 6), "cobble");
        w.set(x, y, 7, "cobble");
        w.set(x + 1, y + 1, 7, "cobble");
    }
    for i in [-4, -2, 0] {
        w.set(i, 1, 5, "brick");
        w.set(1, i, 5, "brick");
    }
    w.fill((-1, 1, 1), (0, 1, 2), "dark");
    for (x, y) in [(2, -2), (1, -2), (-3, 1)] {
        w.set(x, y, 3, "window");
    }
    w.fill((-3, -3, 5), (-1, -1, 6), "roof");
    w.fill((-2, -2, 7), (-2, -2, 8), "roof");
    w.fill((0, 2, 0), (0, 6, 0), "path");
    w.tree((5, -3, 1), 5, "leaf", "log");
    w.scatter(22, &["poppy", "daisy"], &["grass"]);
    w.set(1, 3, 1, "lantern");
    w.set(-1, 3, 1, "lantern");
}

/// A windmill among orange trees.
fn autumn(w: &mut World) {
    w.base(&crust("dirt", "stone", &["coal", "copper"]), |_, _, d| {
        if d > 6.2 {
            "path"
        } else {
            "grass"
        }
    });
    w.fill((-3, -4, 1), (-1, -2, 2), "cobble");
    w.fill((-3, -4, 3), (-1, -2, 6), "white");
    w.fill((-4, -5, 7), (0, -1, 7), "dark");
    w.fill((-3, -4, 8), (-1, -2, 8), "dark");
    w.set(-2, -3, 9, "dark");
    w.set(-1, -3, 4, "window");
    w.fill((-2, -2, 1), (-2, -2, 2), "dark");
    w.fill((-2, -1, 2), (-2, -1, 8), "white");
    w.fill((-5, -1, 5), (1, -1, 5), "white");
    w.set(-2, -1, 5, "log");
    w.tree((4, -3, 1), 5, "autumn", "log");
    w.tree((-5, 3, 1), 4, "autumn", "log");
    w.fill((0, 1, 0), (1, 3, 0), "farm");
    w.fill((0, 1, 1), (1, 3, 1), "wheat");
    w.scatter(20, &["poppy", "torch", "wheat"], &["grass"]);
}

/// Pale stone with obsidian pillars and a portal.
fn end_garden(w: &mut World) {
    w.base(
        &crust("end", "end", &["obsidian", "amethyst"]),
        |_, _, _| "end",
    );
    for (x, y, h) in [(-4, -3, 8), (3, -5, 6), (-5, 3, 4)] {
        w.fill((x, y, 1), (x + 1, y + 1, h), "obsidian");
        w.set(x, y, h + 1, "amethyst");
    }
    w.fill((0, -2, 1), (3, 1, 1), "obsidian");
    w.fill((1, -1, 1), (2, 0, 1), "portal");
    w.spike((5, 1, 1), 4, "amethyst");
    w.scatter(16, &["crystal", "bell"], &["end"]);
    w.set(0, 3, 1, "lantern");
}

/// The island a new instance starts as: a hut, a path and two trees.
fn fresh(w: &mut World) {
    w.base(
        &crust("dirt", "stone", &["coal", "copper", "iron"]),
        |_, _, _| "grass",
    );
    w.house(&House {
        at: (-3, -3, 1),
        size: (5, 4, 3),
        wall: "plank",
        roof: "roof",
        corner: "log",
    });
    w.tree((-4, 3, 1), 4, "leaf", "log");
    w.tree((4, -3, 1), 5, "leaf", "log");
    w.fill((1, 1, 0), (1, 6, 0), "path");
    w.scatter(20, &["daisy", "poppy", "tulip"], &["grass"]);
}

fn small_island(w: &mut World, name: &str) {
    let green = crust("dirt", "stone", &["coal"]);
    match name {
        "s0" => {
            w.base(&green, |_, _, _| "grass");
            for (x, y, h) in [(-2, -2, 6), (2, -3, 4), (-3, 1, 4)] {
                w.pine((x, y, 1), h, "pine");
            }
            w.fill((0, -1, 1), (1, 0, 2), "plank");
            w.fill((-1, -2, 3), (2, 1, 3), "dark");
            w.set(1, 0, 2, "window");
        }
        "s1" => {
            w.base(&crust("dirt", "stone", &["gold"]), |_, _, _| "grass");
            w.house(&House {
                at: (-3, -3, 1),
                size: (4, 3, 2),
                wall: "white",
                roof: "blue",
                corner: "dark",
            });
            w.fill((2, 0, 1), (3, 1, 2), "plank");
            w.fill((2, 0, 3), (3, 1, 3), "roof");
            w.scatter(9, &["poppy", "daisy"], &["grass"]);
        }
        "s2" => {
            w.base(&crust("sand", "stone", &["copper"]), |_, _, d| {
                if d > 2.6 {
                    "water"
                } else {
                    "sand"
                }
            });
            w.palm((-2, 0, 1), 5);
            w.fill((1, -2, 1), (2, -1, 3), "copper");
            w.set(2, -1, 4, "lamp");
        }
        "s3" => {
            w.base(&crust("dirt", "stone", &["ice"]), |_, _, _| "snow");
            w.spike((-2, -1, 1), 6, "ice");
            w.spike((2, -2, 1), 4, "ice");
            w.pine((-1, 3, 1), 3, "snowb");
        }
        "s4" => {
            w.base(&crust("nether", "nether", &["magma"]), |_, _, d| {
                if d < 2.0 {
                    "lava"
                } else {
                    "nether"
                }
            });
            w.spike((-3, 0, 1), 4, "magma");
            w.spike((1, -3, 1), 5, "nether");
        }
        "h0" => {
            w.base(&crust("dirt", "stone", &["iron"]), |_, _, _| "grass");
            w.house(&House {
                at: (-3, -2, 1),
                size: (5, 3, 2),
                wall: "log",
                roof: "dark",
                corner: "log",
            });
            w.pine((-3, 3, 1), 3, "pine");
        }
        "h1" => {
            w.base(&crust("stone", "deep", &["iron"]), |_, _, _| "stone");
            w.fill((-2, -2, 1), (1, 1, 2), "iron");
            w.fill((-1, -1, 3), (0, 0, 3), "copper");
            w.set(1, 0, 2, "lamp");
        }
        "z0" => {
            w.base(&crust("stone", "deep", &["iron"]), |_, _, _| "stone");
            w.fill((-2, -2, 1), (0, 0, 2), "cobble");
            w.set(0, -1, 2, "window");
            w.set(2, 0, 1, "lantern");
            w.fill((-1, -1, 3), (-1, -1, 4), "iron");
        }
        "z1" => {
            w.base(&crust("obsidian", "obsidian", &["amethyst"]), |_, _, _| {
                "obsidian"
            });
            w.fill((-2, -2, 1), (1, 1, 3), "obsidian");
            w.set(1, 0, 2, "portal");
            w.set(0, 1, 2, "portal");
            w.set(-1, -1, 4, "lamp");
        }
        "z2" => {
            w.base(&crust("dirt", "stone", &["ice"]), |_, _, _| "snow");
            w.pine((-2, -2, 1), 5, "snowb");
            w.pine((2, -2, 1), 3, "snowb");
            w.fill((0, 0, 1), (1, 1, 1), "snowb");
        }
        "z3" => {
            w.base(&crust("end", "end", &[]), |_, _, _| "end");
            w.fill((-1, -1, 1), (0, 0, 5), "obsidian");
            w.fill((-1, -1, 6), (0, 0, 6), "lamp");
        }
        "c0" => {
            w.fill((-4, -1, 0), (3, 1, 0), "snowb");
            w.fill((-2, -3, 0), (2, 2, 0), "snowb");
            w.fill((1, -2, 0), (5, 0, 0), "snowb");
        }
        "c1" => {
            w.fill((-1, -5, 0), (1, 4, 0), "snowb");
            w.fill((-3, -2, 0), (2, 1, 0), "snowb");
            w.fill((0, 0, 0), (3, 3, 0), "snowb");
        }
        "plate" => {
            w.base(
                &Crust {
                    depth: 0.9,
                    ..green
                },
                |_, _, _| "grass",
            );
            w.scatter(5, &["daisy", "poppy"], &["grass"]);
        }
        // Settings: a workshop.
        "shop" => {
            w.base(
                &crust("stone", "deep", &["redOre", "iron", "gold"]),
                |_, _, _| "stone",
            );
            w.fill((-3, -3, 1), (0, -2, 3), "copper");
            w.fill((-3, -3, 4), (0, -2, 4), "dark");
            w.set(0, -2, 2, "window");
            w.fill((2, -2, 1), (2, -2, 4), "iron");
            w.set(2, -2, 5, "redLamp");
            w.fill((-2, 1, 1), (-1, 1, 1), "plank");
            w.set(-2, 1, 2, "lamp");
            w.fill((0, 0, 1), (2, 0, 1), "wire");
        }
        // Discover offline or empty: a lump of ore.
        "ore" => {
            w.fill((-2, -2, 0), (2, 2, 1), "stone");
            w.fill((-2, -2, 2), (0, 0, 3), "coal");
            w.set(2, 0, 2, "copper");
            w.set(1, 2, 1, "gold");
            w.set(2, 1, 0, "diamond");
            w.set(-2, 2, 1, "coal");
        }
        // Something could not be opened: mossy ruins.
        "lost" => {
            let crust = Crust {
                under: "dirt",
                rock: "stone",
                ores: &["coal"],
                depth: 1.2,
            };
            w.base(&crust, |_, _, d| if d > 3.0 { "moss" } else { "cobble" });
            w.fill((-2, -2, 1), (1, -2, 2), "cobble");
            w.fill((-2, -1, 1), (-2, 1, 1), "cobble");
            w.set(1, -2, 3, "cobble");
        }
        // Anything else is a single block, used as an icon: `block:ice`.
        other => {
            let block = crate::iso::BLOCKS
                .iter()
                .find(|b| Some(b.0) == other.strip_prefix("block:"));
            w.set(0, 0, 0, block.map_or("stone", |b| b.0));
        }
    }
}
