//! The Flatpak pickers against a stand-in portal on a private D-Bus (no dialog opens on the desktop).
#![cfg(target_os = "linux")]

use dbus::arg::{PropMap, RefArg, Variant};
use dbus::blocking::Connection;
use dbus::channel::{Channel, MatchingReceiver, Sender};
use dbus::message::MatchRule;
use dbus::Message;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;
use vx_shell::dialogs::Kind;

struct Bus(Child, String);
impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn private_bus() -> Option<Bus> {
    let mut child = Command::new("dbus-daemon")
        .args(["--session", "--nofork", "--print-address"])
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .ok()?;
    Some(Bus(child, line.trim().to_string()))
}

fn connect(address: &str) -> Connection {
    let mut channel = Channel::open_private(address).unwrap();
    channel.register().unwrap();
    channel.into()
}

/// Answers `calls` requests with (code, uri) and reports (method, sorted option names).
fn fake_portal(
    address: String,
    answers: Vec<(u32, &'static str)>,
) -> mpsc::Receiver<(String, Vec<String>)> {
    let (seen_tx, seen) = mpsc::channel();
    let (ready_tx, ready) = mpsc::channel();
    std::thread::spawn(move || {
        let bus = connect(&address);
        bus.request_name("org.freedesktop.portal.Desktop", false, true, true)
            .unwrap();
        let mut left = answers.into_iter();
        let mut n = 0;
        bus.start_receive(
            MatchRule::new_method_call(),
            Box::new(move |msg: Message, c: &Connection| {
                let (_, _, options): (String, String, PropMap) = msg.read3().unwrap();
                let mut names: Vec<String> = options.keys().cloned().collect();
                names.sort();
                let method = msg.member().unwrap().to_string();
                let Some((code, uri)) = left.next() else {
                    return true;
                };
                n += 1;
                let path = format!("/org/freedesktop/portal/desktop/request/x/{n}");
                let handle = dbus::Path::from(path.clone());
                c.send(msg.method_return().append1(handle)).unwrap();
                let mut results = PropMap::new();
                if !uri.is_empty() {
                    let uris: Box<dyn RefArg> = Box::new(vec![uri.to_string()]);
                    results.insert("uris".into(), Variant(uris));
                }
                let signal = Message::signal(
                    &path.into(),
                    &"org.freedesktop.portal.Request".into(),
                    &"Response".into(),
                )
                .append2(code, results);
                c.send(signal).unwrap();
                seen_tx.send((method, names)).unwrap();
                true
            }),
        );
        ready_tx.send(()).unwrap();
        while bus.process(Duration::from_millis(100)).is_ok() {}
    });
    ready.recv_timeout(Duration::from_secs(5)).unwrap();
    seen
}

#[test]
fn open_folder_save_cancel_and_failure() {
    let Some(daemon) = private_bus() else {
        eprintln!("skipped: no dbus-daemon here");
        return;
    };
    let seen = fake_portal(
        daemon.1.clone(),
        vec![
            (0, "file:///run/user/1000/doc/ab/My%20Pack.mrpack"),
            (0, "file:///home/p/games"),
            (0, "file:///home/p/out.zip"),
            (1, ""),
            (2, ""),
        ],
    );
    let client = connect(&daemon.1);
    let pick = |kind| vx_shell::portal::choose_on(&client, kind);
    let asked = || seen.recv_timeout(Duration::from_secs(5)).unwrap();

    let got = pick(Kind::OpenFile(&["Modpacks (*.mrpack;*.zip)"])).unwrap();
    assert_eq!(
        got,
        Some(PathBuf::from("/run/user/1000/doc/ab/My Pack.mrpack"))
    );
    assert_eq!(asked(), ("OpenFile".into(), vec!["filters".into()]));

    assert_eq!(
        pick(Kind::Folder).unwrap(),
        Some(PathBuf::from("/home/p/games"))
    );
    assert_eq!(asked(), ("OpenFile".into(), vec!["directory".into()]));

    let got = pick(Kind::Save("out.zip", "Zip archive (*.zip)")).unwrap();
    assert_eq!(got, Some(PathBuf::from("/home/p/out.zip")));
    assert_eq!(
        asked(),
        (
            "SaveFile".into(),
            vec!["current_name".into(), "filters".into()]
        )
    );

    assert_eq!(pick(Kind::Folder).unwrap(), None);
    assert!(pick(Kind::Folder)
        .unwrap_err()
        .message
        .contains("not available"));
}
