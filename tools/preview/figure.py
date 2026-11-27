"""The Home figure of preview shots, drawn by the app's own renderer: `crates/vx-ui/src/skin_viewer.rs` and the spring
from `motion.rs` are built with plain rustc (no cargo, no crates; the PNG decoders are cut out). PREVIEW_SKIN names a
skin PNG to wear instead of the plain one; SLINT_SCALE_FACTOR is the screen's scale, as for the window."""
import os, re, subprocess
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SRC = os.path.join(ROOT, "crates", "vx-ui", "src")
MAIN = """
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a[i].parse::<f64>().unwrap();
    let skin = skin_viewer::Texture::from_rgba(std::fs::read(&a[3]).unwrap(), 64, 64);
    // as ui_u4.rs `start_home_figure` makes it
    let mut f = skin_viewer::Figure::new(n(0), n(1), n(2), skin, false, &a[4], None, -0.6, 0.85, 0.0);
    let (px, w, h) = f.render(0.0);
    std::fs::write(&a[5], px).unwrap();
    print!("{w} {h}");
}
"""

def build(cache):
    read = lambda n: open(os.path.join(SRC, n), encoding="utf-8").read()
    view, motion = read("skin_viewer.rs"), read("motion.rs")
    # the two decoders need crates; the preview hands over raw pixels
    for start, end in [("/// Base64 PNG", "impl Texture {"), ("    /// Decode a PNG", "    pub fn alpha(")]:
        a, b = view.index(start), view.index(end)
        view = view[:a] + view[b:]
    spring = "".join(re.search(p, motion, re.S | re.M).group(0) for p in [
        r"^#\[derive[^\n]*\n(?=pub struct Spring \{)pub struct Spring \{.*?^\}\n",
        r"^#\[derive[^\n]*\n(?=pub struct SpringState)pub struct SpringState \{.*?^\}\n",
        r"^pub fn step_spring.*?^\}\n"])
    src = f"#![allow(dead_code)]\nmod motion {{\n{spring}}}\nmod skin_viewer {{\n{view}}}\n{MAIN}"
    rs, exe = os.path.join(cache, "figure.rs"), os.path.join(cache, "figure")
    if not os.path.exists(exe) or not os.path.exists(rs) or open(rs, encoding="utf-8").read() != src:
        open(rs, "w", encoding="utf-8").write(src)
        subprocess.run(["nice", "rustc", "--edition", "2021", "-O", "-o", exe, rs], check=True)
    return exe

def plain_skin():
    im = Image.new("RGBA", (64, 64), (0, 0, 0, 0))
    for box, c in [((0, 0, 32, 16), "#c98a5e"), ((8, 0, 16, 8), "#3a2417"), ((16, 16, 40, 32), "#e8892e"),
                   ((40, 16, 56, 32), "#b9794f"), ((32, 48, 48, 64), "#b9794f"), ((0, 16, 16, 32), "#2f3b66"),
                   ((16, 48, 32, 64), "#283359"), ((9, 12, 11, 13), "#ffffff"), ((13, 12, 15, 13), "#ffffff")]:
        im.paste(c, box)
    return im

def home(cache, w, h, accent):
    """A PNG of the figure in a `w` x `h` logical box."""
    skin = os.environ.get("PREVIEW_SKIN")
    raw = os.path.join(cache, "skin.raw")
    open(raw, "wb").write((Image.open(skin).convert("RGBA") if skin else plain_skin()).tobytes())
    dpr = os.environ.get("PREVIEW_FIGURE_DPR") or os.environ.get("SLINT_SCALE_FACTOR") or "1"
    out = os.path.join(cache, "figure.rgba")
    size = subprocess.run([build(cache), str(w), str(h), dpr, raw, accent, out], check=True, capture_output=True, text=True).stdout
    png = os.path.join(cache, f"player-{w:.0f}x{h:.0f}@{dpr}.png")
    Image.frombytes("RGBA", tuple(map(int, size.split())), open(out, "rb").read()).save(png)
    return png
