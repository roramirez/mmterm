use super::input_targets;

#[test]
fn off_sends_only_to_the_active_pane() {
    assert_eq!(input_targets(false, 2, [1, 2, 3]), vec![2]);
}

#[test]
fn on_sends_to_every_pane_in_id_order() {
    assert_eq!(input_targets(true, 2, [3, 1, 2]), vec![1, 2, 3]);
}

#[test]
fn on_with_a_single_pane_sends_to_it() {
    assert_eq!(input_targets(true, 7, [7]), vec![7]);
}

#[test]
fn off_with_a_missing_active_pane_sends_nowhere() {
    assert!(input_targets(false, 9, [1, 2]).is_empty());
}

#[test]
fn on_with_a_missing_active_pane_still_reaches_the_rest() {
    assert_eq!(input_targets(true, 9, [2, 1]), vec![1, 2]);
}

#[test]
fn no_panes_means_no_targets() {
    assert!(input_targets(true, 0, []).is_empty());
    assert!(input_targets(false, 0, []).is_empty());
}

#[test]
fn a_repeated_id_is_written_once() {
    assert_eq!(input_targets(true, 1, [1, 1, 2]), vec![1, 2]);
    assert_eq!(input_targets(false, 1, [1, 1, 2]), vec![1]);
}
