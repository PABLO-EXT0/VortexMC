//! A small NBT reader and writer for level.dat and servers.dat (core/nbt.py). Untrusted input: sizes, depth and
//! every length are checked before anything is allocated. Integer tags keep their NBT type through a round trip.

use crate::error::{VxError, VxResult};
use std::io::Read;

pub const MAX_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_DEPTH: usize = 24;

#[derive(Debug, Clone, PartialEq)]
pub enum Tag {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<u8>),
    String(String),
    /// (element type, items); an empty list read with type 0 keeps type 10 like Python.
    List(u8, Vec<Tag>),
    Compound(Compound),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

/// Insertion-ordered like a Python dict; a repeated key replaces the value in place.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Compound(pub Vec<(String, Tag)>);

impl Compound {
    pub fn get(&self, k: &str) -> Option<&Tag> {
        self.0.iter().find(|(n, _)| n == k).map(|(_, v)| v)
    }
    pub fn get_mut(&mut self, k: &str) -> Option<&mut Tag> {
        self.0.iter_mut().find(|(n, _)| n == k).map(|(_, v)| v)
    }
    pub fn insert(&mut self, k: &str, v: Tag) {
        match self.get_mut(k) {
            Some(slot) => *slot = v,
            None => self.0.push((k.to_string(), v)),
        }
    }
    pub fn remove(&mut self, k: &str) -> Option<Tag> {
        let i = self.0.iter().position(|(n, _)| n == k)?;
        Some(self.0.remove(i).1)
    }
}

impl Tag {
    pub fn kind(&self) -> u8 {
        match self {
            Tag::Byte(_) => 1,
            Tag::Short(_) => 2,
            Tag::Int(_) => 3,
            Tag::Long(_) => 4,
            Tag::Float(_) => 5,
            Tag::Double(_) => 6,
            Tag::ByteArray(_) => 7,
            Tag::String(_) => 8,
            Tag::List(..) => 9,
            Tag::Compound(_) => 10,
            Tag::IntArray(_) => 11,
            Tag::LongArray(_) => 12,
        }
    }
}

fn bad(why: &str) -> VxError {
    VxError::validation(format!(
        "That file is not valid NBT data{}",
        if why.is_empty() {
            String::new()
        } else {
            format!(": {why}")
        }
    ))
}

struct Reader<'a> {
    d: &'a [u8],
    i: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> VxResult<&'a [u8]> {
        if self.i + n > self.d.len() {
            return Err(bad("it ends early"));
        }
        let out = &self.d[self.i..self.i + n];
        self.i += n;
        Ok(out)
    }
    fn arr<const N: usize>(&mut self) -> VxResult<[u8; N]> {
        Ok(self.take(N)?.try_into().unwrap())
    }
    fn text(&mut self) -> VxResult<String> {
        let n = u16::from_be_bytes(self.arr()?) as usize;
        Ok(mutf8_decode(self.take(n)?))
    }
    fn count(&mut self, unit: usize) -> VxResult<usize> {
        let n = i32::from_be_bytes(self.arr()?);
        if n < 0 || (n as usize) * unit > self.d.len() - self.i {
            return Err(bad("a length is wrong"));
        }
        Ok(n as usize)
    }
    fn tag(&mut self, kind: u8, depth: usize) -> VxResult<Tag> {
        if depth > MAX_DEPTH {
            return Err(bad("it nests too deeply"));
        }
        Ok(match kind {
            1 => Tag::Byte(i8::from_be_bytes(self.arr()?)),
            2 => Tag::Short(i16::from_be_bytes(self.arr()?)),
            3 => Tag::Int(i32::from_be_bytes(self.arr()?)),
            4 => Tag::Long(i64::from_be_bytes(self.arr()?)),
            5 => Tag::Float(f32::from_be_bytes(self.arr()?)),
            6 => Tag::Double(f64::from_be_bytes(self.arr()?)),
            7 => {
                let n = self.count(1)?;
                Tag::ByteArray(self.take(n)?.to_vec())
            }
            8 => Tag::String(self.text()?),
            9 => {
                let elem = i8::from_be_bytes(self.arr()?);
                if !(0..=12).contains(&elem) {
                    return Err(bad("a list has an unknown type"));
                }
                let n = self.count(1)?;
                if n > 0 && elem == 0 {
                    return Err(bad("a list has no type"));
                }
                let mut items = Vec::with_capacity(n.min(4096));
                for _ in 0..n {
                    items.push(self.tag(elem as u8, depth + 1)?);
                }
                Tag::List(if elem == 0 { 10 } else { elem as u8 }, items)
            }
            10 => {
                let mut out = Compound::default();
                loop {
                    let t = i8::from_be_bytes(self.arr()?);
                    if t == 0 {
                        return Ok(Tag::Compound(out));
                    }
                    if !(1..=12).contains(&t) {
                        return Err(bad("a tag has an unknown type"));
                    }
                    let key = self.text()?;
                    let v = self.tag(t as u8, depth + 1)?;
                    out.insert(&key, v);
                }
            }
            11 => {
                let n = self.count(4)?;
                (0..n)
                    .map(|_| self.arr().map(i32::from_be_bytes))
                    .collect::<VxResult<_>>()
                    .map(Tag::IntArray)?
            }
            12 => {
                let n = self.count(8)?;
                (0..n)
                    .map(|_| self.arr().map(i64::from_be_bytes))
                    .collect::<VxResult<_>>()
                    .map(Tag::LongArray)?
            }
            _ => return Err(bad("a tag has an unknown type")),
        })
    }
}

/// The raw NBT bytes, gunzipped when compressed (never larger than MAX_BYTES).
pub fn unpack(data: &[u8]) -> VxResult<Vec<u8>> {
    if data.len() < 2 || data[..2] != [0x1f, 0x8b] {
        if data.len() > MAX_BYTES {
            return Err(bad("it is too large"));
        }
        return Ok(data.to_vec());
    }
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(data)
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut out)
        .map_err(|_| bad("it is damaged"))?;
    if out.len() > MAX_BYTES {
        return Err(bad("it is too large"));
    }
    Ok(out)
}

/// (root name, root compound).
pub fn loads(data: &[u8]) -> VxResult<(String, Compound)> {
    let raw = unpack(data)?;
    let mut r = Reader { d: &raw, i: 0 };
    if i8::from_be_bytes(r.arr()?) != 10 {
        return Err(bad("it does not start with a compound"));
    }
    let name = r.text()?;
    match r.tag(10, 0)? {
        Tag::Compound(c) => Ok((name, c)),
        _ => unreachable!(),
    }
}

fn text(out: &mut Vec<u8>, s: &str) -> VxResult<()> {
    let bytes = mutf8_encode(s);
    if bytes.len() > 0xFFFF {
        return Err(VxError::validation("A text value is too long to store"));
    }
    out.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
    out.extend_from_slice(&bytes);
    Ok(())
}

/// Java "Modified UTF-8", the text form NBT uses. NUL is `C0 80`, and characters above U+FFFF are written as two
/// 3-byte surrogates (CESU-8), which is what Minecraft reads and writes.
pub fn mutf8_encode(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for c in s.chars() {
        let cp = c as u32;
        if (1..0x80).contains(&cp) {
            out.push(cp as u8);
        } else if cp < 0x800 {
            out.push(0xC0 | (cp >> 6) as u8);
            out.push(0x80 | (cp & 0x3F) as u8);
        } else if cp < 0x1_0000 {
            push3(&mut out, cp);
        } else {
            let v = cp - 0x1_0000;
            push3(&mut out, 0xD800 + (v >> 10));
            push3(&mut out, 0xDC00 + (v & 0x3FF));
        }
    }
    out
}

fn push3(out: &mut Vec<u8>, u: u32) {
    out.push(0xE0 | (u >> 12) as u8);
    out.push(0x80 | ((u >> 6) & 0x3F) as u8);
    out.push(0x80 | (u & 0x3F) as u8);
}

/// Reads Modified UTF-8 (and, leniently, standard 4-byte UTF-8). Bad bytes become U+FFFD.
pub fn mutf8_decode(b: &[u8]) -> String {
    let at = |i: usize| b.get(i).map_or(0, |v| u32::from(*v) & 0x3F);
    let mut units: Vec<u16> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let c = u32::from(b[i]);
        let (cp, n) = if c & 0x80 == 0 {
            (c, 1)
        } else if c & 0xE0 == 0xC0 && i + 1 < b.len() {
            (((c & 0x1F) << 6) | at(i + 1), 2)
        } else if c & 0xF0 == 0xE0 && i + 2 < b.len() {
            (((c & 0x0F) << 12) | (at(i + 1) << 6) | at(i + 2), 3)
        } else if c & 0xF8 == 0xF0 && i + 3 < b.len() {
            (
                ((c & 0x07) << 18) | (at(i + 1) << 12) | (at(i + 2) << 6) | at(i + 3),
                4,
            )
        } else {
            units.push(0xFFFD);
            i += 1;
            continue;
        };
        if cp > 0xFFFF {
            let v = cp - 0x1_0000;
            units.push(0xD800 + (v >> 10) as u16);
            units.push(0xDC00 + (v & 0x3FF) as u16);
        } else {
            units.push(cp as u16);
        }
        i += n;
    }
    String::from_utf16_lossy(&units)
}

fn payload(out: &mut Vec<u8>, v: &Tag) -> VxResult<()> {
    match v {
        Tag::Byte(x) => out.extend_from_slice(&x.to_be_bytes()),
        Tag::Short(x) => out.extend_from_slice(&x.to_be_bytes()),
        Tag::Int(x) => out.extend_from_slice(&x.to_be_bytes()),
        Tag::Long(x) => out.extend_from_slice(&x.to_be_bytes()),
        Tag::Float(x) => out.extend_from_slice(&x.to_be_bytes()),
        Tag::Double(x) => out.extend_from_slice(&x.to_be_bytes()),
        Tag::ByteArray(b) => {
            out.extend_from_slice(&(b.len() as i32).to_be_bytes());
            out.extend_from_slice(b);
        }
        Tag::String(s) => text(out, s)?,
        Tag::List(elem, items) => {
            out.push(if items.is_empty() { 0 } else { *elem });
            out.extend_from_slice(&(items.len() as i32).to_be_bytes());
            for x in items {
                if x.kind() != *elem {
                    return Err(VxError::validation(
                        "A number does not fit its NBT type: list item of another type",
                    ));
                }
                payload(out, x)?;
            }
        }
        Tag::Compound(c) => {
            for (k, x) in &c.0 {
                out.push(x.kind());
                text(out, k)?;
                payload(out, x)?;
            }
            out.push(0);
        }
        Tag::IntArray(a) => {
            out.extend_from_slice(&(a.len() as i32).to_be_bytes());
            a.iter()
                .for_each(|x| out.extend_from_slice(&x.to_be_bytes()));
        }
        Tag::LongArray(a) => {
            out.extend_from_slice(&(a.len() as i32).to_be_bytes());
            a.iter()
                .for_each(|x| out.extend_from_slice(&x.to_be_bytes()));
        }
    }
    Ok(())
}

/// Uncompressed bytes, the format servers.dat uses.
pub fn dumps(name: &str, root: &Compound) -> VxResult<Vec<u8>> {
    let mut out = vec![10u8];
    text(&mut out, name)?;
    payload(&mut out, &Tag::Compound(root.clone()))?;
    Ok(out)
}

#[cfg(test)]
mod mutf8_tests {
    use super::*;

    #[test]
    fn emoji_and_nul_use_the_java_forms() {
        // U+1F3AE is written as the CESU surrogate pair, NUL as C0 80.
        assert_eq!(
            mutf8_encode("\u{1F3AE}"),
            [0xED, 0xA0, 0xBC, 0xED, 0xBE, 0xAE]
        );
        assert_eq!(mutf8_encode("\0"), [0xC0, 0x80]);
        assert_eq!(mutf8_encode("\u{e9}"), [0xC3, 0xA9]);
    }

    #[test]
    fn strings_round_trip_through_a_compound() {
        let text = "Friends \u{1F3AE} \0 \u{e9}";
        let mut root = Compound::default();
        root.insert("name", Tag::String(text.into()));
        let bytes = dumps("", &root).unwrap();
        let (_, back) = loads(&bytes).unwrap();
        assert_eq!(back.get("name"), Some(&Tag::String(text.into())));
    }

    #[test]
    fn minecraft_written_surrogates_decode() {
        assert_eq!(
            mutf8_decode(&[0xED, 0xA0, 0xBC, 0xED, 0xBE, 0xAE]),
            "\u{1F3AE}"
        );
        // Standard 4-byte UTF-8 from older launcher versions still reads.
        assert_eq!(mutf8_decode("\u{1F3AE}".as_bytes()), "\u{1F3AE}");
    }
}
