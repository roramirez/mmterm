/// Returns the index of the next tab, wrapping around.
/// Returns `active` unchanged when there is only one tab.
pub fn next_tab_index(active: usize, count: usize) -> usize {
    if count <= 1 {
        active
    } else {
        (active + 1) % count
    }
}

/// Returns the index of the previous tab, wrapping around.
/// Returns `active` unchanged when there is only one tab.
pub fn prev_tab_index(active: usize, count: usize) -> usize {
    if count <= 1 {
        active
    } else {
        active.checked_sub(1).unwrap_or(count - 1)
    }
}

/// Returns the new active-tab index after the tab at `active` has been
/// removed from a list of `count` tabs.
///
/// Precondition: `count >= 2` (caller must handle the single-tab case).
pub fn close_tab_index(active: usize, count: usize) -> usize {
    // After removal the list has count-1 entries. If active was the last,
    // clamp to the new last index.
    if active >= count - 1 {
        count - 2
    } else {
        active
    }
}

/// Returns the new active-tab index after the tab at `removed` has been taken
/// out of a list of `count` tabs, so that the same tab stays focused whenever
/// it still exists.
///
/// Precondition: `count >= 2` (caller must handle the single-tab case).
pub fn active_after_remove(active: usize, removed: usize, count: usize) -> usize {
    use std::cmp::Ordering;
    match removed.cmp(&active) {
        // A tab to the left went away: the focused tab shifted one slot left.
        Ordering::Less => active - 1,
        Ordering::Equal => close_tab_index(active, count),
        Ordering::Greater => active,
    }
}

/// Text typed or pasted into the tab-rename prompt: the first line only, with
/// control characters dropped.
pub fn rename_input_text(text: &str) -> String {
    text.lines()
        .next()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .collect()
}

/// Returns the new active index after swapping the active tab one step to
/// the left (`move_left`) or to the right (`!move_left`).
/// Returns `active` unchanged when the move is out of bounds.
pub fn move_tab_index(active: usize, count: usize, move_left: bool) -> usize {
    if count <= 1 {
        return active;
    }
    if move_left {
        active.saturating_sub(1)
    } else {
        (active + 1).min(count - 1)
    }
}

/// The "last used tab" index after the tab at `removed` is taken out of the
/// list: forgotten if it was that tab, shifted if it sat to its right.
pub fn last_tab_after_remove(last: Option<usize>, removed: usize) -> Option<usize> {
    use std::cmp::Ordering;
    let last = last?;
    match last.cmp(&removed) {
        Ordering::Less => Some(last),
        Ordering::Equal => None,
        Ordering::Greater => Some(last - 1),
    }
}

/// The "last used tab" index after the tabs at `a` and `b` swap places.
pub fn last_tab_after_swap(last: Option<usize>, a: usize, b: usize) -> Option<usize> {
    last.map(|l| {
        if l == a {
            b
        } else if l == b {
            a
        } else {
            l
        }
    })
}

/// Where a new tab goes: right after the active one, or first when there is
/// no tab yet.
pub fn new_tab_index(active: usize, count: usize) -> usize {
    if count == 0 {
        0
    } else {
        (active + 1).min(count)
    }
}

/// Returns the next active pane id by cycling through `leaves` after `active`.
/// Returns `active` unchanged when `active` is not in `leaves`.
pub fn next_pane_in_layout(leaves: &[usize], active: usize) -> usize {
    if let Some(pos) = leaves.iter().position(|&id| id == active) {
        leaves[(pos + 1) % leaves.len()]
    } else {
        active
    }
}

/// The programs other than the shell running in the panes a close or quit
/// would take down, as shown in the confirmation dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningPrograms {
    /// How many of the affected panes have a program in the foreground.
    pub count: usize,
    /// Name of the first one whose name is known.
    pub name: Option<String>,
}

impl RunningPrograms {
    /// Summarize the foreground programs of the affected panes: one item per
    /// busy pane, `None` for a program whose name is unknown. `None` when no
    /// pane is busy.
    pub fn from_panes(programs: impl IntoIterator<Item = Option<String>>) -> Option<Self> {
        let mut count = 0;
        let mut name = None;
        for program in programs {
            count += 1;
            if name.is_none() {
                name = program;
            }
        }
        (count > 0).then_some(Self { count, name })
    }

    /// The dialog line saying what is still running.
    pub fn describe(&self) -> String {
        let others = self.count.saturating_sub(1);
        match (&self.name, others) {
            (Some(name), 0) => format!("{name} is still running."),
            (Some(name), 1) => format!("{name} and 1 other program are still running."),
            (Some(name), n) => format!("{name} and {n} other programs are still running."),
            (None, 0) => "A program is still running.".to_string(),
            (None, _) => format!("{} programs are still running.", self.count),
        }
    }
}

/// Returns `true` when quitting requires user confirmation.
/// Confirmation is needed whenever more than one tab or pane is open, or a
/// program other than the shell is running in some pane (`busy`).
pub fn needs_quit_confirm(tab_count: usize, total_pane_count: usize, busy: bool) -> bool {
    tab_count > 1 || total_pane_count > 1 || busy
}

/// What closing the active tab should do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseTabDecision {
    /// It is the only tab: closing it quits the app, so go through the quit flow.
    Quit,
    /// The tab holds several panes, or a program is running in it: ask first.
    Confirm,
    /// A single-pane tab among several, idle at its shell: close it right away.
    Close,
}

/// Decides how to close the active tab, given the number of open tabs, the
/// number of panes in the active one and whether a program other than the
/// shell is running in any of them (`busy`).
pub fn close_tab_decision(tab_count: usize, pane_count: usize, busy: bool) -> CloseTabDecision {
    if tab_count == 1 {
        CloseTabDecision::Quit
    } else if pane_count > 1 || busy {
        CloseTabDecision::Confirm
    } else {
        CloseTabDecision::Close
    }
}

/// What closing the active pane should do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClosePaneDecision {
    /// It is the only pane of the only tab: closing it quits the app, so go
    /// through the quit flow.
    Quit,
    /// A program is running in the pane: ask first.
    Confirm,
    /// The pane is idle at its shell: close it right away.
    Close,
}

/// Decides how to close the active pane, given the number of open tabs, the
/// number of panes in the active one and whether a program other than the
/// shell is running in the pane (`busy`).
pub fn close_pane_decision(tab_count: usize, pane_count: usize, busy: bool) -> ClosePaneDecision {
    if tab_count == 1 && pane_count <= 1 {
        ClosePaneDecision::Quit
    } else if busy {
        ClosePaneDecision::Confirm
    } else {
        ClosePaneDecision::Close
    }
}

/// Widest a tab's name may be drawn, in terminal columns. Longer names are cut
/// with an ellipsis so one long title cannot push the other tabs off the bar.
pub const MAX_TAB_NAME_COLS: usize = 24;

/// Number of terminal columns `s` takes when drawn: wide characters (CJK,
/// emoji) count two, zero-width ones none.
pub fn display_cols(s: &str) -> usize {
    use unicode_width::UnicodeWidthChar;
    s.chars().map(|c| c.width().unwrap_or(1)).sum()
}

/// Cuts `s` to at most `max_cols` columns, keeping its start and ending in `…`
/// when something was dropped.
pub fn truncate_end(s: &str, max_cols: usize) -> String {
    use unicode_width::UnicodeWidthChar;
    if display_cols(s) <= max_cols {
        return s.to_string();
    }
    let mut out = String::new();
    let mut cols = 0;
    for c in s.chars() {
        let w = c.width().unwrap_or(1);
        // Leave one column for the ellipsis.
        if cols + w + 1 > max_cols {
            break;
        }
        out.push(c);
        cols += w;
    }
    out.push('…');
    out
}

/// Cuts `s` to at most `max_cols` columns, keeping its end and starting with
/// `…` when something was dropped. Used while typing, so the cursor stays in view.
pub fn truncate_start(s: &str, max_cols: usize) -> String {
    use unicode_width::UnicodeWidthChar;
    if display_cols(s) <= max_cols {
        return s.to_string();
    }
    let mut kept: Vec<char> = Vec::new();
    let mut cols = 0;
    for c in s.chars().rev() {
        let w = c.width().unwrap_or(1);
        if cols + w + 1 > max_cols {
            break;
        }
        kept.push(c);
        cols += w;
    }
    std::iter::once('…').chain(kept.into_iter().rev()).collect()
}

/// Short name for a tab from its working directory: the last folder of the
/// path, `~` for the home directory and `/` for the root. `None` when the
/// path is empty.
pub fn cwd_tab_name(cwd: &str, home: &str) -> Option<String> {
    let trimmed = cwd.trim_end_matches('/');
    if trimmed.is_empty() {
        return cwd.starts_with('/').then(|| "/".to_string());
    }
    if !home.is_empty() && trimmed == home.trim_end_matches('/') {
        return Some("~".to_string());
    }
    trimmed.rsplit('/').next().map(str::to_string)
}

/// The marker drawn on a tab that is not in front, for something that
/// happened in it since it was last looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TabMark {
    #[default]
    None,
    /// The tab produced output.
    Activity,
    /// A command finished with a non-zero exit code (needs shell integration).
    Failed,
    /// The terminal bell rang.
    Bell,
}

/// One tab as the tab bar draws it: label, whether it is the active tab, and
/// its marker.
pub type TabTitle = (String, bool, TabMark);

/// Picks the marker for a tab. The active tab never has one — what it would
/// report is already on screen. Otherwise the most specific event wins: a
/// bell asks for attention, a failed command says more than plain output.
pub fn tab_mark(is_active: bool, bell: bool, failed: bool, activity: bool) -> TabMark {
    if is_active {
        TabMark::None
    } else if bell {
        TabMark::Bell
    } else if failed {
        TabMark::Failed
    } else if activity {
        TabMark::Activity
    } else {
        TabMark::None
    }
}

/// Builds the display label for a tab entry in the tab bar.
///
/// `rename_buf` — `Some(buf)` when the tab is being renamed (overrides all other names).
/// `osc_title`  — OSC 0/2 title set by the running process (pre-filtered: no `/` or `~` prefix),
///                or the working directory's folder name when there is none.
/// `name`       — user-assigned tab name.
/// A named tab reads `" {index+1}: {name} "`, so the position used by the
/// `Alt+N` / `Cmd+N` shortcuts is always on screen; without a name it is just
/// `" {index+1} "`. Names longer than `MAX_TAB_NAME_COLS` are shortened with
/// an ellipsis.
pub fn tab_label(
    index: usize,
    name: Option<&str>,
    osc_title: Option<&str>,
    is_active: bool,
    rename_buf: Option<&str>,
) -> String {
    if is_active && let Some(buf) = rename_buf {
        return format!(" {}| ", truncate_start(buf, MAX_TAB_NAME_COLS));
    }
    name.or(osc_title)
        .map(|n| format!(" {}: {} ", index + 1, truncate_end(n, MAX_TAB_NAME_COLS)))
        .unwrap_or_else(|| format!(" {} ", index + 1))
}

/// The part of a `tab_label` the sidebar shows next to the tab's number: the
/// name without the `"N: "` prefix, nothing for a tab that only has a number,
/// and the label as it is (trimmed) when it is not a numbered one — the
/// rename prompt.
pub fn side_tab_name(index: usize, label: &str) -> &str {
    let label = label.trim();
    let number = (index + 1).to_string();
    match label.strip_prefix(number.as_str()) {
        Some("") => "",
        Some(rest) => rest.strip_prefix(": ").unwrap_or(label),
        None => label,
    }
}

/// Splits a tab's label (see `tab_label`) after its number, so the two can be
/// drawn in different colors: `" 2: name "` is `(" 2:", " name ")`. A label
/// that is only the number is all head; one that does not start with it (the
/// rename prompt) is all tail.
pub fn split_tab_label(index: usize, label: &str) -> (&str, &str) {
    let number = (index + 1).to_string();
    let lead = label.len() - label.trim_start().len();
    let head_len = match label[lead..].strip_prefix(number.as_str()) {
        Some(rest) if rest.starts_with(": ") => lead + number.len() + 1,
        Some(rest) if rest.trim().is_empty() => label.len(),
        _ => 0,
    };
    label.split_at(head_len)
}

/// The tab the pointer is over, for the hover highlight: `hit` is what the
/// tab bar has under the pointer, `over_bar` whether the pointer is on it.
pub fn hovered_tab(over_bar: bool, hit: TabBarHit) -> Option<usize> {
    match (over_bar, hit) {
        (true, TabBarHit::Tab(i)) => Some(i),
        _ => None,
    }
}

/// Returns `true` when the cursor should be drawn in this pane.
/// The cursor is only visible in Insert mode, on the live view (not scrolled),
/// during the blink-on phase.
pub fn should_show_cursor(
    is_active: bool,
    in_insert_mode: bool,
    blink_visible: bool,
    scroll_offset: usize,
) -> bool {
    is_active && in_insert_mode && blink_visible && scroll_offset == 0
}

/// Where the tabs are drawn: a bar along the top of the window, or a sidebar
/// on its left with one tab per row.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TabPosition {
    #[default]
    Top,
    Left,
}

/// Reads the `window.tab_position` config value. Anything unknown falls back
/// to the top bar.
pub fn tab_position_from_str(s: &str) -> TabPosition {
    match s {
        "left" => TabPosition::Left,
        _ => TabPosition::Top,
    }
}

/// Whether the pointer at `(x, y)` is over the tabs: the strip `bar` pixels
/// deep along the top edge, or along the left edge down to `content_bottom`
/// (where the status bar starts).
pub fn over_tab_bar(position: TabPosition, bar: u32, content_bottom: u32, x: f64, y: f64) -> bool {
    if x < 0.0 || y < 0.0 {
        return false;
    }
    match position {
        TabPosition::Top => y < bar as f64,
        TabPosition::Left => x < bar as f64 && y < content_bottom as f64,
    }
}

/// Where the tab bar drew its tabs and overflow chevrons last frame, as pixel
/// spans `[a, b)` along the bar: x for the top bar, y for the sidebar. Filled
/// by the renderer, read by the app to resolve mouse clicks.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TabBarLayout {
    /// `(tab index, start, end)` for every tab that was drawn.
    pub tabs: Vec<(usize, u32, u32)>,
    pub left_chevron: Option<(u32, u32)>,
    pub right_chevron: Option<(u32, u32)>,
}

/// What lies under a position along the tab bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabBarHit {
    Tab(usize),
    /// The `‹` chevron: tabs are hidden to the left.
    ScrollLeft,
    /// The `›` chevron: tabs are hidden to the right.
    ScrollRight,
    Empty,
}

impl TabBarLayout {
    pub fn hit(&self, x: u32) -> TabBarHit {
        let inside = |span: &(u32, u32)| x >= span.0 && x < span.1;
        if self.left_chevron.as_ref().is_some_and(inside) {
            return TabBarHit::ScrollLeft;
        }
        if self.right_chevron.as_ref().is_some_and(inside) {
            return TabBarHit::ScrollRight;
        }
        self.tabs
            .iter()
            .find(|(_, x0, x1)| x >= *x0 && x < *x1)
            .map_or(TabBarHit::Empty, |(i, _, _)| TabBarHit::Tab(*i))
    }
}

/// Mouse button pressed on the tab bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabBarButton {
    Left,
    Middle,
    Other,
}

/// What a press on the tab bar does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabBarCommand {
    Select(usize),
    Rename(usize),
    Close(usize),
    New,
    Prev,
    Next,
}

/// Maps a press on the tab bar to a command. `clicks` is the running click
/// count for the left button (1 = single, 2 = double).
///
/// - left click on a tab selects it; a double click renames it
/// - middle click on a tab closes it
/// - left click on a chevron steps to the previous / next tab
/// - double click on the empty part of the bar opens a new tab
pub fn tab_bar_click(hit: TabBarHit, button: TabBarButton, clicks: u8) -> Option<TabBarCommand> {
    match (button, hit) {
        (TabBarButton::Left, TabBarHit::Tab(i)) if clicks == 2 => Some(TabBarCommand::Rename(i)),
        (TabBarButton::Left, TabBarHit::Tab(i)) => Some(TabBarCommand::Select(i)),
        (TabBarButton::Middle, TabBarHit::Tab(i)) => Some(TabBarCommand::Close(i)),
        (TabBarButton::Left, TabBarHit::ScrollLeft) => Some(TabBarCommand::Prev),
        (TabBarButton::Left, TabBarHit::ScrollRight) => Some(TabBarCommand::Next),
        (TabBarButton::Left, TabBarHit::Empty) if clicks == 2 => Some(TabBarCommand::New),
        _ => None,
    }
}

/// Shortest time between two tab switches made with the wheel over the tab
/// bar, so one trackpad swipe does not race through every tab.
pub const TAB_WHEEL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(120);

/// Whether a wheel step over the tab bar may switch tabs now, given when the
/// last switch happened.
pub fn tab_wheel_ready(last: Option<std::time::Instant>, now: std::time::Instant) -> bool {
    last.is_none_or(|t| now.duration_since(t) >= TAB_WHEEL_INTERVAL)
}

/// The contiguous range of tabs to draw when the strip is scrolled, plus
/// whether overflow chevrons are needed on each side.
pub struct TabWindow {
    /// Index of the first visible tab.
    pub first: usize,
    /// Index of the last visible tab (inclusive).
    pub last: usize,
    /// Whether tabs are hidden to the left (draw a `‹` chevron).
    pub left_chevron: bool,
    /// Whether tabs are hidden to the right (draw a `›` chevron).
    pub right_chevron: bool,
}

/// Computes which contiguous range of tabs is visible so that the active tab is
/// always shown, scrolling at whole-tab granularity.
///
/// `widths` is each tab's pixel width, `avail` the available pixel width for the
/// strip, and `chevron_w` the width reserved for an overflow chevron on a side
/// that has hidden tabs. The returned range always contains `active`.
pub fn visible_tab_window(widths: &[u32], active: usize, avail: u32, chevron_w: u32) -> TabWindow {
    let n = widths.len();
    if n == 0 {
        return TabWindow {
            first: 0,
            last: 0,
            left_chevron: false,
            right_chevron: false,
        };
    }
    let active = active.min(n - 1);
    let total: u32 = widths.iter().sum();
    if total <= avail {
        return TabWindow {
            first: 0,
            last: n - 1,
            left_chevron: false,
            right_chevron: false,
        };
    }

    // Overflow: anchor on the active tab and grow the window outward (left then
    // right) while it keeps fitting, reserving chevron space on whichever side
    // still has hidden tabs.
    let used = |first: usize, last: usize| -> u32 {
        let w: u32 = widths[first..=last].iter().sum();
        let lc = if first > 0 { chevron_w } else { 0 };
        let rc = if last < n - 1 { chevron_w } else { 0 };
        w + lc + rc
    };

    let mut first = active;
    let mut last = active;
    loop {
        let mut grew = false;
        if first > 0 && used(first - 1, last) <= avail {
            first -= 1;
            grew = true;
        }
        if last < n - 1 && used(first, last + 1) <= avail {
            last += 1;
            grew = true;
        }
        if !grew {
            break;
        }
    }

    TabWindow {
        first,
        last,
        left_chevron: first > 0,
        right_chevron: last < n - 1,
    }
}

#[cfg(test)]
#[path = "tabs_test.rs"]
mod tests;
