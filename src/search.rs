use crate::terminal::grid::Grid;
use unicode_normalization::UnicodeNormalization;

/// Scans `grid` (scrollback + live rows) for all matches of `query` (treated as a regex).
/// Returns `(abs_row, start_col, match_len)` tuples sorted by ascending `abs_row`.
/// When `case_insensitive` is true, matching ignores case.
/// Returns an empty vec when `query` is empty or not a valid regex.
///
/// Each cell is matched as one character so match columns stay cell columns:
/// a base with combining marks counts as its precomposed form when one exists
/// (`e` + U+0301 is matched as `é`), otherwise as the base alone. The query is
/// normalised to NFC so a decomposed query finds the same text.
pub fn compute_search_matches(
    grid: &Grid,
    query: &str,
    case_insensitive: bool,
) -> Vec<(usize, usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }
    let query: String = query.nfc().collect();
    let re = match regex::RegexBuilder::new(&query)
        .case_insensitive(case_insensitive)
        .build()
    {
        Ok(r) => r,
        Err(_) => return Vec::new(),
    };

    let sb_len = grid.scrollback.len();
    let mut matches = Vec::new();

    for (abs_row, line) in grid.scrollback.iter().enumerate() {
        let text: String = line.iter().map(|c| c.display_char()).collect();
        for mat in re.find_iter(&text) {
            let col = text[..mat.start()].chars().count();
            let len = mat.as_str().chars().count();
            matches.push((abs_row, col, len));
        }
    }

    for row in 0..grid.rows {
        let abs_row = sb_len + row;
        let text: String = (0..grid.cols)
            .map(|c| grid.cell(c, row).display_char())
            .collect();
        for mat in re.find_iter(&text) {
            let col = text[..mat.start()].chars().count();
            let len = mat.as_str().chars().count();
            matches.push((abs_row, col, len));
        }
    }

    matches
}

/// Computes the scroll offset needed to center `abs_row` in the viewport.
/// Returns 0 when `abs_row` is a live grid row (i.e. `abs_row >= sb_len`).
pub fn compute_scroll_offset(abs_row: usize, sb_len: usize, grid_rows: usize) -> usize {
    if abs_row >= sb_len {
        0
    } else {
        let target_row = grid_rows / 2;
        (sb_len + target_row).saturating_sub(abs_row).min(sb_len)
    }
}

/// Extracts the matched text from a grid at `(abs_row, col, len)`.
/// `abs_row < sb_len` means the match is in scrollback; otherwise it is in the live grid.
/// Combining marks are returned after their base character, as they were written.
pub fn extract_match_text(grid: &Grid, abs_row: usize, col: usize, len: usize) -> String {
    let sb_len = grid.scrollback.len();
    let mut text = String::new();
    if abs_row < sb_len {
        for cell in grid.scrollback[abs_row].iter().skip(col).take(len) {
            cell.push_text(&mut text);
        }
    } else {
        let row = abs_row - sb_len;
        for c in (col..col + len).filter(|&c| c < grid.cols) {
            grid.cell(c, row).push_text(&mut text);
        }
    }
    text
}

#[cfg(test)]
#[path = "search_test.rs"]
mod tests;
