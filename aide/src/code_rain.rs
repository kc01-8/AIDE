//! Falling code, which the Matrix style fills its graphs with. The letters are drawn here, as a font with
//! such signs is not on every computer.

/// Five wide and seven high, a row per number with the leftmost dot as the highest bit.
const LETTERS: [[u8; 7]; 24] = [
    [0b11111, 0b00001, 0b00101, 0b00110, 0b00100, 0b01000, 0b10000],
    [0b00010, 0b00100, 0b01100, 0b10100, 0b00100, 0b00100, 0b00100],
    [0b00100, 0b11111, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000],
    [0b00010, 0b11111, 0b00010, 0b00110, 0b01010, 0b10010, 0b00110],
    [0b01000, 0b11111, 0b01001, 0b01001, 0b01001, 0b10001, 0b10011],
    [0b00100, 0b11111, 0b00100, 0b11111, 0b00100, 0b00100, 0b00100],
    [0b01111, 0b01001, 0b10001, 0b00001, 0b00010, 0b00100, 0b11000],
    [0b01000, 0b01111, 0b10010, 0b00010, 0b00010, 0b00100, 0b01000],
    [0b01010, 0b11111, 0b01010, 0b01010, 0b00010, 0b00100, 0b01000],
    [0b11000, 0b00001, 0b11001, 0b00001, 0b00010, 0b00100, 0b11000],
    [0b11111, 0b00001, 0b00010, 0b00100, 0b01010, 0b10001, 0b00000],
    [0b01000, 0b11111, 0b01001, 0b01010, 0b01000, 0b01000, 0b00111],
    [0b10001, 0b10001, 0b01001, 0b00001, 0b00010, 0b00100, 0b11000],
    [0b10101, 0b10101, 0b10101, 0b00001, 0b00010, 0b00100, 0b01000],
    [0b01110, 0b00000, 0b11111, 0b00100, 0b00100, 0b01000, 0b10000],
    [0b00100, 0b00100, 0b11111, 0b00100, 0b10101, 0b10101, 0b00100],
    [0b11111, 0b00001, 0b00001, 0b01010, 0b00100, 0b00010, 0b00001],
    [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
    [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
    [0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110],
    [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
    [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
    [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
    [0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000],
];

/// The room a letter takes, with the gap to the next.
pub const CELL: (f32, f32) = (7.0, 9.0);

fn mixed(a: i32, b: i32) -> u32 {
    let mut n = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA6B);
    n ^= n >> 15;
    n = n.wrapping_mul(0x2C1B_3C6D);
    n ^ (n >> 13)
}

/// The dots of the letter in a cell, as runs: column, row and length.
pub fn dots(column: i32, row: i32, step: i32) -> impl Iterator<Item = (u8, u8, u8)> {
    // Now and then a letter changes where it is.
    let turn = (step + (mixed(row, column) % 7) as i32) / 7;
    let letter = LETTERS[mixed(column * 31 + turn, row) as usize % LETTERS.len()];
    (0..7u8).flat_map(move |y| {
        let bits = letter[y as usize];
        let lit = move |x: u8| x < 5 && bits & (0b10000 >> x) != 0;
        (0..5u8).filter(move |&x| lit(x) && (x == 0 || !lit(x - 1))).map(move |x| (x, y, (x..5).take_while(|&x| lit(x)).count() as u8))
    })
}

/// How bright a cell is, from 0 to 1. Exactly 1 for the letter that leads its stream downwards.
pub fn light(column: i32, row: i32, step: i32) -> f32 {
    let long = 7 + (mixed(column, 77) % 9) as i32;
    let start = (mixed(column, 5) % 64) as i32;
    let behind = (start + step - row).rem_euclid(long);
    (1.0 - behind as f32 / long as f32).powf(1.3)
}

/// Whether a column has rain where it only falls in some.
pub fn sparse(column: i32) -> bool {
    mixed(column, 13).is_multiple_of(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_fall_one_cell_a_step() {
        for column in 0..40 {
            let head = (0..20).find(|&row| light(column, row, 3) == 1.0).unwrap();
            assert_eq!(light(column, head + 1, 4), 1.0);
            assert!(light(column, head, 4) < 1.0 && light(column, head, 4) > 0.5);
        }
    }

    #[test]
    fn runs_give_every_dot_once() {
        for cell in 0..200 {
            let all: Vec<_> = dots(cell, 3, 0).collect();
            assert!(!all.is_empty() && all.iter().all(|&(x, y, n)| n > 0 && x + n <= 5 && y < 7));
        }
    }
}
