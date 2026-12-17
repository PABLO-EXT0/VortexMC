//! fonts.css as data: which family each bundled file serves, its weight range and the unicode ranges that pick
//! the Latin or Latin-extended subset. The woff2 files are converted to TrueType (by a script kept on branch `python-archive`)
//! because Slint loads TTF/OTF; ui/shell.slint imports each one, which embeds and registers it. The icon font is kept for the
//! XMCL layout's ligature glyphs (U3).

pub struct Face {
    pub family: &'static str,
    /// CSS weight range; a variable font covers all of it, a static one a single weight.
    pub weight: (u16, u16),
    pub file: &'static str,
    /// `unicode-range` of the subset, "" for the whole font.
    pub range: &'static str,
}

impl Face {
    /// Slint matches a font by family and weight only, so a second subset under the same family competes with the
    /// Latin one (measured in U1: with both loaded, weights 300 and 400 fell back to the system font). The Latin-extended
    /// subsets stay on disk but are not loaded; see the ledger note on the `latin-ext` rows.
    pub fn loaded(&self) -> bool {
        !self.file.contains("latin-ext")
    }
}

/// The family name Slint knows a CSS family by (the name inside the font file, not the `@font-face` alias).
pub fn native_family(css: &str) -> &str {
    match css {
        "Inter Variable" => "Inter",
        "Onest Variable" => "Onest",
        "Bricolage Grotesque Variable" => "Bricolage Grotesque 96pt ExtraBold",
        "Atkinson Hyperlegible Next Variable" => "Atkinson Hyperlegible Next",
        other => other,
    }
}

const LATIN: &str = "U+0000-00FF, U+0131, U+0152-0153, U+02BB-02BC, U+02C6, U+02DA, U+02DC, U+0304, U+0308, U+0329, U+2000-206F, U+20AC, U+2122, U+2191, U+2193, U+2212, U+2215, U+FEFF, U+FFFD";
const EXT: &str = "U+0100-02BA, U+02BD-02C5, U+02C7-02CC, U+02CE-02D7, U+02DD-02FF, U+0304, U+0308, U+0329, U+1D00-1DBF, U+1E00-1E9F, U+1EF2-1EFF, U+2020, U+20A0-20AB, U+20AD-20C0, U+2113, U+2C60-2C7F, U+A720-A7FF";

pub static FACES: &[Face] = &[
    Face {
        family: "Inter Variable",
        weight: (100, 900),
        file: "inter-latin-wght-normal",
        range: LATIN,
    },
    Face {
        family: "Inter Variable",
        weight: (100, 900),
        file: "inter-latin-ext-wght-normal",
        range: EXT,
    },
    Face {
        family: "Onest Variable",
        weight: (100, 900),
        file: "onest-latin-wght-normal",
        range: LATIN,
    },
    Face {
        family: "Onest Variable",
        weight: (100, 900),
        file: "onest-latin-ext-wght-normal",
        range: EXT,
    },
    Face {
        family: "Bricolage Grotesque Variable",
        weight: (200, 800),
        file: "bricolage-grotesque-latin-wght-normal",
        range: LATIN,
    },
    Face {
        family: "Bricolage Grotesque Variable",
        weight: (200, 800),
        file: "bricolage-grotesque-latin-ext-wght-normal",
        range: EXT,
    },
    Face {
        family: "Atkinson Hyperlegible Next Variable",
        weight: (200, 800),
        file: "atkinson-hyperlegible-next-latin-wght-normal",
        range: LATIN,
    },
    Face {
        family: "Atkinson Hyperlegible Next Variable",
        weight: (200, 800),
        file: "atkinson-hyperlegible-next-latin-ext-wght-normal",
        range: EXT,
    },
    Face {
        family: "Roboto",
        weight: (400, 400),
        file: "roboto-400",
        range: "",
    },
    Face {
        family: "Roboto",
        weight: (500, 500),
        file: "roboto-500",
        range: "",
    },
    Face {
        family: "Roboto",
        weight: (700, 700),
        file: "roboto-700",
        range: "",
    },
    Face {
        family: "Material Icons",
        weight: (400, 400),
        file: "material-icons",
        range: "",
    },
];

/// The families the token stacks name first, per `data-font` (tokens.css): what a text run asks for.
pub fn families() -> Vec<&'static str> {
    let mut v: Vec<&str> = FACES.iter().map(|f| f.family).collect();
    v.dedup();
    v
}

/// Where a face's TrueType file is in the source tree. The files are embedded into the binary once, by the `import`
/// lines at the top of ui/shell.slint (Slint registers a font that a .slint file imports); a test keeps the two in step.
pub fn source_path(file: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../vx-ui/assets/fonts")
        .join(format!("{file}.ttf"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face_blocks() -> Vec<String> {
        let css = include_str!("../../vx-ui/assets/web/css/fonts.css");
        css.split("@font-face")
            .skip(1)
            .map(|b| b.split('}').next().unwrap_or("").to_string())
            .collect()
    }

    #[test]
    fn manifest_matches_fonts_css() {
        let blocks = face_blocks();
        assert_eq!(blocks.len(), FACES.len(), "one entry per @font-face");
        for (b, f) in blocks.iter().zip(FACES) {
            assert!(
                b.contains(&format!("font-family: \"{}\"", f.family)),
                "{}",
                f.file
            );
            assert!(b.contains(&format!("/{}.woff2", f.file)), "{}", f.file);
            let w = if f.weight.0 == f.weight.1 {
                f.weight.0.to_string()
            } else {
                format!("{} {}", f.weight.0, f.weight.1)
            };
            assert!(
                b.contains(&format!("font-weight: {w}")),
                "{} weight {w}",
                f.file
            );
            if !f.range.is_empty() {
                assert!(b.contains(f.range), "{} range", f.file);
            }
        }
    }

    #[test]
    fn every_woff2_has_a_face_and_a_ttf() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../vx-ui/assets/web/assets/fonts");
        let mut files: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| {
                e.ok()?
                    .file_name()
                    .to_str()?
                    .strip_suffix(".woff2")
                    .map(String::from)
            })
            .collect();
        files.sort();
        let mut faces: Vec<&str> = FACES.iter().map(|f| f.file).collect();
        faces.sort();
        assert_eq!(files, faces);
        for f in FACES {
            let d = std::fs::read(source_path(f.file))
                .unwrap_or_else(|_| panic!("{} has TrueType data", f.file));
            assert!(
                d.starts_with(&[0, 1, 0, 0]) || d.starts_with(b"OTTO") || d.starts_with(b"true"),
                "{} is sfnt",
                f.file
            );
        }
    }

    #[test]
    fn the_shell_imports_every_face() {
        let slint = include_str!("../../vx-ui-slint/ui/shell.slint");
        for f in FACES {
            let imported = slint.contains(&format!(
                "import \"../../vx-ui/assets/fonts/{}.ttf\";",
                f.file
            ));
            assert_eq!(
                imported,
                f.loaded(),
                "{}: imported by shell.slint iff loaded()",
                f.file
            );
        }
    }

    #[test]
    fn variable_faces_keep_the_weight_axis() {
        // the fvar table tag is present in each variable file
        for f in FACES.iter().filter(|f| f.weight.0 != f.weight.1) {
            let d = std::fs::read(source_path(f.file)).unwrap();
            assert!(
                d.windows(4).any(|w| w == b"fvar"),
                "{} lost its wght axis",
                f.file
            );
        }
        assert_eq!(families().len(), 6);
        assert_eq!(native_family("Onest Variable"), "Onest");
        assert_eq!(native_family("Roboto"), "Roboto");
    }

    #[test]
    fn fonts_and_icons_ship_with_their_licences() {
        let third = format!("{}/../../THIRD_PARTY_LICENSES", env!("CARGO_MANIFEST_DIR"));
        let read = |f: &str| std::fs::read_to_string(format!("{third}/{f}")).unwrap();
        assert!(read("inter-OFL.txt")
            .to_uppercase()
            .contains("SIL OPEN FONT LICENSE"));
        assert!(read("lucide.txt").contains("ISC License"));
    }
}
