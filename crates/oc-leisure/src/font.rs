//! Letters of three by five dots, for the signs and the cabinet's screen.

/// Five rows from the top, the left dot in bit 2. Unknown signs are empty.
pub fn glyph(c: char) -> [u8; 5] {
    match c.to_ascii_uppercase() {
        'A' => [2, 5, 7, 5, 5],
        'B' => [6, 5, 6, 5, 6],
        'C' => [3, 4, 4, 4, 3],
        'D' => [6, 5, 5, 5, 6],
        'E' => [7, 4, 6, 4, 7],
        'F' => [7, 4, 6, 4, 4],
        'G' => [3, 4, 5, 5, 3],
        'H' => [5, 5, 7, 5, 5],
        'I' => [7, 2, 2, 2, 7],
        'J' => [1, 1, 1, 5, 2],
        'K' => [5, 5, 6, 5, 5],
        'L' => [4, 4, 4, 4, 7],
        'M' => [5, 7, 7, 5, 5],
        'N' => [6, 5, 5, 5, 5],
        'O' => [2, 5, 5, 5, 2],
        'P' => [6, 5, 6, 4, 4],
        'Q' => [2, 5, 5, 7, 3],
        'R' => [6, 5, 6, 5, 5],
        'S' => [3, 4, 2, 1, 6],
        'T' => [7, 2, 2, 2, 2],
        'U' => [5, 5, 5, 5, 7],
        'V' => [5, 5, 5, 5, 2],
        'W' => [5, 5, 7, 7, 5],
        'X' => [5, 5, 2, 5, 5],
        'Y' => [5, 5, 2, 2, 2],
        'Z' => [7, 1, 2, 4, 7],
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [6, 1, 2, 4, 7],
        '3' => [6, 1, 2, 1, 6],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 6, 1, 6],
        '6' => [3, 4, 7, 5, 7],
        '7' => [7, 1, 2, 2, 2],
        '8' => [7, 5, 7, 5, 7],
        '9' => [7, 5, 7, 1, 6],
        '.' => [0, 0, 0, 0, 2],
        '-' => [0, 0, 7, 0, 0],
        ':' => [0, 2, 0, 2, 0],
        '!' => [2, 2, 2, 0, 2],
        '\'' => [2, 2, 0, 0, 0],
        _ => [0; 5],
    }
}

/// The width of a text in dots.
pub fn width(text: &str) -> usize {
    (text.chars().count() * 4).saturating_sub(1)
}

/// The runs of dots in a text: column, row and length.
pub fn runs(text: &str) -> Vec<(usize, usize, usize)> {
    let mut out = Vec::new();
    for (i, c) in text.chars().enumerate() {
        for (row, bits) in glyph(c).into_iter().enumerate() {
            let on = |k: usize| k < 3 && bits >> (2 - k) & 1 == 1;
            let mut k = 0;
            while k < 3 {
                let from = k;
                while on(k) {
                    k += 1;
                }
                if k > from {
                    out.push((i * 4 + from, row, k - from));
                }
                k += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_cover_every_dot_once() {
        let text = "GOLF 12";
        let dots: u32 = text.chars().flat_map(glyph).map(|b| b.count_ones()).sum();
        assert_eq!(runs(text).iter().map(|r| r.2 as u32).sum::<u32>(), dots);
        assert_eq!(width(text), 27);
        assert!(runs("L").contains(&(0, 4, 3)) && runs("H").contains(&(2, 0, 1)));
    }
}
