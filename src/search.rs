use crate::terminal::grid::Grid;

/// How the scrollback search treats letter case. Cycled with Alt+C.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchCase {
    /// Ignore case unless the query contains an uppercase letter (the default).
    #[default]
    Smart,
    /// Always match case exactly.
    Sensitive,
    /// Always ignore case.
    Insensitive,
}

impl SearchCase {
    /// The mode Alt+C switches to: smart → sensitive → insensitive → smart.
    pub fn next(self) -> Self {
        match self {
            SearchCase::Smart => SearchCase::Sensitive,
            SearchCase::Sensitive => SearchCase::Insensitive,
            SearchCase::Insensitive => SearchCase::Smart,
        }
    }

    /// Whether `query` is matched ignoring case in this mode.
    pub fn ignores_case(self, query: &str) -> bool {
        match self {
            SearchCase::Smart => !query_has_uppercase(query),
            SearchCase::Sensitive => false,
            SearchCase::Insensitive => true,
        }
    }

    /// Status bar marker for the mode; empty for the default.
    pub fn indicator(self) -> &'static str {
        match self {
            SearchCase::Smart => "",
            SearchCase::Sensitive => "[Aa]",
            SearchCase::Insensitive => "[i]",
        }
    }
}

/// Whether the regex `query` contains an uppercase letter as literal text
/// (including inside a character class such as `[A-Z]`).
///
/// Letters that are regex syntax do not count: escapes (`\W`, `\S`, `\D`,
/// `\B`, `\A`, `\pL`, `\p{Greek}`, `\x41`, `\u0041`…), inline flags
/// (`(?U)`) and group names (`(?P<Name>…)`).
pub fn query_has_uppercase(query: &str) -> bool {
    let mut chars = query.chars().peekable();
    let mut class_depth = 0usize;
    while let Some(c) = chars.next() {
        match c {
            '\\' => skip_escape(&mut chars),
            '[' => class_depth += 1,
            ']' => class_depth = class_depth.saturating_sub(1),
            '(' if class_depth == 0 && chars.peek() == Some(&'?') => skip_group_header(&mut chars),
            _ if c.is_uppercase() => return true,
            _ => {}
        }
    }
    false
}

type QueryChars<'a> = std::iter::Peekable<std::str::Chars<'a>>;

/// Consumes the rest of an escape; `chars` is positioned just after the `\`.
fn skip_escape(chars: &mut QueryChars) {
    let hex_len = match chars.next() {
        // Unicode class: `\pL` or `\p{Name}`.
        Some('p' | 'P') => {
            if chars.peek() == Some(&'{') {
                skip_through(chars, '}');
            } else {
                chars.next();
            }
            return;
        }
        // Code point: `\x41`, `\u0041`, `\U00000041` or the `{…}` forms.
        Some('x') => 2,
        Some('u') => 4,
        Some('U') => 8,
        // Class, assertion or escaped punctuation: the one char was enough.
        _ => return,
    };
    if chars.peek() == Some(&'{') {
        skip_through(chars, '}');
        return;
    }
    for _ in 0..hex_len {
        if chars.next_if(char::is_ascii_hexdigit).is_none() {
            break;
        }
    }
}

/// Consumes flags or a group name; `chars` is positioned at the `?` of `(?`.
fn skip_group_header(chars: &mut QueryChars) {
    chars.next();
    chars.next_if_eq(&'P');
    if chars.peek() == Some(&'<') {
        skip_through(chars, '>');
        return;
    }
    while chars
        .next_if(|c| c.is_ascii_alphabetic() || *c == '-')
        .is_some()
    {}
}

fn skip_through(chars: &mut QueryChars, end: char) {
    for c in chars.by_ref() {
        if c == end {
            break;
        }
    }
}

/// Scans `grid` (scrollback + live rows) for all matches of `query` (treated as a regex).
/// Returns `(abs_row, start_col, match_len)` tuples sorted by ascending `abs_row`.
/// `case` decides whether matching ignores case (see [`SearchCase`]).
/// Returns an empty vec when `query` is empty or not a valid regex.
pub fn compute_search_matches(
    grid: &Grid,
    query: &str,
    case: SearchCase,
) -> Vec<(usize, usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }
    let re = match regex::RegexBuilder::new(query)
        .case_insensitive(case.ignores_case(query))
        .build()
    {
        Ok(r) => r,
        Err(_) => return Vec::new(),
    };

    let sb_len = grid.scrollback.len();
    let mut matches = Vec::new();

    for (abs_row, line) in grid.scrollback.iter().enumerate() {
        let text: String = line.iter().map(|c| c.c).collect();
        for mat in re.find_iter(&text) {
            let col = text[..mat.start()].chars().count();
            let len = mat.as_str().chars().count();
            matches.push((abs_row, col, len));
        }
    }

    for row in 0..grid.rows {
        let abs_row = sb_len + row;
        let text: String = (0..grid.cols).map(|c| grid.cell(c, row).c).collect();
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
pub fn extract_match_text(grid: &Grid, abs_row: usize, col: usize, len: usize) -> String {
    let sb_len = grid.scrollback.len();
    if abs_row < sb_len {
        grid.scrollback[abs_row]
            .iter()
            .skip(col)
            .take(len)
            .map(|c| c.c)
            .collect()
    } else {
        let row = abs_row - sb_len;
        (col..col + len)
            .filter(|&c| c < grid.cols)
            .map(|c| grid.cell(c, row).c)
            .collect()
    }
}

#[cfg(test)]
#[path = "search_test.rs"]
mod tests;
