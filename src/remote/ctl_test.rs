use super::*;

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

fn parse(words: &[&str]) -> Result<Invocation, String> {
    parse_args(&args(words), Path::new("/work/dir"))
}

fn request(words: &[&str]) -> Request {
    match parse(words) {
        Ok(Invocation::Send {
            socket: None,
            request,
        }) => request,
        other => panic!("unexpected: {other:?}"),
    }
}

#[test]
fn ctl_is_recognized_only_as_the_first_argument() {
    assert!(is_ctl(&args(&["mmterm", "ctl"])));
    assert!(is_ctl(&args(&["mmterm", "ctl", "list"])));
    assert!(!is_ctl(&args(&["mmterm"])));
    assert!(!is_ctl(&args(&["mmterm", "--scope", "ctl"])));
    assert!(!is_ctl(&args(&["mmterm", "--debug", "ctl"])));
}

#[test]
fn parses_each_command() {
    assert_eq!(request(&["list"]), Request::List);
    assert_eq!(request(&["new-tab"]), Request::NewTab { cwd: None });
    assert_eq!(request(&["focus-tab", "3"]), Request::FocusTab { tab: 3 });
    assert_eq!(
        request(&["split", "right"]),
        Request::Split {
            dir: SplitSide::Right
        }
    );
    assert_eq!(
        request(&["split", "down"]),
        Request::Split {
            dir: SplitSide::Down
        }
    );
    assert_eq!(
        request(&["send-text", "ls -la"]),
        Request::SendText {
            text: "ls -la".into(),
            pane: None
        }
    );
    assert_eq!(
        request(&["rename-tab", "build"]),
        Request::RenameTab {
            name: "build".into()
        }
    );
}

#[test]
fn new_tab_cwd_is_made_absolute_against_the_client_directory() {
    assert_eq!(
        request(&["new-tab", "--cwd", "/var/log"]),
        Request::NewTab {
            cwd: Some("/var/log".into())
        }
    );
    assert_eq!(
        request(&["new-tab", "--cwd", "src"]),
        Request::NewTab {
            cwd: Some("/work/dir/src".into())
        }
    );
    assert_eq!(
        request(&["new-tab", "--cwd=src"]),
        Request::NewTab {
            cwd: Some("/work/dir/src".into())
        }
    );
    assert!(parse(&["new-tab", "--cwd"]).is_err());
    assert!(parse(&["new-tab", "--cwd="]).is_err());
    assert!(parse(&["new-tab", "src"]).is_err());
    assert!(parse(&["new-tab", "--cwd", "a", "b"]).is_err());
}

#[test]
fn focus_tab_needs_one_positive_number() {
    for bad in [
        &["focus-tab"][..],
        &["focus-tab", "0"],
        &["focus-tab", "-1"],
        &["focus-tab", "two"],
        &["focus-tab", "1", "2"],
    ] {
        assert!(parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn split_needs_right_or_down() {
    for bad in [
        &["split"][..],
        &["split", "left"],
        &["split", "up"],
        &["split", "right", "down"],
    ] {
        assert!(parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn send_text_takes_a_pane_and_joins_words() {
    assert_eq!(
        request(&["send-text", "--pane", "4", "echo", "hi"]),
        Request::SendText {
            text: "echo hi".into(),
            pane: Some(4)
        }
    );
    assert_eq!(
        request(&["send-text", "--pane=4", "x"]),
        Request::SendText {
            text: "x".into(),
            pane: Some(4)
        }
    );
    assert!(parse(&["send-text"]).is_err());
    assert!(parse(&["send-text", "--pane", "4"]).is_err());
    assert!(parse(&["send-text", "--pane"]).is_err());
    assert!(parse(&["send-text", "--pane", "x", "text"]).is_err());
}

#[test]
fn send_text_after_double_dash_is_literal() {
    assert_eq!(
        request(&["send-text", "--", "--pane", "4"]),
        Request::SendText {
            text: "--pane 4".into(),
            pane: None
        }
    );
    assert_eq!(
        request(&["send-text", "--", "--help"]),
        Request::SendText {
            text: "--help".into(),
            pane: None
        }
    );
    // Text that is not an option needs no separator, and keeps later dashes.
    assert_eq!(
        request(&["send-text", "git", "--version", "-V"]),
        Request::SendText {
            text: "git --version -V".into(),
            pane: None
        }
    );
}

#[test]
fn rename_tab_joins_words_and_allows_an_empty_name() {
    assert_eq!(
        request(&["rename-tab", "my", "tab"]),
        Request::RenameTab {
            name: "my tab".into()
        }
    );
    assert_eq!(
        request(&["rename-tab"]),
        Request::RenameTab { name: "".into() }
    );
}

#[test]
fn socket_option_comes_before_the_command() {
    assert_eq!(
        parse(&["--socket", "/tmp/s.sock", "list"]),
        Ok(Invocation::Send {
            socket: Some("/tmp/s.sock".into()),
            request: Request::List
        })
    );
    assert_eq!(
        parse(&["--socket=/tmp/s.sock", "list"]),
        Ok(Invocation::Send {
            socket: Some("/tmp/s.sock".into()),
            request: Request::List
        })
    );
    assert!(parse(&["--socket"]).is_err());
    assert!(parse(&["--socket", "/tmp/s.sock"]).is_err()); // no command
    assert!(parse(&["list", "--socket", "/tmp/s.sock"]).is_err());
}

#[test]
fn help_and_errors() {
    assert_eq!(parse(&["--help"]), Ok(Invocation::Help));
    assert_eq!(parse(&["-h"]), Ok(Invocation::Help));
    assert_eq!(parse(&["help"]), Ok(Invocation::Help));
    assert!(parse(&[]).is_err());
    assert!(parse(&["quit"]).is_err());
    assert!(parse(&["exec", "sh"]).is_err());
    assert!(parse(&["list", "extra"]).is_err());
}

#[test]
fn usage_lists_every_command() {
    for command in [
        "list",
        "new-tab",
        "focus-tab",
        "split",
        "send-text",
        "rename-tab",
    ] {
        assert!(USAGE.contains(command), "{command}");
    }
}

#[test]
fn the_flag_wins_over_the_environment() {
    assert_eq!(
        resolve_socket(Some("/a".into()), Some("/b".into())),
        Ok(PathBuf::from("/a"))
    );
    assert_eq!(
        resolve_socket(None, Some("/b".into())),
        Ok(PathBuf::from("/b"))
    );
    assert!(resolve_socket(None, None).is_err());
    assert!(resolve_socket(None, Some("".into())).is_err());
}

#[test]
fn exit_code_follows_the_reply() {
    assert_eq!(exit_code_for_reply(r#"{"ok":true}"#), 0);
    assert_eq!(exit_code_for_reply(r#"{"ok":true,"tab":1,"pane":3}"#), 0);
    assert_eq!(exit_code_for_reply(r#"{"ok":false,"error":"no tab 9"}"#), 1);
    assert_eq!(exit_code_for_reply("garbage"), 1);
    assert_eq!(exit_code_for_reply(""), 1);
}

#[test]
fn exchange_reports_a_socket_nobody_listens_on() {
    let tmp = tempfile::tempdir().unwrap();
    let err = exchange(&tmp.path().join("none.sock"), &Request::List).unwrap_err();
    assert!(err.contains("cannot connect"), "{err}");
}

#[test]
fn exchange_talks_to_a_server() {
    use crate::remote::socket::Server;
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("mmterm-1.sock");
    let (woken_tx, woken_rx) = std::sync::mpsc::channel();
    let server = Server::start(path.clone(), move || {
        let _ = woken_tx.send(());
    })
    .unwrap();
    let client = std::thread::spawn(move || {
        exchange(
            &path,
            &Request::RenameTab {
                name: "logs".into(),
            },
        )
    });
    woken_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let pending = server.take();
    assert_eq!(pending.len(), 1);
    assert_eq!(
        pending[0].request,
        Request::RenameTab {
            name: "logs".into()
        }
    );
    let _ = pending[0].reply.send(Response::ok().with_tab(1));
    let reply = client.join().unwrap().unwrap();
    assert_eq!(reply, r#"{"ok":true,"tab":1}"#);
    assert_eq!(exit_code_for_reply(&reply), 0);
}
