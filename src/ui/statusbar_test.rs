use super::*;
use chrono::TimeZone;

/// The template resolved with only `%pwd` known, as the older tests expect.
fn resolve(template: &str, cwd: Option<&str>, now: &DateTime<Local>) -> Option<String> {
    let vars = StatusVars {
        cwd,
        ..StatusVars::default()
    };
    super::resolve(template, &vars, now)
}

fn fixed_now() -> chrono::DateTime<chrono::Local> {
    chrono::Local
        .with_ymd_and_hms(2026, 1, 15, 12, 30, 0)
        .unwrap()
}

#[test]
fn empty_template_returns_none() {
    assert!(resolve("", None, &fixed_now()).is_none());
}

#[test]
fn literal_text_rendered_verbatim() {
    assert_eq!(
        resolve("hello", None, &fixed_now()),
        Some("hello".to_string())
    );
}

#[test]
fn pwd_token_with_cwd_present() {
    assert_eq!(
        resolve("%pwd", Some("/home/user"), &fixed_now()),
        Some("/home/user".to_string())
    );
}

#[test]
fn pwd_token_without_cwd_returns_none() {
    assert!(resolve("%pwd", None, &fixed_now()).is_none());
}

#[test]
fn date_token_formats_date() {
    assert_eq!(
        resolve("%date{%Y-%m-%d}", None, &fixed_now()),
        Some("2026-01-15".to_string())
    );
}

#[test]
fn date_token_formats_time() {
    assert_eq!(
        resolve("%date{%H:%M}", None, &fixed_now()),
        Some("12:30".to_string())
    );
}

#[test]
fn template_preserves_literal_spaces_between_tokens() {
    assert_eq!(
        resolve("%pwd  |  %date{%H:%M}", Some("/src"), &fixed_now()),
        Some("/src  |  12:30".to_string())
    );
}

#[test]
fn pwd_token_removed_strips_trailing_space() {
    assert_eq!(
        resolve("%pwd %date{%H:%M}", None, &fixed_now()),
        Some("12:30".to_string())
    );
}

#[test]
fn pwd_and_literal_combined() {
    assert_eq!(
        resolve("%pwd  branch", Some("/src"), &fixed_now()),
        Some("/src  branch".to_string())
    );
}

#[test]
fn only_pwd_no_cwd_returns_none() {
    assert!(resolve("%pwd", None, &fixed_now()).is_none());
}

// ── shorten_home ─────────────────────────────────────────────────────────────

#[test]
fn shorten_home_replaces_prefix() {
    assert_eq!(shorten_home("/home/user/src", "/home/user"), "~/src");
}

#[test]
fn shorten_home_exact_match() {
    assert_eq!(shorten_home("/home/user", "/home/user"), "~");
}

#[test]
fn shorten_home_no_match_returns_unchanged() {
    assert_eq!(shorten_home("/tmp/foo", "/home/user"), "/tmp/foo");
}

#[test]
fn shorten_home_empty_home_returns_unchanged() {
    assert_eq!(shorten_home("/home/user/src", ""), "/home/user/src");
}

// ── pane_title_for_display ───────────────────────────────────────────────────

#[test]
fn pane_title_shown_when_pwd_not_in_right() {
    assert_eq!(
        pane_title_for_display(Some("vim"), false, Some("/src")),
        Some("vim")
    );
}

#[test]
fn pane_title_shown_when_title_differs_from_cwd() {
    assert_eq!(
        pane_title_for_display(Some("vim"), true, Some("/src")),
        Some("vim")
    );
}

#[test]
fn pane_title_suppressed_when_matches_cwd_and_pwd_in_right() {
    assert_eq!(
        pane_title_for_display(Some("/src"), true, Some("/src")),
        None
    );
}

#[test]
fn pane_title_shown_when_no_cwd() {
    assert_eq!(pane_title_for_display(Some("vim"), true, None), Some("vim"));
}

#[test]
fn pane_title_none_input_returns_none() {
    assert_eq!(pane_title_for_display(None, true, Some("/src")), None);
}

// ── apply_pwd_token ───────────────────────────────────────────────────────────

#[test]
fn apply_pwd_token_some_appends_cwd() {
    let mut s = String::from("prefix ");
    apply_pwd_token(&mut s, Some("/home/user"));
    assert_eq!(s, "prefix /home/user");
}

#[test]
fn apply_pwd_token_none_removes_trailing_space() {
    let mut s = String::from("prefix ");
    apply_pwd_token(&mut s, None);
    assert_eq!(s, "prefix");
}

#[test]
fn apply_pwd_token_none_no_trailing_space_unchanged() {
    let mut s = String::from("prefix");
    apply_pwd_token(&mut s, None);
    assert_eq!(s, "prefix");
}

// ── apply_date_token ─────────────────────────────────────────────────────────

#[test]
fn apply_date_token_known_format_appends_to_result() {
    use chrono::TimeZone;
    let now = chrono::Local
        .with_ymd_and_hms(2024, 1, 15, 12, 0, 0)
        .unwrap();
    let mut s = String::new();
    let rest = apply_date_token(&mut s, "%Y}", &now);
    assert_eq!(s, "2024");
    assert_eq!(rest, "");
}

#[test]
fn apply_date_token_no_close_brace_emits_literal() {
    use chrono::Local;
    let now = Local::now();
    let mut s = String::new();
    let rest = apply_date_token(&mut s, "unclosed", &now);
    assert_eq!(s, "%date{");
    assert_eq!(rest, "unclosed");
}

// ── %time / %host / %git / %cmd ──────────────────────────────────────────────

fn all_vars() -> StatusVars<'static> {
    StatusVars {
        cwd: Some("~/src"),
        git: Some("main"),
        host: Some("box"),
        cmd: Some("vim notes"),
    }
}

#[test]
fn time_token_is_hours_and_minutes() {
    assert_eq!(
        resolve("%time", None, &fixed_now()),
        Some("12:30".to_string())
    );
    let early = chrono::Local
        .with_ymd_and_hms(2026, 1, 15, 7, 5, 59)
        .unwrap();
    assert_eq!(resolve("%time", None, &early), Some("07:05".to_string()));
}

#[test]
fn every_token_resolved_in_place() {
    assert_eq!(
        super::resolve("%host:%pwd (%git) %cmd | %time", &all_vars(), &fixed_now()),
        Some("box:~/src (main) vim notes | 12:30".to_string())
    );
}

#[test]
fn absent_git_host_cmd_are_removed_with_the_space_before() {
    let vars = StatusVars {
        cwd: Some("/src"),
        ..StatusVars::default()
    };
    assert_eq!(
        super::resolve("%pwd %git %cmd %host %time", &vars, &fixed_now()),
        Some("/src 12:30".to_string())
    );
    assert_eq!(super::resolve("%git", &vars, &fixed_now()), None);
    assert_eq!(super::resolve("%host %cmd", &vars, &fixed_now()), None);
}

#[test]
fn absent_token_keeps_surrounding_literal_text() {
    let vars = StatusVars::default();
    assert_eq!(
        super::resolve("[%git]", &vars, &fixed_now()),
        Some("[]".to_string())
    );
}

#[test]
fn git_value_with_slashes_is_kept() {
    let vars = StatusVars {
        git: Some("feat/status-bar"),
        ..StatusVars::default()
    };
    assert_eq!(
        super::resolve("%git", &vars, &fixed_now()),
        Some("feat/status-bar".to_string())
    );
}

#[test]
fn percent_that_starts_no_token_is_literal() {
    assert_eq!(
        resolve("100% %pwd", Some("/src"), &fixed_now()),
        Some("100% /src".to_string())
    );
    assert_eq!(resolve("%", None, &fixed_now()), Some("%".to_string()));
    assert_eq!(resolve("%%", None, &fixed_now()), Some("%%".to_string()));
    assert_eq!(
        resolve("%unknown 50%", None, &fixed_now()),
        Some("%unknown 50%".to_string())
    );
    assert_eq!(resolve("ñ%é", None, &fixed_now()), Some("ñ%é".to_string()));
}

#[test]
fn values_are_not_expanded_again() {
    let vars = StatusVars {
        cmd: Some("%pwd %time"),
        cwd: Some("/src"),
        ..StatusVars::default()
    };
    assert_eq!(
        super::resolve("%cmd", &vars, &fixed_now()),
        Some("%pwd %time".to_string())
    );
}

// ── clock refresh ────────────────────────────────────────────────────────────

#[test]
fn uses_clock_only_for_time_and_date() {
    assert!(uses_clock("%time"));
    assert!(uses_clock("%pwd  %date{%H:%M}"));
    assert!(!uses_clock(""));
    assert!(!uses_clock("%pwd %git %host %cmd"));
    assert!(!uses_clock("%date"));
}

#[test]
fn until_next_minute_counts_down_to_the_boundary() {
    let at = |s| {
        chrono::Local
            .with_ymd_and_hms(2026, 1, 15, 12, 30, s)
            .unwrap()
    };
    assert_eq!(until_next_minute(&at(0)), Duration::from_secs(60));
    assert_eq!(until_next_minute(&at(1)), Duration::from_secs(59));
    assert_eq!(until_next_minute(&at(59)), Duration::from_secs(1));
    let half = at(59) + chrono::Duration::milliseconds(500);
    assert_eq!(until_next_minute(&half), Duration::from_millis(500));
}

#[test]
fn minute_tick_disabled_schedules_nothing() {
    let mut tick = MinuteTick::default();
    let now = Instant::now();
    assert_eq!(
        tick.poll(false, now, || panic!("not asked when disabled")),
        (false, None)
    );
}

#[test]
fn minute_tick_fires_once_per_deadline() {
    let mut tick = MinuteTick::default();
    let t0 = Instant::now();
    let secs = Duration::from_secs;

    // First poll only schedules.
    assert_eq!(
        tick.poll(true, t0, || secs(20)),
        (false, Some(t0 + secs(20)))
    );
    // Before the deadline: nothing due, deadline kept, clock not asked again.
    assert_eq!(
        tick.poll(true, t0 + secs(5), || panic!("deadline already known")),
        (false, Some(t0 + secs(20)))
    );
    // At the deadline: due, and the next one is scheduled.
    assert_eq!(
        tick.poll(true, t0 + secs(20), || secs(60)),
        (true, Some(t0 + secs(80)))
    );
    // Right after: not due again.
    assert_eq!(
        tick.poll(true, t0 + secs(21), || panic!("deadline already known")),
        (false, Some(t0 + secs(80)))
    );
}

#[test]
fn minute_tick_disabling_forgets_the_deadline() {
    let mut tick = MinuteTick::default();
    let t0 = Instant::now();
    tick.poll(true, t0, || Duration::from_secs(10));
    assert_eq!(
        tick.poll(false, t0 + Duration::from_secs(30), || Duration::ZERO),
        (false, None)
    );
    // Enabled again long after the old deadline: schedules, does not fire.
    assert_eq!(
        tick.poll(true, t0 + Duration::from_secs(40), || Duration::from_secs(
            7
        )),
        (false, Some(t0 + Duration::from_secs(47)))
    );
}

// ── host ─────────────────────────────────────────────────────────────────────

#[test]
fn short_host_cuts_at_first_dot() {
    assert_eq!(short_host("box.example.org"), Some("box"));
    assert_eq!(short_host("box"), Some("box"));
    assert_eq!(short_host("box.local\n"), Some("box"));
    assert_eq!(short_host(""), None);
    assert_eq!(short_host("  \n"), None);
    assert_eq!(short_host(".local"), None);
}

#[test]
fn hostname_is_stable_and_short() {
    let first = hostname();
    assert_eq!(first, hostname());
    if let Some(h) = first {
        assert!(!h.is_empty() && !h.contains('.'));
    }
}

// ── BranchCache ──────────────────────────────────────────────────────────────

fn key(pane: usize, cwd: &str) -> BranchKey {
    (pane, Some(cwd.to_string()))
}

#[test]
fn branch_cache_reads_once_within_the_interval() {
    let mut cache = BranchCache::default();
    let t0 = Instant::now();
    assert_eq!(
        cache.get(key(1, "/a"), t0, || Some("main".into())),
        Some("main")
    );
    let later = t0 + GIT_REFRESH - Duration::from_millis(1);
    assert_eq!(
        cache.get(key(1, "/a"), later, || panic!("still fresh")),
        Some("main")
    );
}

#[test]
fn branch_cache_refreshes_after_the_interval() {
    let mut cache = BranchCache::default();
    let t0 = Instant::now();
    cache.get(key(1, "/a"), t0, || Some("main".into()));
    assert_eq!(
        cache.get(key(1, "/a"), t0 + GIT_REFRESH, || Some("topic".into())),
        Some("topic")
    );
    // The refresh restarts the interval.
    assert_eq!(
        cache.get(
            key(1, "/a"),
            t0 + GIT_REFRESH + Duration::from_millis(5),
            || panic!("just refreshed")
        ),
        Some("topic")
    );
}

#[test]
fn branch_cache_new_directory_or_pane_reads_at_once() {
    let mut cache = BranchCache::default();
    let t0 = Instant::now();
    cache.get(key(1, "/a"), t0, || Some("main".into()));
    assert_eq!(
        cache.get(key(1, "/b"), t0, || Some("dev".into())),
        Some("dev")
    );
    assert_eq!(cache.get(key(2, "/b"), t0, || None), None);
    assert_eq!(cache.get((2, None), t0, || Some("x".into())), Some("x"));
}

#[test]
fn branch_cache_remembers_no_repository_too() {
    let mut cache = BranchCache::default();
    let t0 = Instant::now();
    assert_eq!(cache.get(key(1, "/tmp"), t0, || None), None);
    assert_eq!(
        cache.get(key(1, "/tmp"), t0 + Duration::from_secs(1), || panic!(
            "still fresh"
        )),
        None
    );
}
