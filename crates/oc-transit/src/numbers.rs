//! The line number on a bus, as small lit squares.

const DIGITS: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b010, 0b010, 0b010],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
];

/// The number's strokes as (middle x to the reader's right, middle y, width), one row high. The whole is centred on nothing, and
/// `size` is the side of one square.
pub fn strokes(number: u16, size: f32) -> Vec<[f32; 3]> {
    let text: Vec<usize> = number.to_string().bytes().map(|b| usize::from(b - b'0')).collect();
    let wide = text.len() as f32 * 4.0 - 1.0;
    let mut out = vec![];
    for (n, digit) in text.iter().enumerate() {
        for (row, bits) in DIGITS[*digit].iter().enumerate() {
            let mut x = 0;
            while x < 3 {
                let long = (x..3).take_while(|c| bits & (4 >> c) != 0).count();
                if long > 0 {
                    out.push([
                        (n as f32 * 4.0 + x as f32 + long as f32 / 2.0 - wide / 2.0) * size,
                        (2.0 - row as f32) * size,
                        long as f32 * size,
                    ]);
                }
                x += long.max(1);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_centred_and_cheap() {
        let ten = strokes(10, 1.0);
        // The one: three single squares, one pair, one bar. The nought: two bars and three pairs of squares.
        assert_eq!(ten.len(), 5 + 8);
        let (low, high) = ten.iter().fold((0f32, 0f32), |(a, b), s| (a.min(s[0] - s[2] / 2.0), b.max(s[0] + s[2] / 2.0)));
        assert_eq!((low, high), (-3.5, 3.5));
        assert!(strokes(30, 0.1).iter().all(|s| s[1].abs() < 0.21));
    }
}
