use crate::terminal::grid::Grid;

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether `c` belongs to a word for double-click selection: the built-in
/// word characters (alphanumeric or `_`) plus every character listed in
/// `extra` (`window.word_chars`). Whitespace never joins a word, even when
/// listed, so a word cannot run across blank cells.
pub fn is_selection_word_char(c: char, extra: &str) -> bool {
    !c.is_whitespace() && (is_word(c) || extra.contains(c))
}

/// True when the viewport cell is the right (placeholder) half of a wide
/// character.
fn is_wide_cont(grid: &Grid, scroll_offset: usize, row: usize, col: usize) -> bool {
    if col >= grid.cols {
        return false;
    }
    let sb_len = grid.scrollback.len();
    let abs_row = sb_len.saturating_sub(scroll_offset) + row;
    if abs_row < sb_len {
        grid.scrollback[abs_row]
            .get(col)
            .is_some_and(|cell| cell.wide_cont)
    } else {
        let live = abs_row - sb_len;
        live < grid.rows && grid.cell(col, live).wide_cont
    }
}

fn char_at(grid: &Grid, scroll_offset: usize, row: usize, col: usize) -> char {
    grid.cell_char_at(row, col, scroll_offset).unwrap_or(' ')
}

/// Advance one step in linear viewport order, wrapping across rows.
fn step_forward(col: usize, row: usize, cols: usize, rows: usize) -> Option<(usize, usize)> {
    if col + 1 < cols {
        Some((col + 1, row))
    } else if row + 1 < rows {
        Some((0, row + 1))
    } else {
        None
    }
}

/// Retreat one step in linear viewport order, wrapping across rows.
fn step_back(col: usize, row: usize, cols: usize) -> Option<(usize, usize)> {
    if col > 0 {
        Some((col - 1, row))
    } else if row > 0 {
        Some((cols - 1, row - 1))
    } else {
        None
    }
}

/// Move cursor to the start of the next word (`w`).
/// Skips the rest of the current word, then skips whitespace.
pub fn word_forward(grid: &Grid, scroll_offset: usize, col: usize, row: usize) -> (usize, usize) {
    let cols = grid.cols;
    let rows = grid.rows;
    let mut c = col;
    let mut r = row;

    let cur_is_word = is_word(char_at(grid, scroll_offset, r, c));

    // Skip the current run (word or non-word non-space).
    while let Some((nc, nr)) = step_forward(c, r, cols, rows) {
        let next_char = char_at(grid, scroll_offset, nr, nc);
        c = nc;
        r = nr;
        if (cur_is_word && !is_word(next_char))
            || (!cur_is_word && (next_char == ' ' || is_word(next_char)))
        {
            break;
        }
    }

    // Skip whitespace.
    while char_at(grid, scroll_offset, r, c) == ' ' {
        let Some((nc, nr)) = step_forward(c, r, cols, rows) else {
            break;
        };
        c = nc;
        r = nr;
    }

    (c, r)
}

/// Move cursor to the start of the previous word (`b`).
pub fn word_backward(grid: &Grid, scroll_offset: usize, col: usize, row: usize) -> (usize, usize) {
    let cols = grid.cols;
    let mut c = col;
    let mut r = row;

    // Step back at least once.
    let Some((sc, sr)) = step_back(c, r, cols) else {
        return (c, r);
    };
    c = sc;
    r = sr;

    // Skip whitespace going backwards.
    while char_at(grid, scroll_offset, r, c) == ' ' {
        let Some((nc, nr)) = step_back(c, r, cols) else {
            break;
        };
        c = nc;
        r = nr;
    }

    // Skip word chars going backwards (or non-word non-space).
    let target_is_word = is_word(char_at(grid, scroll_offset, r, c));
    while let Some((nc, nr)) = step_back(c, r, cols) {
        let prev = char_at(grid, scroll_offset, nr, nc);
        if target_is_word != is_word(prev) || prev == ' ' {
            break;
        }
        c = nc;
        r = nr;
    }

    (c, r)
}

/// Move cursor to the end of the current or next word (`e`).
pub fn word_end(grid: &Grid, scroll_offset: usize, col: usize, row: usize) -> (usize, usize) {
    let cols = grid.cols;
    let rows = grid.rows;
    let mut c = col;
    let mut r = row;

    // If already at end of a word, move forward first.
    let at_word_end = {
        let cur = char_at(grid, scroll_offset, r, c);
        let next = step_forward(c, r, cols, rows)
            .map(|(nc, nr)| char_at(grid, scroll_offset, nr, nc))
            .unwrap_or(' ');
        is_word(cur) && !is_word(next)
    };
    if at_word_end {
        let Some((nc, nr)) = step_forward(c, r, cols, rows) else {
            return (c, r);
        };
        c = nc;
        r = nr;
    }

    // Skip whitespace.
    while char_at(grid, scroll_offset, r, c) == ' ' {
        let Some((nc, nr)) = step_forward(c, r, cols, rows) else {
            break;
        };
        c = nc;
        r = nr;
    }

    // Advance to end of word.
    loop {
        let cur_is_word = is_word(char_at(grid, scroll_offset, r, c));
        let Some((nc, nr)) = step_forward(c, r, cols, rows) else {
            break;
        };
        let next_is_word = is_word(char_at(grid, scroll_offset, nr, nc));
        if !cur_is_word || !next_is_word {
            break;
        }
        c = nc;
        r = nr;
    }

    (c, r)
}

/// Inclusive column span `[start, end]` of the word under `(col, row)` in the
/// viewport, used for double-click word selection. `extra` lists characters
/// that count as part of a word besides alphanumerics and `_` (see
/// `is_selection_word_char`). The right half of a wide character belongs to
/// its left half, so a word of wide characters is one span that covers both
/// halves of each. If the character under the cursor is not a word character,
/// returns `(col, col)`.
pub fn word_bounds(
    grid: &Grid,
    scroll_offset: usize,
    col: usize,
    row: usize,
    extra: &str,
) -> (usize, usize) {
    let in_word = |c: usize| {
        let c = if c > 0 && is_wide_cont(grid, scroll_offset, row, c) {
            c - 1
        } else {
            c
        };
        is_selection_word_char(char_at(grid, scroll_offset, row, c), extra)
    };
    if !in_word(col) {
        return (col, col);
    }
    let mut start = col;
    while start > 0 && in_word(start - 1) {
        start -= 1;
    }
    let mut end = col;
    while end + 1 < grid.cols && in_word(end + 1) {
        end += 1;
    }
    (start, end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::grid::{Color, Grid, GridColors};

    fn make_grid(text: &str) -> Grid {
        let cols = text.len().max(10);
        let mut g = Grid::with_colors(
            cols,
            5,
            GridColors {
                fg: Color::WHITE,
                bg: Color::BLACK,
                cursor: Color::WHITE,
                selection: Color::WHITE,
                palette: [Color::BLACK; 16],
            },
            100,
        );
        for c in text.chars() {
            g.write_char(c);
        }
        g
    }

    #[test]
    fn word_forward_skips_to_next_word() {
        let g = make_grid("hello world");
        let (c, r) = word_forward(&g, 0, 0, 0);
        assert_eq!(r, 0);
        assert_eq!(c, 6); // 'w' in "world"
    }

    #[test]
    fn word_bounds_spans_whole_word_from_middle() {
        let g = make_grid("hello world");
        assert_eq!(word_bounds(&g, 0, 8, 0, ""), (6, 10)); // inside "world" → whole word
    }

    #[test]
    fn word_bounds_spans_first_word_from_edge() {
        let g = make_grid("hello world");
        assert_eq!(word_bounds(&g, 0, 0, 0, ""), (0, 4)); // "hello"
        assert_eq!(word_bounds(&g, 0, 4, 0, ""), (0, 4)); // last char of "hello"
    }

    #[test]
    fn word_bounds_on_space_selects_single_cell() {
        let g = make_grid("hello world");
        assert_eq!(word_bounds(&g, 0, 5, 0, ""), (5, 5)); // the space
    }

    #[test]
    fn word_bounds_treats_underscore_as_word() {
        let g = make_grid("foo_bar baz");
        assert_eq!(word_bounds(&g, 0, 3, 0, ""), (0, 6)); // "foo_bar"
    }

    #[test]
    fn word_forward_from_space_skips_to_word() {
        let g = make_grid("hello world");
        let (c, r) = word_forward(&g, 0, 5, 0); // starting at the space
        assert_eq!(r, 0);
        assert_eq!(c, 6);
    }

    #[test]
    fn word_backward_lands_on_word_start() {
        let g = make_grid("hello world");
        let (c, r) = word_backward(&g, 0, 8, 0); // inside "world"
        assert_eq!(r, 0);
        assert_eq!(c, 6); // start of "world"
    }

    #[test]
    fn word_backward_from_start_of_word_jumps_to_prev_word() {
        let g = make_grid("hello world");
        let (c, r) = word_backward(&g, 0, 6, 0); // at 'w'
        assert_eq!(r, 0);
        assert_eq!(c, 0); // start of "hello"
    }

    #[test]
    fn word_end_finds_end_of_current_word() {
        let g = make_grid("hello world");
        let (c, r) = word_end(&g, 0, 0, 0); // at 'h'
        assert_eq!(r, 0);
        assert_eq!(c, 4); // 'o' in "hello"
    }

    #[test]
    fn word_end_from_space_finds_end_of_next_word() {
        let g = make_grid("hello world");
        let (c, r) = word_end(&g, 0, 5, 0); // at space
        assert_eq!(r, 0);
        assert_eq!(c, 10); // 'd' in "world"
    }

    #[test]
    fn word_backward_at_origin_stays_at_origin() {
        // line 104: step_back returns None at (0,0) → early return
        let g = make_grid("hello");
        let (c, r) = word_backward(&g, 0, 0, 0);
        assert_eq!((c, r), (0, 0));
    }

    #[test]
    fn word_end_at_end_of_word_advances_to_next() {
        // lines 148-152: already at word end → step forward first
        let g = make_grid("hello world");
        let (c, r) = word_end(&g, 0, 4, 0); // at 'o', end of "hello"
        assert_eq!(r, 0);
        assert_eq!(c, 10); // 'd', end of "world"
    }

    #[test]
    fn word_forward_at_last_cell_stays() {
        // line 40: step_forward returns None at last cell
        let g = make_grid("hi");
        let cols = g.cols;
        let (c, r) = word_forward(&g, 0, cols - 1, g.rows - 1);
        assert_eq!(r, g.rows - 1);
        assert_eq!(c, cols - 1);
    }

    #[test]
    fn char_at_col_out_of_bounds_returns_space() {
        // line 9: col >= grid.cols → ' '
        let g = make_grid("hi");
        assert_eq!(char_at(&g, 0, 0, g.cols + 10), ' ');
    }

    #[test]
    fn char_at_row_out_of_bounds_returns_space() {
        // line 15: row >= grid.rows → ' '
        let g = make_grid("hi");
        assert_eq!(char_at(&g, 0, g.rows + 5, 0), ' ');
    }

    #[test]
    fn word_forward_with_scroll_offset_reads_scrollback() {
        // lines 18-22: scroll_offset > 0 path in char_at
        let mut g = make_grid("hello world and more text here now ");
        // push content into scrollback by writing more lines
        for _ in 0..g.rows + 2 {
            for c in "next line     ".chars() {
                g.write_char(c);
            }
        }
        // With scroll_offset > 0 the function should not panic
        let (_, _) = word_forward(&g, 1, 0, 0);
    }

    // ── word_bounds with extra word characters (`window.word_chars`) ─────────

    const PATH_CHARS: &str = "-./~_:@";

    #[test]
    fn selection_word_char_builtin_set() {
        for c in ['a', 'Z', '7', '_', 'é', 'ñ', '日'] {
            assert!(is_selection_word_char(c, ""), "{c:?}");
        }
        for c in ['-', '.', '/', '~', ':', '@', ' ', '(', '"'] {
            assert!(!is_selection_word_char(c, ""), "{c:?}");
        }
    }

    #[test]
    fn selection_word_char_extra_set_adds_only_listed_chars() {
        assert!(is_selection_word_char('-', "-/"));
        assert!(is_selection_word_char('/', "-/"));
        assert!(!is_selection_word_char('.', "-/"));
        assert!(is_selection_word_char('a', "-/"));
    }

    #[test]
    fn selection_word_char_never_accepts_whitespace() {
        assert!(!is_selection_word_char(' ', " \t-"));
        assert!(!is_selection_word_char('\t', " \t-"));
        assert!(is_selection_word_char('-', " \t-"));
    }

    #[test]
    fn word_bounds_default_set_stops_at_punctuation() {
        let g = make_grid("ls /usr/local/bin x");
        assert_eq!(word_bounds(&g, 0, 9, 0, ""), (8, 12)); // "local"
        assert_eq!(word_bounds(&g, 0, 7, 0, ""), (7, 7)); // the '/'
    }

    #[test]
    fn word_bounds_custom_set_spans_whole_path() {
        let g = make_grid("ls /usr/local/bin x");
        // Anywhere inside the path, including on a separator.
        for col in [3, 4, 7, 9, 13, 16] {
            assert_eq!(word_bounds(&g, 0, col, 0, PATH_CHARS), (3, 16), "{col}");
        }
        assert_eq!(word_bounds(&g, 0, 0, 0, PATH_CHARS), (0, 1)); // "ls"
        assert_eq!(word_bounds(&g, 0, 2, 0, PATH_CHARS), (2, 2)); // the space
        assert_eq!(word_bounds(&g, 0, 18, 0, PATH_CHARS), (18, 18)); // "x"
    }

    #[test]
    fn word_bounds_custom_set_spans_host_and_url_fragment() {
        let g = make_grid("ssh me@host-1.example.org:22 (x)");
        assert_eq!(word_bounds(&g, 0, 10, 0, PATH_CHARS), (4, 27));
        // Characters that are not listed still end the word.
        assert_eq!(word_bounds(&g, 0, 29, 0, PATH_CHARS), (29, 29)); // '('
        assert_eq!(word_bounds(&g, 0, 30, 0, PATH_CHARS), (30, 30)); // "x"
    }

    #[test]
    fn word_bounds_only_listed_chars_join() {
        let g = make_grid("foo-bar.baz");
        assert_eq!(word_bounds(&g, 0, 1, 0, "-"), (0, 6)); // "foo-bar"
        assert_eq!(word_bounds(&g, 0, 9, 0, "-"), (8, 10)); // "baz"
        assert_eq!(word_bounds(&g, 0, 7, 0, "-"), (7, 7)); // the '.'
    }

    #[test]
    fn word_bounds_on_listed_punctuation_alone() {
        let g = make_grid("a -- b");
        assert_eq!(word_bounds(&g, 0, 2, 0, "-"), (2, 3)); // "--"
        assert_eq!(word_bounds(&g, 0, 2, 0, ""), (2, 2));
    }

    #[test]
    fn word_bounds_reaches_start_and_end_of_line() {
        // The text fills the row exactly: the word touches both edges.
        let g = make_grid("./a/b-c.rs");
        assert_eq!(g.cols, 10);
        assert_eq!(word_bounds(&g, 0, 0, 0, PATH_CHARS), (0, 9));
        assert_eq!(word_bounds(&g, 0, 9, 0, PATH_CHARS), (0, 9));
        assert_eq!(word_bounds(&g, 0, 0, 0, ""), (0, 0)); // '.'
        assert_eq!(word_bounds(&g, 0, 9, 0, ""), (8, 9)); // "rs"
    }

    #[test]
    fn word_bounds_does_not_cross_rows() {
        // "ab/cd" ends the first row, "ef" starts the second one.
        let mut g = make_grid("01234ab/cd");
        for c in "ef".chars() {
            g.write_char(c);
        }
        assert_eq!(word_bounds(&g, 0, 6, 0, PATH_CHARS), (0, 9));
        assert_eq!(word_bounds(&g, 0, 0, 1, PATH_CHARS), (0, 1));
    }

    #[test]
    fn word_bounds_whitespace_in_set_is_ignored() {
        let g = make_grid("foo bar");
        assert_eq!(word_bounds(&g, 0, 1, 0, " "), (0, 2));
        assert_eq!(word_bounds(&g, 0, 3, 0, " "), (3, 3));
    }

    #[test]
    fn word_bounds_wide_chars_form_one_word() {
        // "日本語" takes columns 0..=5 (two per character), then " x".
        let g = make_grid("日本語 x");
        assert!(g.cell(1, 0).wide_cont);
        for col in 0..=5 {
            assert_eq!(word_bounds(&g, 0, col, 0, ""), (0, 5), "{col}");
        }
        assert_eq!(word_bounds(&g, 0, 6, 0, ""), (6, 6)); // the space
        assert_eq!(word_bounds(&g, 0, 7, 0, ""), (7, 7)); // "x"
    }

    #[test]
    fn word_bounds_wide_chars_mixed_with_extra_chars() {
        // cols: a=0 /=1 日=2,3 本=4,5 .=6 t=7
        let g = make_grid("a/日本.t z");
        assert_eq!(word_bounds(&g, 0, 3, 0, PATH_CHARS), (0, 7));
        assert_eq!(word_bounds(&g, 0, 0, 0, PATH_CHARS), (0, 7));
        // Without the extra set the wide run is its own word.
        assert_eq!(word_bounds(&g, 0, 5, 0, ""), (2, 5));
        assert_eq!(word_bounds(&g, 0, 0, 0, ""), (0, 0));
    }

    #[test]
    fn word_bounds_wide_char_at_end_of_line_includes_its_right_half() {
        // Row 0 is full; row 1 holds eight digits and "語" in its last two columns.
        let mut g = make_grid("0123456789");
        assert_eq!(g.cols, 10);
        for c in "01234567語".chars() {
            g.write_char(c);
        }
        assert!(g.cell(9, 1).wide_cont);
        assert_eq!(word_bounds(&g, 0, 9, 1, ""), (0, 9));
        assert_eq!(word_bounds(&g, 0, 0, 1, ""), (0, 9));
    }

    #[test]
    fn word_bounds_in_scrollback_uses_the_scrolled_row() {
        let mut g = make_grid("a/b");
        // Push the first row into the scrollback.
        g.scroll_up(1);
        assert_eq!(g.scrollback_len(), 1);
        assert_eq!(word_bounds(&g, 1, 1, 0, PATH_CHARS), (0, 2));
        assert_eq!(word_bounds(&g, 1, 1, 0, ""), (1, 1));
        // The live row that replaced it is blank.
        assert_eq!(word_bounds(&g, 0, 1, 0, PATH_CHARS), (1, 1));
    }

    #[test]
    fn word_bounds_wide_chars_in_scrollback() {
        let mut g = make_grid("日本 x");
        g.scroll_up(1);
        for col in 0..=3 {
            assert_eq!(word_bounds(&g, 1, col, 0, ""), (0, 3), "{col}");
        }
    }

    #[test]
    fn word_motions_ignore_extra_word_chars() {
        // `w` / `b` / `e` keep their own boundaries: a path is several words.
        let g = make_grid("/usr/local");
        assert_eq!(word_forward(&g, 0, 1, 0), (4, 0)); // "usr" → '/'
        assert_eq!(word_end(&g, 0, 5, 0), (9, 0)); // end of "local"
        assert_eq!(word_backward(&g, 0, 9, 0), (5, 0)); // start of "local"
    }
}
