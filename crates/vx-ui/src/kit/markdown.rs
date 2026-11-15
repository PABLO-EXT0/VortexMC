//! components/markdown.js: a small Markdown reader for registry text. Remote text only ever becomes text spans:
//! headings, lists, paragraphs, bold, italic, code and https links. Anything else stays plain. Links open through
//! `dialog::external_plan` (the backend decides whether to ask).

#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    Plain(String),
    Bold(String),
    Em(String),
    Code(String),
    Link { text: String, href: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading { level: usize, text: String },
    Item(String),
    Para(String),
}

/// Split `line` at `**bold**`, `*em*`, `` `code` `` and `[text](url)` (the regex split of the JS, by hand).
pub fn inline_pieces(line: &str) -> Vec<Piece> {
    let b: Vec<char> = line.chars().collect();
    let mut out: Vec<Piece> = vec![];
    let mut plain = String::new();
    let mut i = 0;
    let flush = |plain: &mut String, out: &mut Vec<Piece>| {
        if !plain.is_empty() {
            out.push(Piece::Plain(std::mem::take(plain)));
        }
    };
    let find = |from: usize, pat: &[char]| {
        (from..b.len().saturating_sub(pat.len() - 1)).find(|&j| b[j..j + pat.len()] == *pat)
    };
    while i < b.len() {
        let rest = &b[i..];
        // **bold**: [^*]+ inside
        if rest.starts_with(&['*', '*']) {
            if let Some(end) =
                find(i + 2, &['*', '*']).filter(|&e| e > i + 2 && !b[i + 2..e].contains(&'*'))
            {
                flush(&mut plain, &mut out);
                out.push(Piece::Bold(b[i + 2..end].iter().collect()));
                i = end + 2;
                continue;
            }
        }
        // *em*: first char not * or whitespace, no * inside
        if b[i] == '*' && i + 1 < b.len() && b[i + 1] != '*' && !b[i + 1].is_whitespace() {
            if let Some(end) = (i + 2..b.len()).find(|&j| b[j] == '*') {
                flush(&mut plain, &mut out);
                out.push(Piece::Em(b[i + 1..end].iter().collect()));
                i = end + 1;
                continue;
            }
        }
        if b[i] == '`' {
            if let Some(end) = (i + 2..b.len()).find(|&j| b[j] == '`') {
                flush(&mut plain, &mut out);
                out.push(Piece::Code(b[i + 1..end].iter().collect()));
                i = end + 1;
                continue;
            }
        }
        if b[i] == '[' {
            if let Some(close) = (i + 2..b.len()).find(|&j| b[j] == ']') {
                if b.get(close + 1) == Some(&'(') {
                    if let Some(end) = (close + 3..b.len()).find(|&j| b[j] == ')') {
                        let href: String = b[close + 2..end].iter().collect();
                        if !href.chars().any(char::is_whitespace) && !b[i + 1..close].contains(&']')
                        {
                            flush(&mut plain, &mut out);
                            let text: String = b[i + 1..close].iter().collect();
                            // only https links are links; anything else keeps just its text
                            out.push(if href.starts_with("https://") {
                                Piece::Link { text, href }
                            } else {
                                Piece::Plain(text)
                            });
                            i = end + 1;
                            continue;
                        }
                    }
                }
            }
        }
        plain.push(b[i]);
        i += 1;
    }
    flush(&mut plain, &mut out);
    // adjacent plain pieces from a dropped link merge into the text around them
    let mut merged: Vec<Piece> = vec![];
    for p in out {
        match (merged.last_mut(), p) {
            (Some(Piece::Plain(a)), Piece::Plain(b)) => a.push_str(&b),
            (_, p) => merged.push(p),
        }
    }
    merged
}

pub fn blocks(text: &str) -> Vec<Block> {
    let mut out = vec![];
    let mut para: Vec<&str> = vec![];
    let flush = |para: &mut Vec<&str>, out: &mut Vec<Block>| {
        if !para.is_empty() {
            out.push(Block::Para(para.join(" ")));
            para.clear();
        }
    };
    for raw in text.lines() {
        let line = raw.trim();
        let hashes = line.chars().take_while(|&c| c == '#').count();
        if line.is_empty() {
            flush(&mut para, &mut out);
        } else if (1..=6).contains(&hashes) && line[hashes..].starts_with(char::is_whitespace) {
            flush(&mut para, &mut out);
            out.push(Block::Heading {
                level: hashes,
                text: line[hashes..].trim_start().into(),
            });
        } else if let Some(item) = ["- ", "* ", "+ "]
            .iter()
            .find_map(|p| line.strip_prefix(p))
            .or_else(|| {
                // `-\tx` style: marker followed by any whitespace
                let mut c = line.chars();
                matches!(c.next(), Some('-' | '*' | '+'))
                    .then(|| &line[1..])
                    .filter(|r| r.starts_with(char::is_whitespace))
            })
        {
            flush(&mut para, &mut out);
            out.push(Block::Item(item.trim_start().into()));
        } else {
            para.push(line);
        }
    }
    flush(&mut para, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(s: &str) -> Piece {
        Piece::Plain(s.into())
    }

    #[test]
    fn inline_kinds() {
        assert_eq!(
            inline_pieces("a **b** *c* `d` [e](https://x.y/z) f"),
            vec![
                plain("a "),
                Piece::Bold("b".into()),
                plain(" "),
                Piece::Em("c".into()),
                plain(" "),
                Piece::Code("d".into()),
                plain(" "),
                Piece::Link {
                    text: "e".into(),
                    href: "https://x.y/z".into()
                },
                plain(" f")
            ]
        );
    }

    #[test]
    fn only_https_links_are_links() {
        assert_eq!(inline_pieces("[x](http://a.b)"), vec![plain("x")]);
        assert_eq!(
            inline_pieces("[x](javascript:alert(1))"),
            vec![plain("x"), plain(")")]
                .into_iter()
                .fold(vec![], |mut a, p| {
                    if let (Some(Piece::Plain(l)), Piece::Plain(r)) = (a.last_mut(), &p) {
                        l.push_str(r)
                    } else {
                        a.push(p)
                    }
                    a
                })
        );
        assert_eq!(
            inline_pieces("[x](https://a.b c)"),
            vec![plain("[x](https://a.b c)")]
        );
        assert_eq!(
            inline_pieces("see [x](https://a.b)."),
            vec![
                plain("see "),
                Piece::Link {
                    text: "x".into(),
                    href: "https://a.b".into()
                },
                plain(".")
            ]
        );
    }

    #[test]
    fn markup_that_does_not_close_stays_text() {
        assert_eq!(inline_pieces("2 * 3 = 6"), vec![plain("2 * 3 = 6")]);
        assert_eq!(inline_pieces("**open"), vec![plain("**open")]);
        assert_eq!(inline_pieces("`open"), vec![plain("`open")]);
        assert_eq!(
            inline_pieces("<b>x</b> <script>"),
            vec![plain("<b>x</b> <script>")]
        );
        assert_eq!(inline_pieces(""), vec![]);
        assert_eq!(inline_pieces("****"), vec![plain("****")]);
    }

    #[test]
    fn blocks_headings_lists_paragraph_joining() {
        let b = blocks(
            "# Title\nline one\nline two\n\n- a\n* b\n+ c\n\n###### deep\n####### seven\n#nospace",
        );
        assert_eq!(
            b,
            vec![
                Block::Heading {
                    level: 1,
                    text: "Title".into()
                },
                Block::Para("line one line two".into()),
                Block::Item("a".into()),
                Block::Item("b".into()),
                Block::Item("c".into()),
                Block::Heading {
                    level: 6,
                    text: "deep".into()
                },
                Block::Para("####### seven #nospace".into()),
            ]
        );
        assert_eq!(blocks("a\r\nb\r\n"), vec![Block::Para("a b".into())]);
        assert_eq!(blocks("   \n\n"), vec![]);
        assert_eq!(blocks("-notalist"), vec![Block::Para("-notalist".into())]);
    }
}
