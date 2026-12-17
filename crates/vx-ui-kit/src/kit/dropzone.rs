//! components/dropzone.js: a file drop target. Filters the obvious (kind, size) and says plainly why; the caller still
//! validates every file. Click or Enter / Space opens the picker; state is idle | over | reject | busy | done | error.

use super::format::format_bytes;
use vx_ui_base::i18n::{t, t_with};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Idle,
    Over,
    Reject,
    Busy,
    Done,
    Error,
}

/// `accept`: extensions (".png") or MIME types ("image/png", "image/*").
pub fn fits(accept: &[&str], name: &str, mime: &str) -> bool {
    accept.is_empty()
        || accept.iter().any(|a| {
            if a.starts_with('.') {
                name.to_lowercase().ends_with(&a.to_lowercase())
            } else if let Some(p) = a.strip_suffix('*') {
                mime.starts_with(p)
            } else {
                mime == *a
            }
        })
}

/// While dragging only the MIME type is known (not the name): extensions always pass, MIME patterns are checked.
pub fn drag_ok(accept: &[&str], held_mimes: &[&str]) -> bool {
    accept.is_empty()
        || held_mimes.iter().all(|m| {
            accept.iter().any(|a| match a.strip_prefix('.') {
                Some(_) => true,
                None => a.strip_suffix('*').map_or(*m == *a, |p| m.starts_with(p)),
            })
        })
}

pub struct File<'a> {
    pub name: &'a str,
    pub mime: &'a str,
    pub size: u64,
}

pub struct Dropzone {
    pub accept: Vec<String>,
    pub max_bytes: u64,
    pub multiple: bool,
    pub disabled: bool,
    pub hint: String,
    pub state: State,
    /// Text under the title: the hint, or the current message.
    pub text: String,
}

#[derive(Debug, PartialEq)]
pub enum Take {
    /// Hand these file indices to the caller (state is now Busy).
    Go(Vec<usize>),
    /// Refused with the message shown (state Error).
    Refused,
    Nothing,
}

impl Dropzone {
    pub fn new(accept: &[&str], max_bytes: u64, multiple: bool, hint: &str) -> Self {
        Self {
            accept: accept.iter().map(|s| s.to_string()).collect(),
            max_bytes,
            multiple,
            disabled: false,
            hint: hint.into(),
            state: State::Idle,
            text: hint.into(),
        }
    }

    fn set(&mut self, s: State, text: Option<String>) {
        self.state = s;
        self.text = text.unwrap_or_else(|| self.hint.clone());
    }

    /// The icon the state shows.
    pub fn icon(&self) -> &'static str {
        match self.state {
            State::Done => "circle-check",
            State::Error => "circle-x",
            _ => "upload",
        }
    }

    /// Enter or Space on the zone opens the file picker (unless disabled).
    pub fn key_opens_picker(&self, key: &str) -> bool {
        !self.disabled && matches!(key, "Enter" | " ")
    }

    pub fn drag_over(&mut self, held: &[&str]) {
        if self.disabled {
            return;
        }
        let ok = drag_ok(
            &self.accept.iter().map(String::as_str).collect::<Vec<_>>(),
            held,
        );
        self.state = if ok { State::Over } else { State::Reject };
    }

    pub fn drag_leave(&mut self) {
        if matches!(self.state, State::Over | State::Reject) {
            self.state = State::Idle;
        }
    }

    /// Files arrived (drop or picker).
    pub fn take(&mut self, files: &[File]) -> Take {
        if self.disabled {
            return Take::Nothing;
        }
        let n = if self.multiple {
            files.len()
        } else {
            files.len().min(1)
        };
        let files = &files[..n];
        if files.is_empty() {
            return Take::Nothing;
        }
        let accept: Vec<&str> = self.accept.iter().map(String::as_str).collect();
        if let Some(w) = files.iter().find(|f| !fits(&accept, f.name, f.mime)) {
            self.set(
                State::Error,
                Some(t_with("dropzone.wrong_type", &[("name", w.name)])),
            );
            return Take::Refused;
        }
        if let Some(b) = files.iter().find(|f| f.size > self.max_bytes) {
            let max = format_bytes(self.max_bytes as f64, true);
            self.set(
                State::Error,
                Some(t_with(
                    "dropzone.too_big",
                    &[("name", b.name), ("max", &max)],
                )),
            );
            return Take::Refused;
        }
        self.set(State::Busy, Some(t("dropzone.reading")));
        Take::Go((0..n).collect())
    }

    /// The caller finished: Ok = done, Err(message) = error with its message.
    pub fn finished(&mut self, r: Result<(), String>) {
        match r {
            Ok(()) => self.set(State::Done, Some(t("dropzone.done"))),
            Err(m) => self.set(State::Error, Some(m)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f<'a>(name: &'a str, mime: &'a str, size: u64) -> File<'a> {
        File { name, mime, size }
    }

    #[test]
    fn fits_by_extension_mime_and_wildcard() {
        assert!(fits(&[], "x", ""));
        assert!(fits(&[".PNG"], "a.png", ""));
        assert!(!fits(&[".png"], "a.jpg", "image/png"));
        assert!(fits(&["image/*"], "a", "image/webp"));
        assert!(!fits(&["image/*"], "a", "text/plain"));
        assert!(fits(&["application/zip"], "a", "application/zip"));
    }

    #[test]
    fn drag_only_knows_mime() {
        assert!(drag_ok(&[".zip"], &["application/zip"]));
        assert!(drag_ok(&["image/*"], &["image/png", "image/gif"]));
        assert!(!drag_ok(&["image/*"], &["image/png", "text/plain"]));
        assert!(drag_ok(&[], &["x/y"]));
    }

    #[test]
    fn wrong_type_and_too_big_are_said_plainly() {
        vx_ui_base::i18n::set_locale("en");
        let mut d = Dropzone::new(&[".zip"], 5 * 1048576, false, "hint");
        assert_eq!(d.take(&[f("a.txt", "", 1)]), Take::Refused);
        assert_eq!(
            (d.state, d.text.as_str()),
            (State::Error, "a.txt is not a file this accepts")
        );
        assert_eq!(d.icon(), "circle-x");
        assert_eq!(d.take(&[f("a.zip", "", 6 * 1048576)]), Take::Refused);
        assert_eq!(d.text, "a.zip is too big. The limit is 5 MB.");
    }

    #[test]
    fn busy_then_done_or_error_single_file_only() {
        vx_ui_base::i18n::set_locale("en");
        let mut d = Dropzone::new(&[], u64::MAX, false, "hint");
        assert_eq!(d.take(&[f("a", "", 1), f("b", "", 1)]), Take::Go(vec![0]));
        assert_eq!(
            (d.state, d.text.as_str()),
            (State::Busy, "Checking the file")
        );
        d.finished(Ok(()));
        assert_eq!(
            (d.state, d.text.as_str(), d.icon()),
            (State::Done, "Added", "circle-check")
        );
        d.finished(Err("bad pack".into()));
        assert_eq!((d.state, d.text.as_str()), (State::Error, "bad pack"));
        let mut m = Dropzone::new(&[], u64::MAX, true, "h");
        assert_eq!(
            m.take(&[f("a", "", 1), f("b", "", 1)]),
            Take::Go(vec![0, 1])
        );
        assert_eq!(m.take(&[]), Take::Nothing);
    }

    #[test]
    fn disabled_ignores_everything_and_drag_states_reset() {
        let mut d = Dropzone::new(&["image/*"], 10, false, "h");
        d.drag_over(&["text/plain"]);
        assert_eq!(d.state, State::Reject);
        d.drag_leave();
        assert_eq!(d.state, State::Idle);
        d.drag_over(&["image/png"]);
        assert_eq!(d.state, State::Over);
        assert!(d.key_opens_picker("Enter") && d.key_opens_picker(" ") && !d.key_opens_picker("a"));
        d.disabled = true;
        assert_eq!(d.take(&[f("a", "image/png", 1)]), Take::Nothing);
        assert!(!d.key_opens_picker("Enter"));
    }
}
