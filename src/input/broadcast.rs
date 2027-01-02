//! Broadcast input: which panes of a tab receive what the user types.

/// The panes that receive typed input (keys and pastes), in ascending id
/// order.
///
/// With `broadcast` off it is only the `active` pane. With it on it is every
/// pane of the tab. A pane id that is not in `panes` never appears in the
/// result, so a stale `active` yields nothing when broadcast is off.
///
/// Only input the user types goes through here. Mouse reports, focus reports,
/// alternate-scroll keys, dropped paths and answers to terminal queries belong
/// to one pane and are written to it directly.
pub fn input_targets(
    broadcast: bool,
    active: usize,
    panes: impl IntoIterator<Item = usize>,
) -> Vec<usize> {
    let mut ids: Vec<usize> = panes
        .into_iter()
        .filter(|id| broadcast || *id == active)
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

#[cfg(test)]
#[path = "broadcast_test.rs"]
mod tests;
