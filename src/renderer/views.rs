use std::sync::RwLockReadGuard;

use crate::app_state::AppState;
use crate::input::InputMode;
use crate::renderer::PaneView;
use crate::terminal::grid::Grid;
use crate::ui::tabs;

#[cfg(test)]
#[path = "views_test.rs"]
mod tests;

fn search_args(
    is_active: bool,
    has_search: bool,
    matches: &[(usize, usize, usize)],
    current: usize,
) -> (&[(usize, usize, usize)], Option<usize>) {
    if is_active && has_search {
        (matches, Some(current))
    } else {
        (&[], None)
    }
}

/// Acquire read guards for all panes in the active tab.
/// Only used in tests; in production, callers clone Arcs first so guards are
/// independent of the AppState borrow.
#[cfg(test)]
pub(crate) fn acquire_grid_guards(state: &AppState) -> Vec<(usize, RwLockReadGuard<'_, Grid>)> {
    if state.tabs.is_empty() {
        return vec![];
    }
    let tab = &state.tabs[state.active_tab];
    tab.panes
        .iter()
        .filter_map(|(id, e)| e.pane.grid_read().map(|g| (*id, g)))
        .collect()
}

pub fn collect_pane_views<'a>(
    state: &'a AppState,
    guards: &'a [(usize, RwLockReadGuard<'a, Grid>)],
    w: u32,
    h: u32,
    tab_h: u32,
    status_h: u32,
) -> Vec<PaneView<'a>> {
    if state.tabs.is_empty() {
        return vec![];
    }
    let tab = &state.tabs[state.active_tab];
    let active_id = tab.active;
    let has_search = !state.search_matches.is_empty();
    let search_matches = &state.search_matches;
    let search_current_val = state.search_current;
    let insert_mode = matches!(state.mode(), InputMode::Insert);

    let guard_for = |id: usize| -> Option<&'a Grid> {
        guards.iter().find(|(gid, _)| *gid == id).map(|(_, g)| &**g)
    };

    if tab.zoomed {
        let Some(entry) = tab.panes.get(&active_id) else {
            return vec![];
        };
        let Some(grid) = guard_for(active_id) else {
            return vec![];
        };
        let show_cursor = tabs::should_show_cursor(
            true,
            insert_mode,
            state.cursor_blink,
            entry.pane.scroll_offset,
        );
        let (sm, sc) = search_args(true, has_search, search_matches, search_current_val);
        vec![PaneView {
            grid,
            rect: [
                tab.layout.left,
                tab_h,
                w.saturating_sub(tab.layout.left),
                h.saturating_sub(tab_h + status_h),
            ],
            scroll_offset: entry.pane.scroll_offset,
            is_active: true,
            show_cursor,
            blink_visible: state.cursor_blink,
            text_blink_visible: state.text_blink_shown,
            search_matches: sm,
            search_current: sc,
            hovered_url: state.hovered_url.as_deref(),
            cursor_shape: grid.cursor_shape,
            metrics: &entry.metrics,
        }]
    } else {
        let rects = tab.layout.rects_scaled(tab_h, status_h);
        rects
            .iter()
            .filter_map(|(id, rect)| {
                let entry = tab.panes.get(id)?;
                let grid = guard_for(*id)?;
                let is_active = *id == active_id;
                let show_cursor = tabs::should_show_cursor(
                    is_active,
                    insert_mode,
                    state.cursor_blink,
                    entry.pane.scroll_offset,
                );
                let (sm, sc) =
                    search_args(is_active, has_search, search_matches, search_current_val);
                Some(PaneView {
                    grid,
                    rect: *rect,
                    scroll_offset: entry.pane.scroll_offset,
                    is_active,
                    show_cursor,
                    blink_visible: state.cursor_blink,
                    text_blink_visible: state.text_blink_shown,
                    search_matches: sm,
                    search_current: sc,
                    hovered_url: state.hovered_url.as_deref(),
                    cursor_shape: grid.cursor_shape,
                    metrics: &entry.metrics,
                })
            })
            .collect()
    }
}

/// True when a pane on screen shows at least one blinking cell — the only
/// case in which the blink timer has to run.
pub fn any_text_blink(views: &[PaneView]) -> bool {
    views
        .iter()
        .any(|v| v.grid.has_visible_blink(v.scroll_offset))
}

pub fn build_tab_titles(state: &AppState) -> Vec<tabs::TabTitle> {
    let home = dirs_next::home_dir()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    state
        .tabs
        .iter()
        .enumerate()
        .map(|(i, tab)| {
            let is_active = i == state.active_tab;
            let osc_title = tab
                .panes
                .get(&tab.active)
                .and_then(|e| e.pane.grid_read().and_then(|g| g.osc_title.clone()))
                .filter(|t| !t.starts_with('/') && !t.starts_with('~'));
            // Without a name or a process title, fall back to the folder the
            // shell is in: the directory it reported (OSC 7), else the one the
            // OS reports for the shell process.
            let title = osc_title.or_else(|| {
                if tab.name.is_some() {
                    return None;
                }
                let entry = tab.panes.get(&tab.active)?;
                let cwd = entry
                    .pane
                    .grid_read()
                    .and_then(|g| g.cwd.clone())
                    .or_else(|| entry.pty.cwd().map(|p| p.to_string_lossy().into_owned()))?;
                tabs::cwd_tab_name(&cwd, &home)
            });
            let rename_buf = if is_active {
                if let InputMode::RenameTab { buf } = state.mode() {
                    Some(buf.as_str())
                } else {
                    None
                }
            } else {
                None
            };
            let label = tabs::tab_label(
                i,
                tab.name.as_deref(),
                title.as_deref(),
                is_active,
                rename_buf,
            );
            let mark = tabs::tab_mark(is_active, tab.has_bell, tab.has_failed, tab.has_activity);
            (label, is_active, mark)
        })
        .collect()
}
