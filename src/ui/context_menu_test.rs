use super::*;

const M: MenuMetrics = MenuMetrics {
    cell_w: 8,
    row_h: 20,
};

fn pane(has_selection: bool, url: Option<&str>) -> MenuTarget {
    MenuTarget::Pane {
        has_selection,
        url: url.map(str::to_string),
    }
}

fn items(target: &MenuTarget) -> Vec<MenuItem> {
    entries(target).iter().map(|e| e.item).collect()
}

fn every_mode() -> Vec<InputMode> {
    vec![
        InputMode::Normal,
        InputMode::Insert,
        InputMode::Visual {
            start_col: 0,
            start_row: 0,
            cur_col: 1,
            cur_row: 0,
            anchored: true,
            linewise: false,
        },
        InputMode::RenameTab { buf: String::new() },
        InputMode::Search {
            query: String::new(),
            history_pos: None,
        },
        InputMode::CommandPalette {
            query: String::new(),
            selected: 0,
        },
        InputMode::QuitSave,
        InputMode::Screenshot {
            cx: 0,
            cy: 0,
            half_w: 1,
            half_h: 1,
        },
        InputMode::ScreenshotName {
            cx: 0,
            cy: 0,
            half_w: 1,
            half_h: 1,
            name: String::new(),
        },
    ]
}

// ── entries ──────────────────────────────────────────────────────────────────

#[test]
fn a_pane_lists_its_commands_in_order() {
    assert_eq!(
        items(&pane(true, None)),
        vec![
            MenuItem::Copy,
            MenuItem::Paste,
            MenuItem::SplitRight,
            MenuItem::SplitDown,
            MenuItem::ClosePane,
            MenuItem::NewTab,
        ]
    );
}

#[test]
fn copy_is_disabled_without_a_selection_and_nothing_else_is() {
    let rows = entries(&pane(false, None));
    assert_eq!(rows[0].item, MenuItem::Copy);
    assert!(!rows[0].enabled);
    assert!(rows[1..].iter().all(|e| e.enabled));
    assert!(entries(&pane(true, None)).iter().all(|e| e.enabled));
}

#[test]
fn the_link_rows_appear_only_on_a_link_right_after_paste() {
    let rows = items(&pane(false, Some("https://example.com")));
    assert_eq!(rows[1], MenuItem::Paste);
    assert_eq!(rows[2], MenuItem::OpenLink);
    assert_eq!(rows[3], MenuItem::CopyLink);
    assert_eq!(rows.len(), 8);
    let plain = items(&pane(false, None));
    assert!(!plain.contains(&MenuItem::OpenLink));
    assert!(!plain.contains(&MenuItem::CopyLink));
}

#[test]
fn a_tab_lists_rename_and_close() {
    let rows = entries(&MenuTarget::Tab(2));
    assert_eq!(
        rows.iter().map(|e| e.item).collect::<Vec<_>>(),
        vec![MenuItem::RenameTab, MenuItem::CloseTab]
    );
    assert!(rows.iter().all(|e| e.enabled));
}

#[test]
fn every_label_is_distinct_and_non_empty() {
    let all = [
        MenuItem::Copy,
        MenuItem::Paste,
        MenuItem::OpenLink,
        MenuItem::CopyLink,
        MenuItem::SplitRight,
        MenuItem::SplitDown,
        MenuItem::ClosePane,
        MenuItem::NewTab,
        MenuItem::RenameTab,
        MenuItem::CloseTab,
    ];
    let labels: std::collections::HashSet<&str> = all.iter().map(|i| i.label()).collect();
    assert_eq!(labels.len(), all.len());
    assert!(labels.iter().all(|l| !l.is_empty()));
}

// ── command ──────────────────────────────────────────────────────────────────

fn single_action(item: MenuItem, target: &MenuTarget) -> Action {
    match command(item, target) {
        Some(MenuCommand::Run(mut actions)) if actions.len() == 1 => actions.remove(0),
        _ => panic!("{item:?} should run exactly one action"),
    }
}

#[test]
fn pane_rows_run_the_matching_action() {
    let t = pane(true, None);
    assert!(matches!(single_action(MenuItem::Copy, &t), Action::Copy));
    assert!(matches!(single_action(MenuItem::Paste, &t), Action::Paste));
    assert!(matches!(
        single_action(MenuItem::SplitRight, &t),
        Action::SplitH
    ));
    assert!(matches!(
        single_action(MenuItem::SplitDown, &t),
        Action::SplitV
    ));
    assert!(matches!(
        single_action(MenuItem::ClosePane, &t),
        Action::ClosePane
    ));
    assert!(matches!(
        single_action(MenuItem::NewTab, &t),
        Action::NewTab
    ));
}

#[test]
fn link_rows_carry_the_link() {
    let t = pane(false, Some("https://example.com/a"));
    assert!(matches!(
        command(MenuItem::OpenLink, &t),
        Some(MenuCommand::OpenLink(u)) if u == "https://example.com/a"
    ));
    assert!(matches!(
        command(MenuItem::CopyLink, &t),
        Some(MenuCommand::CopyLink(u)) if u == "https://example.com/a"
    ));
}

#[test]
fn link_rows_without_a_link_do_nothing() {
    let t = pane(false, None);
    assert!(command(MenuItem::OpenLink, &t).is_none());
    assert!(command(MenuItem::CopyLink, &t).is_none());
}

#[test]
fn tab_rows_select_the_tab_first() {
    let t = MenuTarget::Tab(3);
    match command(MenuItem::RenameTab, &t) {
        Some(MenuCommand::Run(a)) => {
            assert!(matches!(a[..], [Action::GoToTab(3), Action::RenameTab]))
        }
        _ => panic!("rename should run actions"),
    }
    match command(MenuItem::CloseTab, &t) {
        Some(MenuCommand::Run(a)) => {
            assert!(matches!(a[..], [Action::GoToTab(3), Action::CloseTab]))
        }
        _ => panic!("close should run actions"),
    }
}

#[test]
fn a_row_of_the_other_target_does_nothing() {
    assert!(command(MenuItem::RenameTab, &pane(true, None)).is_none());
    assert!(command(MenuItem::CloseTab, &pane(true, None)).is_none());
    assert!(command(MenuItem::Copy, &MenuTarget::Tab(0)).is_none());
    assert!(command(MenuItem::ClosePane, &MenuTarget::Tab(0)).is_none());
}

// ── opens_on_pane ────────────────────────────────────────────────────────────

#[test]
fn opens_in_the_everyday_modes_only() {
    for mode in every_mode() {
        let everyday = matches!(
            mode,
            InputMode::Insert | InputMode::Normal | InputMode::Visual { .. }
        );
        assert_eq!(
            opens_on_pane(false, &mode, 0, false),
            everyday,
            "mode {mode:?}"
        );
        assert_eq!(
            opens_on_pane(false, &mode, 0, true),
            everyday,
            "mode {mode:?} with Shift"
        );
    }
}

#[test]
fn never_opens_while_a_dialog_owns_the_input() {
    for mode in every_mode() {
        for shift in [false, true] {
            assert!(!opens_on_pane(true, &mode, 0, shift), "mode {mode:?}");
        }
    }
}

#[test]
fn a_program_with_mouse_reports_keeps_the_right_button() {
    for mouse_mode in [1000, 1002, 1003] {
        assert!(!opens_on_pane(false, &InputMode::Insert, mouse_mode, false));
        assert!(!opens_on_pane(false, &InputMode::Normal, mouse_mode, false));
    }
}

#[test]
fn shift_opens_the_menu_despite_mouse_reports() {
    for mouse_mode in [1000, 1002, 1003] {
        assert!(opens_on_pane(false, &InputMode::Insert, mouse_mode, true));
    }
    // Shift does not get past a dialog or a prompt.
    assert!(!opens_on_pane(true, &InputMode::Insert, 1000, true));
    assert!(!opens_on_pane(false, &InputMode::QuitSave, 1000, true));
}

// ── menu_size / place ────────────────────────────────────────────────────────

#[test]
fn size_follows_the_widest_label_and_the_row_count() {
    let rows = entries(&pane(false, None)); // widest: "Split right" / "Close pane"
    let widest = rows
        .iter()
        .map(|e| e.item.label().len() as u32)
        .max()
        .unwrap();
    assert_eq!(
        menu_size(&rows, M),
        ((widest + 4) * 8 + 2, rows.len() as u32 * 20 + 2)
    );
}

#[test]
fn size_of_no_rows_is_just_the_frame() {
    assert_eq!(menu_size(&[], M), (4 * 8 + 2, 2));
}

#[test]
fn opens_right_of_and_below_the_pointer_when_it_fits() {
    assert_eq!(place((100, 50), (120, 80), (800, 600)), (100, 50));
}

#[test]
fn flips_to_the_other_side_of_the_pointer_near_an_edge() {
    // Too close to the right edge: the menu ends at the pointer.
    assert_eq!(place((750, 50), (120, 80), (800, 600)), (630, 50));
    // Too close to the bottom edge: the menu ends at the pointer.
    assert_eq!(place((100, 580), (120, 80), (800, 600)), (100, 500));
    // Corner: both.
    assert_eq!(place((790, 590), (120, 80), (800, 600)), (670, 510));
}

#[test]
fn exactly_fitting_does_not_flip() {
    assert_eq!(place((680, 520), (120, 80), (800, 600)), (680, 520));
}

#[test]
fn always_stays_inside_the_window() {
    let size = (120, 80);
    for window in [(800u32, 600u32), (130, 90), (200, 100)] {
        for ax in (0..window.0 + 40).step_by(7) {
            for ay in (0..window.1 + 40).step_by(7) {
                let (x, y) = place((ax, ay), size, window);
                assert!(x + size.0 <= window.0, "x {x} at ({ax},{ay}) in {window:?}");
                assert!(y + size.1 <= window.1, "y {y} at ({ax},{ay}) in {window:?}");
            }
        }
    }
}

#[test]
fn a_menu_larger_than_the_window_starts_at_the_origin() {
    assert_eq!(place((30, 20), (120, 80), (100, 60)), (0, 0));
    assert_eq!(place((0, 0), (120, 80), (0, 0)), (0, 0));
}

// ── ContextMenu ──────────────────────────────────────────────────────────────

fn open(target: MenuTarget) -> ContextMenu {
    ContextMenu::open(target, (100, 50), M, (800, 600))
}

#[test]
fn open_places_the_menu_and_highlights_nothing() {
    let menu = open(pane(false, None));
    let (w, h) = menu_size(&menu.entries, M);
    assert_eq!(menu.rect, [100, 50, w, h]);
    assert_eq!(menu.selected, None);
    assert_eq!(menu.row_h, 20);
}

#[test]
fn open_near_the_corner_keeps_the_menu_in_the_window() {
    let menu = ContextMenu::open(pane(false, None), (799, 599), M, (800, 600));
    let [x, y, w, h] = menu.rect;
    assert!(x + w <= 800 && y + h <= 600);
}

#[test]
fn hit_finds_each_row() {
    let menu = open(pane(false, None));
    let [x, y, w, _] = menu.rect;
    for i in 0..menu.entries.len() {
        let top = (y + 1 + i as u32 * 20) as f64;
        assert_eq!(menu.hit((x + 5) as f64, top), MenuHit::Entry(i));
        assert_eq!(menu.hit((x + w - 2) as f64, top + 19.0), MenuHit::Entry(i));
    }
}

#[test]
fn hit_on_the_border_is_inside_but_no_row() {
    let menu = open(pane(false, None));
    let [x, y, w, h] = menu.rect;
    assert_eq!(menu.hit(x as f64, (y + 10) as f64), MenuHit::Inside);
    assert_eq!(menu.hit((x + 5) as f64, y as f64), MenuHit::Inside);
    assert_eq!(
        menu.hit((x + w - 1) as f64, (y + 10) as f64),
        MenuHit::Inside
    );
    assert_eq!(
        menu.hit((x + 5) as f64, (y + h - 1) as f64),
        MenuHit::Inside
    );
}

#[test]
fn hit_outside_the_rect_is_outside() {
    let menu = open(pane(false, None));
    let [x, y, w, h] = menu.rect;
    assert_eq!(menu.hit((x - 1) as f64, (y + 5) as f64), MenuHit::Outside);
    assert_eq!(menu.hit((x + 5) as f64, (y - 1) as f64), MenuHit::Outside);
    assert_eq!(menu.hit((x + w) as f64, (y + 5) as f64), MenuHit::Outside);
    assert_eq!(menu.hit((x + 5) as f64, (y + h) as f64), MenuHit::Outside);
    assert_eq!(menu.hit(-3.0, -3.0), MenuHit::Outside);
}

#[test]
fn hover_highlights_an_enabled_row_and_reports_the_change() {
    let mut menu = open(pane(false, None));
    let [x, y, _, _] = menu.rect;
    let row = |i: u32| (y + 1 + i * 20 + 3) as f64;
    assert!(menu.hover((x + 5) as f64, row(1)));
    assert_eq!(menu.selected, Some(1));
    assert!(
        !menu.hover((x + 6) as f64, row(1)),
        "same row: nothing changed"
    );
    assert!(menu.hover((x + 5) as f64, row(3)));
    assert_eq!(menu.selected, Some(3));
}

#[test]
fn hover_never_highlights_a_disabled_row() {
    let mut menu = open(pane(false, None));
    let [x, y, _, _] = menu.rect;
    assert!(!menu.hover((x + 5) as f64, (y + 5) as f64)); // Copy, disabled
    assert_eq!(menu.selected, None);
}

#[test]
fn hover_off_the_menu_keeps_the_highlight() {
    let mut menu = open(pane(true, None));
    menu.selected = Some(2);
    assert!(!menu.hover(0.0, 0.0));
    assert_eq!(menu.selected, Some(2));
}

#[test]
fn down_starts_at_the_first_enabled_row() {
    let mut menu = open(pane(false, None));
    menu.move_selection(true);
    assert_eq!(menu.selected, Some(1), "Copy is disabled and skipped");
    let mut menu = open(pane(true, None));
    menu.move_selection(true);
    assert_eq!(menu.selected, Some(0));
}

#[test]
fn up_starts_at_the_last_row() {
    let mut menu = open(pane(false, None));
    menu.move_selection(false);
    assert_eq!(menu.selected, Some(menu.entries.len() - 1));
}

#[test]
fn moving_wraps_and_skips_disabled_rows() {
    let mut menu = open(pane(false, None));
    let last = menu.entries.len() - 1;
    menu.selected = Some(last);
    menu.move_selection(true);
    assert_eq!(menu.selected, Some(1), "wraps past the disabled Copy");
    menu.move_selection(false);
    assert_eq!(menu.selected, Some(last), "and back over it");
}

#[test]
fn moving_with_nothing_enabled_or_no_rows_changes_nothing() {
    let mut menu = open(pane(false, None));
    for e in &mut menu.entries {
        e.enabled = false;
    }
    menu.move_selection(true);
    menu.move_selection(false);
    assert_eq!(menu.selected, None);
    menu.entries.clear();
    menu.move_selection(true);
    menu.move_selection(false);
    assert_eq!(menu.selected, None);
}

#[test]
fn command_at_refuses_a_disabled_or_missing_row() {
    let menu = open(pane(false, None));
    assert!(menu.command_at(0).is_none(), "Copy without a selection");
    assert!(matches!(menu.command_at(1), Some(MenuCommand::Run(_))));
    assert!(menu.command_at(99).is_none());
}

#[test]
fn rows_pair_each_label_with_its_state() {
    let menu = open(pane(false, None));
    let rows = menu.rows();
    assert_eq!(rows[0], ("Copy", false));
    assert_eq!(rows[1], ("Paste", true));
    assert_eq!(rows.len(), menu.entries.len());
}

// ── menu_key ─────────────────────────────────────────────────────────────────

fn ch(s: &str) -> Key {
    Key::Character(s.into())
}

#[test]
fn named_keys_drive_the_menu_whatever_the_modifiers() {
    for chord in [false, true] {
        assert_eq!(
            menu_key(&Key::Named(NamedKey::Escape), chord),
            MenuKey::Close
        );
        assert_eq!(
            menu_key(&Key::Named(NamedKey::Enter), chord),
            MenuKey::Activate
        );
        assert_eq!(menu_key(&Key::Named(NamedKey::ArrowUp), chord), MenuKey::Up);
        assert_eq!(
            menu_key(&Key::Named(NamedKey::ArrowDown), chord),
            MenuKey::Down
        );
    }
}

#[test]
fn j_and_k_move_only_without_a_chord() {
    assert_eq!(menu_key(&ch("j"), false), MenuKey::Down);
    assert_eq!(menu_key(&ch("k"), false), MenuKey::Up);
    assert_eq!(menu_key(&ch("j"), true), MenuKey::Ignore);
    assert_eq!(menu_key(&ch("k"), true), MenuKey::Ignore);
    // Shift+J / Shift+K arrive as capitals and are not motions.
    assert_eq!(menu_key(&ch("J"), false), MenuKey::Ignore);
    assert_eq!(menu_key(&ch("K"), false), MenuKey::Ignore);
}

#[test]
fn every_other_key_is_swallowed() {
    for key in [
        ch("a"),
        ch("q"),
        ch("v"),
        ch("/"),
        Key::Named(NamedKey::Tab),
        Key::Named(NamedKey::Space),
        Key::Named(NamedKey::Backspace),
        Key::Named(NamedKey::ArrowLeft),
        Key::Named(NamedKey::ArrowRight),
        Key::Named(NamedKey::PageDown),
    ] {
        for chord in [false, true] {
            assert_eq!(menu_key(&key, chord), MenuKey::Ignore, "{key:?}");
        }
    }
}
