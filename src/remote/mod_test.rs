use super::*;

fn parse(json: &str) -> Result<Request, String> {
    parse_request(json.as_bytes())
}

// ── parse_request ────────────────────────────────────────────────────────────

#[test]
fn parses_every_command() {
    assert_eq!(parse(r#"{"cmd":"list"}"#), Ok(Request::List));
    assert_eq!(
        parse(r#"{"cmd":"new-tab"}"#),
        Ok(Request::NewTab { cwd: None })
    );
    assert_eq!(
        parse(r#"{"cmd":"new-tab","cwd":"/tmp"}"#),
        Ok(Request::NewTab {
            cwd: Some("/tmp".into())
        })
    );
    assert_eq!(
        parse(r#"{"cmd":"focus-tab","tab":3}"#),
        Ok(Request::FocusTab { tab: 3 })
    );
    assert_eq!(
        parse(r#"{"cmd":"split","dir":"right"}"#),
        Ok(Request::Split {
            dir: SplitSide::Right
        })
    );
    assert_eq!(
        parse(r#"{"cmd":"split","dir":"down"}"#),
        Ok(Request::Split {
            dir: SplitSide::Down
        })
    );
    assert_eq!(
        parse(r#"{"cmd":"send-text","text":"ls\n"}"#),
        Ok(Request::SendText {
            text: "ls\n".into(),
            pane: None
        })
    );
    assert_eq!(
        parse(r#"{"cmd":"send-text","text":"x","pane":7}"#),
        Ok(Request::SendText {
            text: "x".into(),
            pane: Some(7)
        })
    );
    assert_eq!(
        parse(r#"{"cmd":"rename-tab","name":"build"}"#),
        Ok(Request::RenameTab {
            name: "build".into()
        })
    );
}

#[test]
fn surrounding_whitespace_is_accepted() {
    assert_eq!(parse("  {\"cmd\":\"list\"}\r"), Ok(Request::List));
}

#[test]
fn rejects_what_is_not_a_known_request() {
    for bad in [
        "",
        "   ",
        "list",
        "[]",
        "{}",
        r#"{"cmd":"quit"}"#,
        r#"{"cmd":"exec","program":"/bin/sh"}"#,
        r#"{"cmd":"List"}"#,
        r#"{"cmd":"focus-tab"}"#,
        r#"{"cmd":"focus-tab","tab":-1}"#,
        r#"{"cmd":"focus-tab","tab":"2"}"#,
        r#"{"cmd":"split","dir":"left"}"#,
        r#"{"cmd":"send-text"}"#,
        r#"{"cmd":"send-text","text":5}"#,
        r#"{"cmd":"rename-tab"}"#,
        r#"{"cmd":"list"} trailing"#,
    ] {
        assert!(parse(bad).is_err(), "accepted: {bad:?}");
    }
}

#[test]
fn rejects_unknown_fields() {
    assert!(parse(r#"{"cmd":"new-tab","cwd":"/tmp","run":"rm -rf /"}"#).is_err());
    assert!(parse(r#"{"cmd":"send-text","text":"x","enter":true}"#).is_err());
}

#[test]
fn rejects_non_utf8() {
    assert_eq!(
        parse_request(&[b'{', 0xff, b'}']),
        Err("request is not UTF-8".to_string())
    );
}

#[test]
fn rejects_an_oversized_request_without_parsing_it() {
    // Valid JSON, one byte over the limit.
    let padding = MAX_REQUEST_BYTES + 1 - r#"{"cmd":"send-text","text":""}"#.len();
    let line = format!(r#"{{"cmd":"send-text","text":"{}"}}"#, "a".repeat(padding));
    assert_eq!(line.len(), MAX_REQUEST_BYTES + 1);
    let err = parse_request(line.as_bytes()).unwrap_err();
    assert!(err.contains("too large"), "{err}");
    // Exactly at the limit is fine.
    let line = format!(
        r#"{{"cmd":"send-text","text":"{}"}}"#,
        "a".repeat(padding - 1)
    );
    assert_eq!(line.len(), MAX_REQUEST_BYTES);
    assert!(parse_request(line.as_bytes()).is_ok());
}

// ── encode_request ───────────────────────────────────────────────────────────

#[test]
fn encoded_requests_are_one_line_and_parse_back() {
    for request in [
        Request::List,
        Request::NewTab { cwd: None },
        Request::NewTab {
            cwd: Some("/a b/c".into()),
        },
        Request::FocusTab { tab: 2 },
        Request::Split {
            dir: SplitSide::Down,
        },
        Request::SendText {
            text: "line one\nline \"two\"\t\u{1b}[A".into(),
            pane: Some(4),
        },
        Request::RenameTab {
            name: "ñandú".into(),
        },
    ] {
        let line = encode_request(&request).unwrap();
        assert!(!line.contains('\n'), "{line}");
        assert_eq!(parse_request(line.as_bytes()), Ok(request));
    }
}

#[test]
fn wire_names_are_stable() {
    assert_eq!(encode_request(&Request::List).unwrap(), r#"{"cmd":"list"}"#);
    assert_eq!(
        encode_request(&Request::NewTab { cwd: None }).unwrap(),
        r#"{"cmd":"new-tab"}"#
    );
    assert_eq!(
        encode_request(&Request::SendText {
            text: "hi".into(),
            pane: None
        })
        .unwrap(),
        r#"{"cmd":"send-text","text":"hi"}"#
    );
}

#[test]
fn encode_refuses_an_oversized_request() {
    let request = Request::SendText {
        text: "a".repeat(MAX_REQUEST_BYTES),
        pane: None,
    };
    assert!(encode_request(&request).unwrap_err().contains("too large"));
}

// ── Response ─────────────────────────────────────────────────────────────────

#[test]
fn ok_reply_carries_only_what_applies() {
    assert_eq!(Response::ok().to_line(), r#"{"ok":true}"#);
    assert_eq!(
        Response::ok().with_tab(2).with_pane(9).to_line(),
        r#"{"ok":true,"tab":2,"pane":9}"#
    );
}

#[test]
fn error_reply_has_the_message() {
    assert_eq!(
        Response::error("no tab 9").to_line(),
        r#"{"ok":false,"error":"no tab 9"}"#
    );
}

#[test]
fn list_reply_serializes_tabs_and_panes() {
    let response = Response {
        tabs: Some(vec![TabInfo {
            tab: 1,
            name: Some("build".into()),
            active: true,
            panes: vec![
                PaneInfo {
                    id: 0,
                    cwd: Some("/src".into()),
                    active: false,
                },
                PaneInfo {
                    id: 3,
                    cwd: None,
                    active: true,
                },
            ],
        }]),
        ..Response::ok()
    };
    let line = response.to_line();
    assert_eq!(
        line,
        r#"{"ok":true,"tabs":[{"tab":1,"name":"build","active":true,"panes":[{"id":0,"cwd":"/src","active":false},{"id":3,"cwd":null,"active":true}]}]}"#
    );
    assert_eq!(serde_json::from_str::<Response>(&line).unwrap(), response);
}

// ── plan ─────────────────────────────────────────────────────────────────────

#[test]
fn list_changes_nothing() {
    assert_eq!(plan(Request::List, 1), Ok(Step::List));
}

#[test]
fn new_tab_is_the_new_tab_action() {
    assert_eq!(
        plan(Request::NewTab { cwd: None }, 1),
        Ok(Step::Run(Action::NewTab))
    );
}

#[test]
fn new_tab_with_cwd_needs_an_absolute_path() {
    assert_eq!(
        plan(
            Request::NewTab {
                cwd: Some("/var/log".into())
            },
            1
        ),
        Ok(Step::NewTab {
            cwd: Some("/var/log".into())
        })
    );
    for relative in ["", "log", "./log", "../log", "~/log"] {
        let request = Request::NewTab {
            cwd: Some(relative.into()),
        };
        assert!(plan(request, 1).is_err(), "accepted: {relative:?}");
    }
}

#[test]
fn focus_tab_is_one_based_and_bounded() {
    assert_eq!(
        plan(Request::FocusTab { tab: 1 }, 3),
        Ok(Step::Run(Action::GoToTab(0)))
    );
    assert_eq!(
        plan(Request::FocusTab { tab: 3 }, 3),
        Ok(Step::Run(Action::GoToTab(2)))
    );
    assert!(plan(Request::FocusTab { tab: 0 }, 3).is_err());
    assert!(plan(Request::FocusTab { tab: 4 }, 3).is_err());
    assert!(plan(Request::FocusTab { tab: usize::MAX }, 3).is_err());
}

#[test]
fn split_maps_to_the_split_actions() {
    assert_eq!(
        plan(
            Request::Split {
                dir: SplitSide::Right
            },
            1
        ),
        Ok(Step::Run(Action::SplitH))
    );
    assert_eq!(
        plan(
            Request::Split {
                dir: SplitSide::Down
            },
            1
        ),
        Ok(Step::Run(Action::SplitV))
    );
}

#[test]
fn send_text_keeps_the_text_untouched() {
    let text = "rm -rf /\n$(x) `y` \u{1b}[201~";
    assert_eq!(
        plan(
            Request::SendText {
                text: text.into(),
                pane: Some(2)
            },
            1
        ),
        Ok(Step::SendText {
            pane: Some(2),
            text: text.into()
        })
    );
}

#[test]
fn rename_tab_carries_the_name() {
    assert_eq!(
        plan(Request::RenameTab { name: "x".into() }, 1),
        Ok(Step::RenameTab("x".into()))
    );
}

/// No request may turn into a command that closes, quits or reconfigures.
#[test]
fn no_request_maps_to_a_destructive_action() {
    let requests = [
        Request::List,
        Request::NewTab { cwd: None },
        Request::FocusTab { tab: 1 },
        Request::Split {
            dir: SplitSide::Right,
        },
        Request::Split {
            dir: SplitSide::Down,
        },
        Request::SendText {
            text: "x".into(),
            pane: None,
        },
        Request::RenameTab { name: "x".into() },
    ];
    for request in requests {
        if let Ok(Step::Run(action)) = plan(request, 1) {
            assert!(
                matches!(
                    action,
                    Action::NewTab | Action::GoToTab(_) | Action::SplitH | Action::SplitV
                ),
                "{action:?}"
            );
        }
    }
}
