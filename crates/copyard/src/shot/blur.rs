//! Makes a part of the picture unreadable, for good.
//!
//! The part is boiled down to a few averages, those are mixed with their neighbours and with
//! noise, and the result is drawn large and soft again. Nothing of the original pixels is
//! left that could be calculated back.

use super::{
    frozen::{Frozen, PIXEL},
    geometry::Area,
};

/// How wide the squares are that become one colour, in points. Wider than the strokes of any
/// text that is worth hiding.
const BLOCK: f32 = 11.;
/// How far the noise moves a colour at most, out of 255.
const NOISE: i32 = 6;
/// Colours are rounded to this step.
const STEP: i32 = 6;

/// The unreadable pixels of an area. `None` when it is not on the screen.
pub fn unreadable(frozen: &Frozen, area: Area, scale: f32) -> Option<Vec<u8>> {
    let area = area.cut(frozen.area())?;
    let block = ((BLOCK * scale).round() as i32).max(8);
    let mut small = Averages::of(frozen, area, block);
    for _ in 0..3 {
        small.mix();
    }
    small.shake();
    Some(small.enlarge(area))
}

/// The average colours of all blocks of an area, line by line.
pub struct Averages {
    area: Area,
    columns: usize,
    rows: usize,
    block: i32,
    colors: Vec<[i32; 3]>,
}

impl Averages {
    /// The area has to be on the screen.
    pub fn of(frozen: &Frozen, area: Area, block: i32) -> Averages {
        let count = |length: i32| (length as usize).div_ceil(block as usize).max(1);
        let (columns, rows) = (count(area.width), count(area.height));
        let mut colors = Vec::with_capacity(columns * rows);
        for row in 0..rows as i32 {
            let lines = row * block..((row + 1) * block).min(area.height);
            let mut sums = vec![[0u32; 4]; columns];
            for line in lines {
                let blocks = frozen.line(area, line).chunks(block as usize * PIXEL);
                for (sum, pixels) in sums.iter_mut().zip(blocks) {
                    for pixel in pixels.as_chunks::<PIXEL>().0 {
                        for (sum, value) in sum.iter_mut().zip(&pixel[..3]) {
                            *sum += u32::from(*value);
                        }
                        sum[3] += 1;
                    }
                }
            }
            colors.extend(sums.iter().map(|sum| [0, 1, 2].map(|part| (sum[part] / sum[3].max(1)) as i32)));
        }
        Averages { area, columns, rows, block, colors }
    }

    /// Changes every colour, given as blue, green and red.
    pub fn change(&mut self, change: impl Fn([i32; 3]) -> [i32; 3]) {
        self.colors.iter_mut().for_each(|color| *color = change(*color).map(|part| part.clamp(0, 255)));
    }

    fn at(&self, column: i32, row: i32) -> [i32; 3] {
        let column = column.clamp(0, self.columns as i32 - 1) as usize;
        let row = row.clamp(0, self.rows as i32 - 1) as usize;
        self.colors[row * self.columns + column]
    }

    /// Replaces every colour with the average of itself and its neighbours.
    pub fn mix(&mut self) {
        let mut mixed = Vec::with_capacity(self.colors.len());
        for row in 0..self.rows as i32 {
            for column in 0..self.columns as i32 {
                let mut sum = [0; 3];
                for (x, y) in (-1..=1).flat_map(|y| (-1..=1).map(move |x| (x, y))) {
                    let color = self.at(column + x, row + y);
                    (0..3).for_each(|part| sum[part] += color[part]);
                }
                mixed.push(sum.map(|part| part / 9));
            }
        }
        self.colors = mixed;
    }

    /// Adds noise and throws the fine differences away.
    fn shake(&mut self) {
        let mut noise = Noise::new();
        for color in &mut self.colors {
            let shift = noise.next() % (2 * NOISE + 1) - NOISE;
            *color = color.map(|part| ((part + shift + STEP / 2) / STEP * STEP).clamp(0, 255));
        }
    }

    /// Fills a part of the area with soft transitions between the colours.
    pub fn enlarge(&self, part: Area) -> Vec<u8> {
        let (left, top) = (part.x - self.area.x, part.y - self.area.y);
        // Where a pixel lies between the middles of two blocks, in 256 steps.
        let between = |at: i32| {
            let position = (at * 2 + 1 - self.block) * 128;
            (position.div_euclid(self.block * 256), position.rem_euclid(self.block * 256) / self.block)
        };
        let columns: Vec<(i32, i32)> = (left..left + part.width).map(between).collect();
        let mut pixels = Vec::with_capacity(part.width as usize * part.height as usize * PIXEL);
        let mut upper: Vec<[i32; 3]> = Vec::new();
        let mut lower: Vec<[i32; 3]> = Vec::new();
        let mut last_row = i32::MIN;
        for y in top..top + part.height {
            let (row, down) = between(y);
            if row != last_row {
                last_row = row;
                let line = |row: i32| {
                    let mix = |(column, right): &(i32, i32)| {
                        let (a, b) = (self.at(*column, row), self.at(column + 1, row));
                        [0, 1, 2].map(|part| a[part] * (256 - right) + b[part] * right)
                    };
                    columns.iter().map(mix).collect()
                };
                upper = line(row);
                lower = line(row + 1);
            }
            for (a, b) in upper.iter().zip(&lower) {
                let mix = |part: usize| ((a[part] * (256 - down) + b[part] * down) >> 16) as u8;
                pixels.extend_from_slice(&[mix(0), mix(1), mix(2), 255]);
            }
        }
        pixels
    }
}

/// Numbers nobody can guess afterwards. The start comes from the system.
struct Noise(u64);

impl Noise {
    fn new() -> Noise {
        use std::hash::{BuildHasher, RandomState};
        Noise(RandomState::new().hash_one(0) | 1)
    }

    fn next(&mut self) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: i32 = 200;
    const HEIGHT: i32 = 80;

    /// Black strokes on white, like text.
    fn stripes(shift: i32) -> Frozen {
        let pixels = (0..HEIGHT)
            .flat_map(|_| (0..WIDTH).map(move |x| if (x + shift) / 3 % 2 == 0 { 0 } else { 255 }))
            .flat_map(|value: u8| [value, value, value, 255])
            .collect();
        Frozen::new(WIDTH, HEIGHT, pixels).unwrap()
    }

    fn largest_step(pixels: &[u8], width: usize) -> i32 {
        pixels
            .chunks_exact(width * PIXEL)
            .flat_map(|line| line.as_chunks::<PIXEL>().0.windows(2))
            .map(|pair| (i32::from(pair[0][0]) - i32::from(pair[1][0])).abs())
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn nothing_can_be_read_any_more() {
        let area = Area::new(10, 10, 150, 60);
        let frozen = stripes(0);
        assert_eq!(largest_step(&frozen.part(area).unwrap(), 150), 255);
        let blurred = unreadable(&frozen, area, 1.).unwrap();
        assert_eq!(blurred.len(), 150 * 60 * PIXEL);
        assert!(largest_step(&blurred, 150) <= 4, "strokes are gone");
        let average = blurred.iter().step_by(PIXEL).map(|value| u32::from(*value)).sum::<u32>() / (150 * 60);
        assert!((100..155).contains(&average), "the overall colour stays: {average}");
        assert!(blurred.as_chunks::<PIXEL>().0.iter().all(|pixel| pixel[3] == 255));
    }

    /// Two different texts leave the same picture behind, apart from the noise.
    #[test]
    fn what_was_there_leaves_no_trace() {
        let area = Area::new(0, 0, WIDTH, HEIGHT);
        let [a, b] = [0, 3].map(|shift| unreadable(&stripes(shift), area, 1.5).unwrap());
        let difference = a.iter().zip(&b).map(|(a, b)| i32::from(*a).abs_diff(i32::from(*b))).max();
        assert!(difference.unwrap() <= 40, "{difference:?}");
        assert_ne!(a, b, "the noise is different every time");
    }

    /// Only pixels of the area itself are used, so nothing from beside it shows up in it.
    #[test]
    fn neighbours_do_not_bleed_in() {
        let mut pixels = vec![255; (WIDTH * HEIGHT) as usize * PIXEL];
        pixels[..(WIDTH * 20) as usize * PIXEL].fill(0);
        let frozen = Frozen::new(WIDTH, HEIGHT, pixels).unwrap();
        let blurred = unreadable(&frozen, Area::new(30, 20, 60, 40), 1.).unwrap();
        assert!(blurred.iter().all(|value| *value >= 240));
    }

    #[test]
    fn small_and_odd_areas_work() {
        let frozen = stripes(0);
        for (width, height) in [(1, 1), (3, 70), (199, 2), (WIDTH, HEIGHT)] {
            let pixels = unreadable(&frozen, Area::new(0, 0, width, height), 1.25).unwrap();
            assert_eq!(pixels.len(), (width * height) as usize * PIXEL);
        }
        assert!(unreadable(&frozen, Area::new(500, 0, 10, 10), 1.).is_none());
        let cut = unreadable(&frozen, Area::new(190, 70, 50, 50), 1.).unwrap();
        assert_eq!(cut.len(), 10 * 10 * PIXEL);
    }
}
