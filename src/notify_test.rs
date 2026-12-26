use super::{Delivery, after_authorization, osascript_args};

#[test]
fn osascript_passes_title_and_body_as_arguments_not_script_text() {
    let args = osascript_args("Build", "done");
    let dashes = args.iter().position(|a| a == "--").expect("-- separator");
    assert_eq!(&args[dashes + 1..], ["Build", "done"]);
    // Nothing before the separator may carry the texts.
    assert!(
        args[..dashes]
            .iter()
            .all(|a| !a.contains("Build") && !a.contains("done"))
    );
}

/// Regression: the script used to be built by splicing the texts in with
/// Rust's `{:?}` escaping, which is not AppleScript's (a control character
/// became `\u{..}`, which AppleScript rejects). Text from an OSC 777 payload
/// must never be part of the script.
#[test]
fn osascript_keeps_quotes_and_backslashes_verbatim() {
    let title = r#"a "quoted" title"#;
    let body = r#"" & (do shell script "id") & " \ back\slash"#;
    let args = osascript_args(title, body);
    assert_eq!(args[args.len() - 2], title);
    assert_eq!(args[args.len() - 1], body);
    let script: Vec<&String> = args.iter().take(args.len() - 3).collect();
    assert!(script.iter().all(|a| !a.contains("do shell script")));
}

#[test]
fn osascript_title_starting_with_a_dash_is_not_taken_as_an_option() {
    let args = osascript_args("-e", "body");
    let dashes = args.iter().position(|a| a == "--").expect("-- separator");
    assert_eq!(args[dashes + 1], "-e");
}

#[test]
fn osascript_accepts_empty_and_non_ascii_text() {
    let args = osascript_args("", "compilación lista ✅");
    assert_eq!(args[args.len() - 2], "");
    assert_eq!(args[args.len() - 1], "compilación lista ✅");
}

#[test]
fn granted_authorization_posts_natively() {
    assert_eq!(after_authorization(true, false), Delivery::Native);
    assert_eq!(after_authorization(true, true), Delivery::Native);
}

/// macOS refuses some builds outright (it answers with an error, never
/// prompting). Those must still notify, through the fallback.
#[test]
fn refusal_with_an_error_falls_back() {
    assert_eq!(after_authorization(false, true), Delivery::Fallback);
}

/// A plain "no" is the user's own choice in System Settings; the fallback
/// must not be used to get around it.
#[test]
fn user_denial_stays_silent() {
    assert_eq!(after_authorization(false, false), Delivery::Suppressed);
}
