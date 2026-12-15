use crate::image::GrayImage;
use crate::prng::SplitMix64;
use crate::rect::Rect;

const INK: u8 = 20;

/// A page of drawn ink that is not text, built from a seed: contour lines, roads, building
/// marks, hatching, lakes, a logo, a halftone photo, and a chart. Every drawing is clipped to the
/// image, and the same seed always gives the same picture.
#[derive(Clone, Debug)]
pub struct Artwork {
    pub image: GrayImage,
    rng: SplitMix64,
}

impl Artwork {
    /// A white page of the given size.
    pub fn blank(width: usize, height: usize, seed: u64) -> Self {
        Self {
            image: GrayImage::filled(width, height, 255),
            rng: SplitMix64::new(seed),
        }
    }

    fn between(&mut self, low: i32, high: i32) -> i32 {
        low + self.rng.below((high - low).max(1) as u32) as i32
    }

    fn plot(&mut self, x: i32, y: i32, level: u8) {
        if x >= 0 && y >= 0 && (x as usize) < self.image.width && (y as usize) < self.image.height {
            let (x, y) = (x as usize, y as usize);
            self.image.set(x, y, self.image.get(x, y).min(level));
        }
    }

    fn disc(&mut self, cx: i32, cy: i32, radius: i32, level: u8) {
        for y in -radius..=radius {
            for x in -radius..=radius {
                if x * x + y * y <= radius * radius {
                    self.plot(cx + x, cy + y, level);
                }
            }
        }
    }

    fn fill(&mut self, rect: (i32, i32, i32, i32), level: u8) {
        for y in rect.1..rect.3 {
            for x in rect.0..rect.2 {
                self.plot(x, y, level);
            }
        }
    }

    /// Draws a straight stroke of the given width, in the darkness `level`.
    pub fn stroke(&mut self, from: (i32, i32), to: (i32, i32), width: i32, level: u8) {
        let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs()).max(1);
        for step in 0..=steps {
            let x = from.0 + (to.0 - from.0) * step / steps;
            let y = from.1 + (to.1 - from.1) * step / steps;
            if width <= 1 {
                self.plot(x, y, level);
            } else {
                self.disc(x, y, width / 2, level);
            }
        }
    }

    fn polyline(&mut self, points: &[(i32, i32)], width: i32, level: u8) {
        for pair in points.windows(2) {
            self.stroke(pair[0], pair[1], width, level);
        }
    }

    /// Contour lines: waves of random period and amplitude that run across part of the page and
    /// are two or three pixels wide.
    pub fn contours(&mut self, count: usize) {
        let (width, height) = (self.image.width as i32, self.image.height as i32);
        for _ in 0..count {
            let base = self.between(0, height);
            let amplitude = self.between(8, 70) as f32;
            let period = self.between(160, 700) as f32;
            let phase = self.between(0, 628) as f32 / 100.0;
            let slope = self.between(-30, 30) as f32 / 100.0;
            let from = self.between(0, width / 2);
            let to = self.between(width / 2, width);
            let line = self.between(2, 4);
            let level = 40 + self.between(0, 80) as u8;
            let mut points = Vec::new();
            for x in (from..to).step_by(6) {
                let t = x as f32;
                let wave = amplitude * (t / period * std::f32::consts::TAU + phase).sin()
                    + 0.4 * amplitude * (t / period * 2.7 + phase).sin();
                points.push((x, base + (wave + slope * (t - from as f32)) as i32));
            }
            self.polyline(&points, line, level);
        }
    }

    /// Roads: dark winding strokes, some wide and some narrow.
    pub fn roads(&mut self, count: usize) {
        let (width, height) = (self.image.width as i32, self.image.height as i32);
        for _ in 0..count {
            let mut at = (self.between(0, width), self.between(0, height));
            let mut heading = self.between(0, 628) as f32 / 100.0;
            let line = self.between(3, 8);
            let mut points = vec![at];
            for _ in 0..self.between(8, 30) {
                heading += self.between(-60, 60) as f32 / 100.0;
                let length = self.between(30, 90) as f32;
                at = (
                    at.0 + (length * heading.cos()) as i32,
                    at.1 + (length * heading.sin()) as i32,
                );
                points.push(at);
            }
            self.polyline(&points, line, INK);
        }
    }

    /// Marks for buildings and points: filled squares, diamonds, and discs of 8 to 18 pixels.
    pub fn marks(&mut self, count: usize) {
        let (width, height) = (self.image.width as i32, self.image.height as i32);
        for _ in 0..count {
            let (x, y) = (self.between(0, width), self.between(0, height));
            let side = self.between(8, 18);
            match self.between(0, 3) {
                0 => self.fill((x, y, x + side, y + side), INK),
                1 => {
                    for row in -side..=side {
                        let half = side - row.abs();
                        self.fill((x - half, y + row, x + half + 1, y + row + 1), INK);
                    }
                }
                _ => self.disc(x, y, side / 2, INK),
            }
        }
    }

    /// Hatching: parallel diagonal strokes clipped to the rectangle.
    pub fn hatch(&mut self, rect: (i32, i32, i32, i32), spacing: i32, width: i32) {
        let height = rect.3 - rect.1;
        for offset in (-height..rect.2 - rect.0).step_by(spacing as usize) {
            for y in rect.1..rect.3 {
                let x = rect.0 + offset + (y - rect.1);
                if x >= rect.0 && x < rect.2 {
                    self.fill((x, y, (x + width).min(rect.2), y + 1), 90);
                }
            }
        }
    }

    /// A lake: a filled ellipse in a mid gray.
    pub fn lake(&mut self, center: (i32, i32), radii: (i32, i32)) {
        for y in -radii.1..=radii.1 {
            for x in -radii.0..=radii.0 {
                let inside = (x * x * radii.1 * radii.1 + y * y * radii.0 * radii.0)
                    <= radii.0 * radii.0 * radii.1 * radii.1;
                if inside {
                    self.plot(center.0 + x, center.1 + y, 170);
                }
            }
        }
    }

    /// A logo of the given side at the corner: three zigzag waves above a ring and a filled
    /// heart, and the outline of a shield.
    pub fn logo(&mut self, corner: (i32, i32), side: i32) {
        let (x, y) = corner;
        for wave in 0..3 {
            let top = y + wave * side / 10;
            let points: Vec<(i32, i32)> = (0..=8)
                .map(|step| {
                    let shift = if step % 2 == 0 { 0 } else { side / 12 };
                    (x + step * side / 8, top + shift)
                })
                .collect();
            self.polyline(&points, 5, INK);
        }
        let heart = (x + side / 2, y + side * 6 / 10);
        self.disc(heart.0 - side / 8, heart.1, side / 7, INK);
        self.disc(heart.0 + side / 8, heart.1, side / 7, INK);
        for row in 0..side / 3 {
            let half = (side / 3 - row) * 2 / 3 + side / 12;
            self.fill(
                (
                    heart.0 - half,
                    heart.1 + row,
                    heart.0 + half,
                    heart.1 + row + 1,
                ),
                INK,
            );
        }
        let ring = (x + side / 2, y + side * 6 / 10);
        for step in 0..360 {
            let angle = step as f32 * std::f32::consts::PI / 180.0;
            let radius = side as f32 * 0.45;
            self.disc(
                ring.0 + (radius * angle.cos()) as i32,
                ring.1 + (radius * angle.sin()) as i32,
                2,
                INK,
            );
        }
    }

    /// A halftone photo: a gradient of ordered dither dots in a square.
    pub fn halftone(&mut self, corner: (i32, i32), side: i32) {
        const BAYER: [[i32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
        for dy in 0..side {
            for dx in 0..side {
                let level = (dx + dy) * 16 / (2 * side);
                if BAYER[(dy % 4) as usize][(dx % 4) as usize] < level {
                    self.plot(corner.0 + dx, corner.1 + dy, 0);
                }
            }
        }
    }

    /// A chart: two axes, dashed grid rows, filled bars, and a polyline with square markers.
    pub fn chart(&mut self, area: (i32, i32, i32, i32)) {
        let (x0, y0, x1, y1) = area;
        self.stroke((x0, y0), (x0, y1), 3, INK);
        self.stroke((x0, y1), (x1, y1), 3, INK);
        for row in 1..5 {
            let y = y1 - row * (y1 - y0) / 5;
            for dash in (x0 + 10..x1).step_by(28) {
                self.stroke((dash, y), ((dash + 14).min(x1), y), 2, 120);
            }
        }
        let bars = 6;
        let slot = (x1 - x0) / bars;
        let mut points = Vec::new();
        for bar in 0..bars {
            let top = y1 - self.between((y1 - y0) / 5, (y1 - y0) * 4 / 5);
            let left = x0 + bar * slot + slot / 5;
            self.fill((left, top, left + slot * 3 / 5, y1 - 2), 100);
            points.push((left + slot * 3 / 10, top - 30));
        }
        self.polyline(&points, 3, INK);
        for (x, y) in points {
            self.fill((x - 6, y - 6, x + 6, y + 6), INK);
        }
    }

    /// Draws `crop` with its top left corner at `corner` on a clear halo of `halo` pixels, taking
    /// the darker of the page and the crop.
    pub fn paste(&mut self, crop: &GrayImage, corner: (i32, i32), halo: i32) {
        let cleared = (
            corner.0 - halo,
            corner.1 - halo,
            corner.0 + crop.width as i32 + halo,
            corner.1 + crop.height as i32 + halo,
        );
        for y in cleared.1.max(0)..cleared.3.min(self.image.height as i32) {
            for x in cleared.0.max(0)..cleared.2.min(self.image.width as i32) {
                self.image.set(x as usize, y as usize, 255);
            }
        }
        for y in 0..crop.height {
            for x in 0..crop.width {
                let (px, py) = (corner.0 + x as i32, corner.1 + y as i32);
                if px >= 0
                    && py >= 0
                    && (px as usize) < self.image.width
                    && (py as usize) < self.image.height
                {
                    self.image.set(px as usize, py as usize, crop.get(x, y));
                }
            }
        }
    }

    /// A random point on the page, at least `margin` pixels from every edge.
    pub fn point(&mut self, margin: i32) -> (i32, i32) {
        let (width, height) = (self.image.width as i32, self.image.height as i32);
        (
            self.between(margin, width - margin),
            self.between(margin, height - margin),
        )
    }

    /// A rectangle of the given size placed at random on the page.
    pub fn place(&mut self, width: i32, height: i32) -> Rect {
        let (page_width, page_height) = (self.image.width as i32, self.image.height as i32);
        let x = self.between(0, (page_width - width).max(1));
        let y = self.between(0, (page_height - height).max(1));
        Rect::new(x as f32, y as f32, (x + width) as f32, (y + height) as f32)
    }
}

#[cfg(test)]
#[path = "artwork.test.rs"]
mod tests;
