use std::ops::Deref;
use std::ops::DerefMut;
use std::sync::OnceLock;

use crate::bitmap::BitPage;
use crate::decode::CANDIDATES;
use crate::decode::digits::DIGITS;
use crate::features::FEATURE_DIM;
use crate::features::FIT;
use crate::features::Feature;
use crate::features::RASTER_SIDE;
use crate::features::Scratch;
use crate::features::extract;
use crate::pair_file::Pairs;
use crate::script::CELL_MARK;
use crate::script::kind_of;
use crate::template_file::ClassShape;
use crate::template_file::MAX_DIM_FULL;
use crate::template_file::Params;
use crate::template_file::STYLE_SLOTS;
use crate::template_file::TemplateError;
use crate::template_file::Templates;
use crate::trig::COVER_FULL;
use crate::trig::Frame;
use crate::work;

/// How many classes survive the coarse pass and are ranked with the full distance.
pub(crate) const SHORTLIST: usize = 50;
/// How many ranked candidates a recognition hands out.
pub(crate) const OUTPUT: usize = 8;

const EMBEDDED: &[u8] = include_bytes!("../data/templates.bin");
const EMBEDDED_PAIRS: &[u8] = include_bytes!("../data/pairs.bin");
const CONFIDENCE_PENALTY: Penalty = Penalty {
    height_weight: 30,
    offset_weight: 60,
    width_weight: 5,
    tolerance_milli: 80,
    rare_penalty: 160,
};
const COARSE_CLAMP: i32 = 255;
const PLAIN_PLACE: u8 = 0;
const MERGED_PLACE: u8 = 1;
const LARGEST_PENALTY: u32 = u32::MAX / 2;
const CALIBRATION_BASELINES: usize = 5;
const CALIBRATION_EMS: usize = 15;
const EM_SCALE: i64 = 16;
const CALIBRATION_KEPT: usize = 2;
const SMALL_MARK_MILLI: i16 = 400;
const MIDDLE_OFFSET_MILLI: i16 = 380;
const SMALL_MARK_OFFSET_RELIEF: u32 = 8;
/// How many runs of classes are rare only inside a word.
pub(crate) const APART_RUNS: usize = 2;
const APART: [(char, char); APART_RUNS] = [('\u{3131}', '\u{318E}'), ('\u{2200}', '\u{22FF}')];
const BARS: [char; 2] = ['\u{4E00}', '\u{30FC}'];
const STEMS: [char; 2] = ['I', 'l'];
const DASHES: [char; 2] = ['-', '\u{2013}'];
const RARE_RANGES: [(char, char); 7] = [
    APART[0],
    APART[1],
    ('\u{FF10}', '\u{FF19}'),
    ('\u{FF21}', '\u{FF3A}'),
    ('\u{FF41}', '\u{FF5A}'),
    ('\u{FF0E}', '\u{FF0E}'),
    (CELL_MARK, CELL_MARK),
];

/// One class and its squared distance to the glyph, in the units of the centroids.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Candidate {
    pub(crate) class: u32,
    pub(crate) distance: u32,
}

/// The tight box of the ink of a glyph in the deskewed frame, in whole frame pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct InkBox {
    pub(crate) x0: i32,
    pub(crate) y0: i32,
    pub(crate) x1: i32,
    pub(crate) y1: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Penalty {
    height_weight: u32,
    offset_weight: u32,
    width_weight: u32,
    tolerance_milli: u32,
    rare_penalty: u32,
}

impl Penalty {
    fn of(params: &Params) -> Self {
        Self {
            height_weight: params.height_weight,
            offset_weight: params.offset_weight,
            width_weight: params.width_weight,
            tolerance_milli: params.tolerance_milli,
            rare_penalty: params.rare_penalty,
        }
    }
}

/// The em and baseline of a text line in the deskewed frame, in sixteenths of a pixel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LineContext {
    pub(crate) em: i32,
    pub(crate) baseline: i32,
    /// Whether the page sets its full-width marks in the middle of their cells.
    pub(crate) middle: bool,
    /// Whether the script of the line is that of the characters that stand in cells, where the
    /// katakana middle dot is no rare class.
    pub(crate) set_in_cells: bool,
}

/// Whether a class is a full-width mark: a small glyph that stands in a cell of its own, such as
/// an ideographic comma or full stop, which a font may set in a corner of the cell or in its
/// middle.
pub fn is_full_width_mark(c: char, shape: ClassShape) -> bool {
    shape.height < SMALL_MARK_MILLI && shape.width < SMALL_MARK_MILLI && kind_of(c).is_ideographic()
}

/// What matching one glyph found: the shortlist ranked by shape alone, and where the ink was.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Recognition {
    pub(crate) shortlist: [Candidate; SHORTLIST],
    pub(crate) len: usize,
    pub(crate) ink: InkBox,
    pub(crate) style: Style,
}

/// Which centroid of every class a glyph is matched against. A class may hold, beside the
/// centroid over all of its drawings, one more for each font style that stands away from it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Style {
    /// The centroid over all drawings of every class.
    #[default]
    Merged,
    /// The centroid of this style where a class has one, and the merged one elsewhere.
    Of(u8),
}

impl Style {
    fn reads(self, place: u8) -> bool {
        match self {
            Self::Merged => place <= MERGED_PLACE,
            Self::Of(style) => place == PLAIN_PLACE || place == MERGED_PLACE + 1 + style,
        }
    }
}

/// The ranked candidates handed out for one glyph, by distance, except that the candidate the
/// shape alone likes best may stand in the last place the decoder reads ahead of nearer ones.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ranked {
    pub(crate) items: [Candidate; OUTPUT],
    pub(crate) len: usize,
    /// The distance that the farther of the hyphen and the en dash had before the two were tied,
    /// or zero where none was.
    pub(crate) farther_dash: u32,
}

#[derive(Debug)]
pub(crate) struct Buffers {
    features: Scratch,
    cutter: Cutter,
    feature: Feature,
    projected: [i16; MAX_DIM_FULL],
}

impl Buffers {
    /// Work areas for one thread, on the heap.
    pub(crate) fn boxed() -> Box<Self> {
        Box::new(Self {
            features: Scratch::new(),
            cutter: Cutter::new(),
            feature: [0; FEATURE_DIM],
            projected: [0; MAX_DIM_FULL],
        })
    }
}

#[derive(Clone, Copy)]
struct Grid {
    width: usize,
    height: usize,
    step: usize,
}

const OWN: u8 = 1;
const FOREIGN: u8 = 2;
const NEIGHBOUR_PERCENT: usize = 20;
const COVER_READS: usize = 4;
const NEIGHBOURS: [(i64, i64); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

/// Cuts the ink of one glyph out of a deskewed page and crops it tight.
#[derive(Debug)]
pub(crate) struct Cutter {
    raster: [u8; RASTER_SIDE * RASTER_SIDE],
    tight: [u8; RASTER_SIDE * RASTER_SIDE],
    owner: [u8; RASTER_SIDE * RASTER_SIDE],
    queue: [u16; RASTER_SIDE * RASTER_SIDE],
}

/// Matches glyph images against the templates built into the crate.
#[derive(Debug)]
pub(crate) struct Recognizer<'a> {
    matcher: Matcher<'a>,
    buffers: Box<Buffers>,
}

/// What every recognition reads and none changes, so several threads match glyphs against it at
/// once, each with work areas of its own.
#[derive(Debug)]
pub(crate) struct Matcher<'a> {
    templates: Templates<'a>,
    pub(crate) params: Params,
    rare: [(usize, usize); RARE_RANGES.len()],
    sizes: Vec<Size>,
    places: Vec<u8>,
    pairs: Pairs<'a>,
}

impl<'a> Deref for Recognizer<'a> {
    type Target = Matcher<'a>;

    fn deref(&self) -> &Matcher<'a> {
        &self.matcher
    }
}

impl<'a> DerefMut for Recognizer<'a> {
    fn deref_mut(&mut self) -> &mut Matcher<'a> {
        &mut self.matcher
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Size {
    Plain,
    Mark,
    IdeographicMark,
}

const LARGEST_DIFFERENCE: i32 = COARSE_CLAMP - i8::MIN as i32;
const _: () = assert!(LARGEST_DIFFERENCE.pow(2) as usize <= i32::MAX as usize / MAX_DIM_FULL);
const PRODUCTS_PER_SUM: usize = 256;
const COARSE_LANES: usize = 32;
const _: () =
    assert!(i8::MIN as i64 * i16::MIN as i64 <= i32::MAX as i64 / PRODUCTS_PER_SUM as i64);

fn squared_distance(target: &[i16], stored: &[u8]) -> u32 {
    let pairs = target.iter().zip(stored);
    let squares = pairs.map(|(&target, &stored)| {
        let difference = i32::from(target.wrapping_sub(i16::from(stored as i8)));
        difference.wrapping_mul(difference)
    });
    squares.fold(0, i32::wrapping_add) as u32
}

fn squared_distance_of_lanes(target: &[i16; COARSE_LANES], stored: &[u8; COARSE_LANES]) -> u32 {
    let mut sum = 0i32;
    for at in 0..COARSE_LANES {
        let difference = i32::from(target[at].wrapping_sub(i16::from(stored[at] as i8)));
        sum = sum.wrapping_add(difference.wrapping_mul(difference));
    }
    sum as u32
}

fn dot_product(weights: &[u8], feature: &Feature) -> i64 {
    let chunks = weights
        .chunks(PRODUCTS_PER_SUM)
        .zip(feature.chunks(PRODUCTS_PER_SUM));
    let sums = chunks.map(|(weights, values)| {
        let pairs = weights.iter().zip(values);
        let products =
            pairs.map(|(&weight, &value)| i32::from(weight as i8).wrapping_mul(i32::from(value)));
        products.fold(0, i32::wrapping_add)
    });
    sums.map(i64::from).sum()
}

fn keep_nearest_of_each_class(sorted: &mut [Candidate]) -> usize {
    let mut kept = 0;
    for at in 0..sorted.len() {
        if sorted[..kept]
            .iter()
            .all(|held| held.class != sorted[at].class)
        {
            sorted[kept] = sorted[at];
            kept += 1;
        }
    }
    kept
}

fn insert_sorted(list: &mut [Candidate], len: &mut usize, candidate: Candidate) {
    let capacity = list.len();
    let mut at = if *len < capacity {
        *len += 1;
        *len - 1
    } else if candidate.distance < list[capacity - 1].distance {
        capacity - 1
    } else {
        return;
    };
    while at > 0 && list[at - 1].distance > candidate.distance {
        list[at] = list[at - 1];
        at -= 1;
    }
    list[at] = candidate;
}

fn keep_within(ranked: &mut Ranked, best: Candidate, slot: usize) {
    let found = ranked.items[..ranked.len]
        .iter()
        .position(|item| item.class == best.class);
    if found.is_some_and(|at| at <= slot) || ranked.len <= slot {
        return;
    }
    let at = match found {
        Some(at) => at,
        None => {
            ranked.items[ranked.len - 1] = best;
            ranked.len - 1
        }
    };
    ranked.items[slot..=at].rotate_right(1);
}

fn on_ink(bits: &BitPage, (x, y): (i64, i64)) -> bool {
    x >= 0
        && y >= 0
        && (x as usize) < bits.width
        && (y as usize) < bits.height
        && bits.get(x as usize, y as usize)
}

fn mostly_on_ink(bits: &BitPage, cover: [((i64, i64), i64); 4]) -> bool {
    let covered: i64 = cover
        .iter()
        .filter(|&&(pixel, _)| on_ink(bits, pixel))
        .map(|&(_, share)| share)
        .sum();
    covered * 2 >= COVER_FULL
}

impl Cutter {
    pub(crate) fn new() -> Self {
        Self {
            raster: [0; RASTER_SIDE * RASTER_SIDE],
            tight: [0; RASTER_SIDE * RASTER_SIDE],
            owner: [0; RASTER_SIDE * RASTER_SIDE],
            queue: [0; RASTER_SIDE * RASTER_SIDE],
        }
    }

    pub(crate) fn tight(&self, width: usize, height: usize) -> &[u8] {
        &self.tight[..width * height]
    }

    fn leaks_outside(
        &self,
        bits: &BitPage,
        frame: Frame,
        region: InkBox,
        grid: Grid,
        at: usize,
    ) -> bool {
        let (rx, ry) = (at % grid.width, at / grid.width);
        let fx = if rx == 0 {
            i64::from(region.x0) - 1
        } else if rx + 1 == grid.width {
            i64::from(region.x1)
        } else {
            return false;
        };
        (0..grid.step + 2).any(|dy| {
            let fy = i64::from(region.y0) + (ry * grid.step + dy) as i64 - 1;
            let (x, y) = frame.page_pixel(fx, fy, bits.width, bits.height);
            x >= 0
                && y >= 0
                && (x as usize) < bits.width
                && (y as usize) < bits.height
                && bits.get(x as usize, y as usize)
        })
    }

    fn drop_neighbours(
        &mut self,
        bits: &BitPage,
        frame: Frame,
        region: InkBox,
        grid: Grid,
    ) -> Option<(usize, usize, usize, usize)> {
        let cells = grid.width * grid.height;
        self.owner[..cells].fill(0);
        let total = self.raster[..cells].iter().filter(|&&ink| ink != 0).count();
        work::add(cells as u64);
        let mut dropped = false;
        for start in 0..cells {
            if self.raster[start] == 0 || self.owner[start] != 0 {
                continue;
            }
            self.owner[start] = OWN;
            self.queue[0] = start as u16;
            let (mut head, mut tail, mut leaking) = (0, 1, false);
            while head < tail {
                let at = usize::from(self.queue[head]);
                head += 1;
                work::add(1);
                leaking = leaking || self.leaks_outside(bits, frame, region, grid, at);
                let (rx, ry) = ((at % grid.width) as i64, (at / grid.width) as i64);
                for (dx, dy) in NEIGHBOURS {
                    let (nx, ny) = (rx + dx, ry + dy);
                    if nx < 0 || ny < 0 || nx >= grid.width as i64 || ny >= grid.height as i64 {
                        continue;
                    }
                    let next = ny as usize * grid.width + nx as usize;
                    if self.raster[next] != 0 && self.owner[next] == 0 {
                        self.owner[next] = OWN;
                        self.queue[tail] = next as u16;
                        tail += 1;
                    }
                }
            }
            if leaking && tail * 100 < NEIGHBOUR_PERCENT * total {
                dropped = true;
                for &member in &self.queue[..tail] {
                    self.owner[usize::from(member)] = FOREIGN;
                }
            }
        }
        if !dropped {
            return None;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (grid.width, grid.height, 0, 0);
        for (at, &owner) in self.owner[..cells].iter().enumerate() {
            if owner == OWN {
                let (rx, ry) = (at % grid.width, at / grid.width);
                (x0, y0, x1, y1) = (x0.min(rx), y0.min(ry), x1.max(rx + 1), y1.max(ry + 1));
            }
        }
        if x1 == 0 {
            self.owner[..cells].fill(OWN);
            return None;
        }
        Some((x0, y0, x1, y1))
    }

    pub(crate) fn cut(
        &mut self,
        bits: &BitPage,
        frame: Frame,
        region: InkBox,
    ) -> Option<(usize, usize, InkBox)> {
        let (width, height) = (
            (region.x1 - region.x0).max(0) as usize,
            (region.y1 - region.y0).max(0) as usize,
        );
        if width == 0 || height == 0 {
            return None;
        }
        let stepped = i64::from(frame.sin_q16().abs()) * width.max(height) as i64 >= 1 << 16;
        let step = width.max(height).div_ceil(RASTER_SIDE);
        let (raster_width, raster_height) = (width.div_ceil(step), height.div_ceil(step));
        let (mut x0, mut y0, mut x1, mut y1) = (raster_width, raster_height, 0, 0);
        for ry in 0..raster_height {
            for rx in 0..raster_width {
                let mut ink = 0u8;
                'block: for dy in 0..step {
                    for dx in 0..step {
                        let fx = region.x0 as i64 + (rx * step + dx) as i64;
                        let fy = region.y0 as i64 + (ry * step + dy) as i64;
                        let pixel = frame.page_pixel(fx, fy, bits.width, bits.height);
                        let inked = on_ink(bits, pixel)
                            || (stepped && {
                                let cover = frame.page_cover(fx, fy, bits.width, bits.height);
                                mostly_on_ink(bits, cover)
                            });
                        if inked {
                            ink = 1;
                            break 'block;
                        }
                    }
                }
                self.raster[ry * raster_width + rx] = ink;
                if ink != 0 {
                    x0 = x0.min(rx);
                    y0 = y0.min(ry);
                    x1 = x1.max(rx + 1);
                    y1 = y1.max(ry + 1);
                }
            }
            let reads = if stepped { 1 + COVER_READS } else { 1 };
            work::add((raster_width * step * step * reads) as u64);
        }
        if x1 == 0 {
            return None;
        }
        let grid = Grid {
            width: raster_width,
            height: raster_height,
            step,
        };
        if let Some(bounds) = self.drop_neighbours(bits, frame, region, grid) {
            (x0, y0, x1, y1) = bounds;
        }
        let (tight_width, tight_height) = (x1 - x0, y1 - y0);
        for ty in 0..tight_height {
            let from = (y0 + ty) * raster_width + x0;
            for tx in 0..tight_width {
                let foreign = self.owner[from + tx] == FOREIGN;
                self.tight[ty * tight_width + tx] =
                    u8::from(self.raster[from + tx] != 0 && !foreign);
            }
        }
        let ink = InkBox {
            x0: region.x0 + (x0 * step) as i32,
            y0: region.y0 + (y0 * step) as i32,
            x1: (region.x0 + (x1 * step) as i32).min(region.x1),
            y1: (region.y0 + (y1 * step) as i32).min(region.y1),
        };
        if stepped && step == 1 && tight_width.max(tight_height) <= FIT {
            let fine = self.refine(bits, frame, ink, (x0, y0, raster_width));
            if let Some((fine_width, fine_height)) = fine {
                return Some((fine_width, fine_height, ink));
            }
        }
        Some((tight_width, tight_height, ink))
    }

    fn refine(
        &mut self,
        bits: &BitPage,
        frame: Frame,
        ink: InkBox,
        (left, top, raster_width): (usize, usize, usize),
    ) -> Option<(usize, usize)> {
        let (width, height) = (
            2 * (ink.x1 - ink.x0) as usize,
            2 * (ink.y1 - ink.y0) as usize,
        );
        let (mut x0, mut y0, mut x1, mut y1) = (width, height, 0, 0);
        for qy in 0..height {
            for qx in 0..width {
                let cell = (top + qy / 2) * raster_width + left + qx / 2;
                let at = (
                    4 * i64::from(ink.x0) + 2 * qx as i64 + 1,
                    4 * i64::from(ink.y0) + 2 * qy as i64 + 1,
                );
                let cover = frame.page_cover_at_quarter(at.0, at.1, bits.width, bits.height);
                let inked = self.owner[cell] != FOREIGN && mostly_on_ink(bits, cover);
                self.raster[qy * width + qx] = u8::from(inked);
                if inked {
                    (x0, y0, x1, y1) = (x0.min(qx), y0.min(qy), x1.max(qx + 1), y1.max(qy + 1));
                }
            }
            work::add((width * COVER_READS) as u64);
        }
        if x1 == 0 {
            return None;
        }
        let (fine_width, fine_height) = (x1 - x0, y1 - y0);
        for qy in 0..fine_height {
            let from = (y0 + qy) * width + x0;
            self.tight[qy * fine_width..][..fine_width]
                .copy_from_slice(&self.raster[from..][..fine_width]);
        }
        Some((fine_width, fine_height))
    }
}

impl Recognizer<'static> {
    /// The number of classes in the embedded templates, read in place without allocating.
    pub(crate) fn embedded_classes() -> Result<usize, TemplateError> {
        Ok(Self::embedded()?.0.rows)
    }

    fn embedded() -> Result<(Templates<'static>, Pairs<'static>), TemplateError> {
        static PARSED: OnceLock<Result<(Templates<'static>, Pairs<'static>), TemplateError>> =
            OnceLock::new();
        *PARSED.get_or_init(|| {
            let templates = Templates::parse(EMBEDDED)?;
            Ok((templates, Pairs::parse(EMBEDDED_PAIRS, &templates)?))
        })
    }

    /// A recognizer over the embedded templates and their look-alike pairs, with its work areas
    /// allocated once.
    pub(crate) fn new() -> Result<Self, TemplateError> {
        let (templates, pairs) = Self::embedded()?;
        let mut recognizer = Self::over(templates);
        recognizer.matcher.pairs = pairs;
        Ok(recognizer)
    }
}

impl<'a> Recognizer<'a> {
    /// The heap bytes a recognizer over `classes` template classes holds: its work areas and the
    /// size of each class.
    pub(crate) const fn heap_bytes(classes: usize) -> usize {
        size_of::<Buffers>() + classes * (size_of::<Size>() + size_of::<u8>())
    }

    #[cfg(any(test, feature = "build"))]
    /// A recognizer over the given template file, with its work areas allocated once.
    pub(crate) fn from_bytes(bytes: &'a [u8]) -> Result<Self, TemplateError> {
        Ok(Self::over(Templates::parse(bytes)?))
    }

    fn over(templates: Templates<'a>) -> Self {
        let mut rare = [(0, 0); RARE_RANGES.len()];
        for (slot, &(first, last)) in rare.iter_mut().zip(RARE_RANGES.iter()) {
            let after = char::from_u32(last as u32 + 1).unwrap_or(last);
            *slot = (templates.lower_bound(first), templates.lower_bound(after));
        }
        let mut places = vec![PLAIN_PLACE; templates.rows];
        let mut style = 0;
        for row in templates.classes..templates.rows {
            let class = templates.class_of_row(row);
            let follows = row > templates.classes && templates.class_of_row(row - 1) == class;
            style = if follows { style + 1 } else { 0 };
            places[class] = MERGED_PLACE;
            places[row] = MERGED_PLACE + 1 + style;
        }
        let sizes = (0..templates.rows)
            .map(|row| {
                let shape = templates.shape(row);
                if is_full_width_mark(templates.char_of(templates.class_of_row(row)), shape) {
                    Size::IdeographicMark
                } else if shape.height >= SMALL_MARK_MILLI || shape.width >= SMALL_MARK_MILLI {
                    Size::Plain
                } else {
                    Size::Mark
                }
            })
            .collect();
        Self {
            matcher: Matcher {
                templates,
                params: templates.params,
                rare,
                sizes,
                places,
                pairs: Pairs::EMPTY,
            },
            buffers: Buffers::boxed(),
        }
    }

    #[cfg(any(test, feature = "build"))]
    /// The recognizer with the look-alike pairs of the given pair file, which must be built for
    /// its templates.
    pub(crate) fn with_pairs(mut self, bytes: &'a [u8]) -> Result<Self, TemplateError> {
        self.matcher.pairs = Pairs::parse(bytes, &self.matcher.templates)?;
        Ok(self)
    }

    /// The projected feature vector of a raw one, as the recognizer matches it.
    #[cfg(feature = "build")]
    pub(crate) fn projected(&mut self, feature: &Feature) -> &[i16] {
        self.buffers.feature = *feature;
        self.matcher.project(&mut self.buffers);
        &self.buffers.projected[..self.matcher.templates.dim_full]
    }

    /// Matches the glyph inside a region of the deskewed frame, sampling the page along the frame.
    ///
    /// The region only has to hold the glyph. The ink inside it is cropped tight, so a region a
    /// pixel or two too large changes nothing unless it reaches the ink of a neighbour.
    pub(crate) fn recognize(
        &mut self,
        bits: &BitPage,
        frame: Frame,
        region: InkBox,
    ) -> Option<Recognition> {
        let style = Style::Merged;
        (self.matcher).recognize(&mut self.buffers, style, bits, frame, region)
    }

    /// What the recognizer matches against and its own work areas, for a caller that matches
    /// glyphs on other threads beside this one.
    pub(crate) fn parts(&mut self) -> (&Matcher<'a>, &mut Buffers) {
        (&self.matcher, &mut self.buffers)
    }
}

impl<'a> Matcher<'a> {
    pub(crate) fn templates(&self) -> &Templates<'a> {
        &self.templates
    }

    /// The shape distances of the glyph last recognized in `buffers` to the class that reads it
    /// best: first to the merged centroid of that class, then to the one of each style.
    pub(crate) fn styles(
        &self,
        buffers: &Buffers,
        recognition: &Recognition,
    ) -> Option<([u32; STYLE_SLOTS], usize)> {
        if recognition.len == 0 {
            return None;
        }
        let class = recognition.shortlist[0].class as usize;
        let templates = self.templates;
        let mut distances = [0u32; STYLE_SLOTS];
        let mut count = 0;
        for row in core::iter::once(class).chain(templates.variants_of(class)) {
            distances[count] = self.full_distance(buffers, row);
            count += 1;
        }
        work::add((count * templates.dim_full) as u64);
        (count > 1).then_some((distances, count))
    }

    fn full_distance(&self, buffers: &Buffers, row: usize) -> u32 {
        let templates = self.templates;
        let width = templates.dim_coarse;
        let (coarse, fine) = buffers.projected[..templates.dim_full].split_at(width);
        squared_distance(coarse, &templates.coarse_all()[row * width..][..width])
            + squared_distance(fine, templates.fine(row))
    }

    fn project(&self, buffers: &mut Buffers) {
        let templates = self.templates;
        for row in 0..templates.dim_full {
            let accumulated = dot_product(templates.projection_row(row), &buffers.feature);
            let scaled = (accumulated * templates.multiplier + (1i64 << (templates.shift - 1)))
                >> templates.shift;
            buffers.projected[row] =
                scaled.clamp(-i64::from(COARSE_CLAMP), i64::from(COARSE_CLAMP)) as i16;
        }
    }

    fn keep_nearest<Row>(
        &self,
        style: Style,
        shortlist: &mut [Candidate; SHORTLIST],
        len: &mut usize,
        rows: impl Iterator<Item = Row>,
        distance_to: impl Fn(Row) -> u32,
    ) {
        let mut bar = u32::MAX;
        for (row, centroid) in rows.enumerate() {
            if !style.reads(self.places[row]) {
                continue;
            }
            let distance = distance_to(centroid);
            if distance >= bar {
                continue;
            }
            let class = row as u32;
            insert_sorted(shortlist, len, Candidate { class, distance });
            if *len == SHORTLIST {
                bar = shortlist[SHORTLIST - 1].distance;
            }
        }
    }

    fn nearest_classes(&self, buffers: &Buffers, style: Style) -> ([Candidate; SHORTLIST], usize) {
        let templates = self.templates;
        let projected = &buffers.projected;
        let coarse_width = templates.dim_coarse;
        let mut shortlist = [Candidate::default(); SHORTLIST];
        let mut len = 0;
        match <[i16; COARSE_LANES]>::try_from(&projected[..coarse_width]) {
            Ok(target) => {
                let (rows, _) = templates.coarse_all().as_chunks::<COARSE_LANES>();
                self.keep_nearest(style, &mut shortlist, &mut len, rows.iter(), |centroid| {
                    squared_distance_of_lanes(&target, centroid)
                });
            }
            Err(_) => {
                let rows = templates.coarse_all().chunks_exact(coarse_width);
                self.keep_nearest(style, &mut shortlist, &mut len, rows, |centroid| {
                    squared_distance(&projected[..coarse_width], centroid)
                });
            }
        }
        work::add((templates.rows * coarse_width) as u64);
        for candidate in &mut shortlist[..len] {
            let fine = templates.fine(candidate.class as usize);
            let rest = &projected[coarse_width..templates.dim_full];
            candidate.distance += squared_distance(rest, fine);
            candidate.class = templates.class_of_row(candidate.class as usize) as u32;
        }
        shortlist[..len].sort_by_key(|candidate| (candidate.distance, candidate.class));
        len = keep_nearest_of_each_class(&mut shortlist[..len]);
        (shortlist, len)
    }

    fn add_marks(
        &self,
        buffers: &Buffers,
        style: Style,
        shortlist: &mut [Candidate],
        len: &mut usize,
    ) {
        let templates = self.templates;
        let mut matched = 0;
        for (row, &size) in self.sizes.iter().enumerate() {
            if size == Size::Plain || !style.reads(self.places[row]) {
                continue;
            }
            let class = templates.class_of_row(row) as u32;
            if row < templates.classes && shortlist[..*len].iter().any(|held| held.class == class) {
                continue;
            }
            matched += 1;
            let found = Candidate {
                class,
                distance: self.full_distance(buffers, row),
            };
            match shortlist[..*len]
                .iter_mut()
                .find(|held| held.class == class)
            {
                Some(held) => held.distance = held.distance.min(found.distance),
                None => insert_sorted(shortlist, len, found),
            }
        }
        work::add((templates.rows + matched * templates.dim_full) as u64);
    }

    /// Matches the glyph inside a region of the deskewed frame against the centroids `style`
    /// reads, with `buffers` as the work areas.
    pub(crate) fn recognize(
        &self,
        buffers: &mut Buffers,
        style: Style,
        bits: &BitPage,
        frame: Frame,
        region: InkBox,
    ) -> Option<Recognition> {
        let (width, height, ink) = buffers.cutter.cut(bits, frame, region)?;
        {
            extract(
                buffers.cutter.tight(width, height),
                width,
                height,
                &mut buffers.features,
                &mut buffers.feature,
            );
        }
        self.project(buffers);
        let (mut shortlist, mut len) = self.nearest_classes(buffers, style);
        let templates = self.templates;
        let projected = &buffers.projected;
        work::add(len as u64);
        self.add_marks(buffers, style, &mut shortlist, &mut len);
        shortlist[..len].sort_by_key(|candidate| (candidate.distance, candidate.class));
        if len >= 2 {
            let nearest = shortlist[0].distance;
            for at in 1..len {
                let verdict = self.pairs.judge(
                    shortlist[0].class,
                    shortlist[at].class,
                    &projected[..templates.dim_full],
                );
                let Some(verdict) = verdict else {
                    continue;
                };
                let beyond = nearest.saturating_add(verdict.gap);
                if verdict.winner == shortlist[at].class {
                    shortlist[0] = Candidate {
                        class: verdict.winner,
                        distance: nearest,
                    };
                    shortlist[at] = Candidate {
                        class: verdict.loser,
                        distance: beyond,
                    };
                } else {
                    shortlist[at].distance = shortlist[at].distance.max(beyond);
                }
            }
            shortlist[..len].sort_by_key(|candidate| (candidate.distance, candidate.class));
        }
        Some(Recognition {
            shortlist,
            len,
            ink,
            style,
        })
    }

    fn penalty(&self, class: usize, style: Style, ink: InkBox, context: &LineContext) -> u32 {
        self.penalty_under(&Penalty::of(&self.params), class, style, ink, context)
    }

    fn row_of(&self, class: usize, style: Style) -> usize {
        match style {
            Style::Of(style) => self
                .templates
                .variants_of(class)
                .nth(usize::from(style))
                .unwrap_or(class),
            Style::Merged => class,
        }
    }

    fn penalty_under(
        &self,
        params: &Penalty,
        class: usize,
        style: Style,
        ink: InkBox,
        context: &LineContext,
    ) -> u32 {
        let mark = self.sizes[class] == Size::IdeographicMark;
        let middle = (mark && context.middle).then(|| self.templates.middle(class));
        let shape = middle
            .flatten()
            .unwrap_or_else(|| self.templates.shape(self.row_of(class, style)));
        let em = i64::from(context.em).max(1);
        let to_milli = |pixels16: i64| pixels16 * 1000 / em;
        let height = to_milli(i64::from(ink.y1 - ink.y0) * EM_SCALE);
        let width = to_milli(i64::from(ink.x1 - ink.x0) * EM_SCALE);
        let center = i64::from(ink.y0 + ink.y1) * EM_SCALE / 2;
        let offset = to_milli(i64::from(context.baseline) - center);
        let tolerance = i64::from(params.tolerance_milli);
        let term = |observed: i64, expected: i16, weight: u32| {
            let difference = i128::from(observed - i64::from(expected));
            i128::from(weight) * difference * difference
        };
        let offset_weight = if mark {
            params.offset_weight / SMALL_MARK_OFFSET_RELIEF
        } else {
            params.offset_weight
        };
        let middle_of_line = self.templates.char_of(self.templates.class_of_row(class)) == '*'
            && offset < i64::from(shape.offset + MIDDLE_OFFSET_MILLI) / 2;
        let expected = if middle_of_line {
            MIDDLE_OFFSET_MILLI
        } else {
            shape.offset
        };
        let sigma_squared = term(height, shape.height, params.height_weight)
            + term(offset, expected, offset_weight)
            + term(width, shape.width, params.width_weight);
        let unit = i128::from(self.templates.unit_x256);
        let scale = i128::from(tolerance * tolerance * 256 * 256);
        let scaled = sigma_squared.saturating_mul(unit * unit) / scale;
        scaled.min(i128::from(LARGEST_PENALTY)) as u32
    }

    /// The runs of classes that are rare only inside a word, each as its first class and the one
    /// past its last.
    pub(crate) fn apart(&self) -> [(u32, u32); APART_RUNS] {
        APART.map(|(first, last)| {
            let after = char::from_u32(last as u32 + 1).unwrap_or(last);
            (
                self.templates.lower_bound(first) as u32,
                self.templates.lower_bound(after) as u32,
            )
        })
    }

    fn is_at_home(&self, class: usize, context: Option<&LineContext>) -> bool {
        context.is_some_and(|context| context.set_in_cells)
            && class < self.templates.classes
            && self.templates.char_of(class) == CELL_MARK
    }

    /// The classes of the hyphen and of the en dash, which one stroke draws at two lengths, or
    /// `u32::MAX` for one the templates lack.
    pub(crate) fn dashes(&self) -> [u32; 2] {
        DASHES.map(|dash| self.class_or_none(dash))
    }

    /// The class of the asterisk, or `u32::MAX` when the templates lack it.
    pub(crate) fn asterisk(&self) -> u32 {
        self.class_or_none('*')
    }

    /// The class of the underscore, or `u32::MAX` when the templates lack it.
    pub(crate) fn underscore(&self) -> u32 {
        self.class_or_none('_')
    }

    /// The class of each digit by its value, or `u32::MAX` for one the templates lack.
    pub(crate) fn numerals(&self) -> [u32; DIGITS] {
        ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'].map(|digit| self.class_or_none(digit))
    }

    fn class_or_none(&self, wanted: char) -> u32 {
        let class = self.templates.lower_bound(wanted);
        if class < self.templates.classes && self.templates.char_of(class) == wanted {
            class as u32
        } else {
            u32::MAX
        }
    }

    /// The distance a rare class stands behind its look-alikes.
    pub(crate) fn rare_prior(&self) -> u32 {
        let unit = i64::from(self.templates.unit_x256);
        (i64::from(self.params.rare_penalty) * unit * unit / (256 * 256)) as u32
    }

    fn prior_under(&self, params: &Penalty, class: usize) -> u32 {
        let rare = self
            .rare
            .iter()
            .any(|&(from, to)| (from..to).contains(&class));
        if rare {
            let unit = i64::from(self.templates.unit_x256);
            (i64::from(params.rare_penalty) * unit * unit / (256 * 256)) as u32
        } else {
            0
        }
    }

    /// The distance by which the confidence of `class` read from `recognition` is judged: its
    /// shape distance with the prior and the size and position penalty taken under fixed
    /// weights and not under those of the template file, so that a new choice of the penalty and
    /// prior weights does not move the confidence or any threshold on it. The line context is
    /// still the one the calibration found under the weights of the template file. Returns
    /// `None` for a class the shortlist does not hold.
    pub(crate) fn confidence_distance(
        &self,
        recognition: &Recognition,
        class: u32,
        context: Option<&LineContext>,
    ) -> Option<u32> {
        let found = recognition.shortlist[..recognition.len]
            .iter()
            .find(|candidate| candidate.class == class)?;
        let index = class as usize;
        let apart = self
            .apart()
            .iter()
            .any(|&(first, after)| (first..after).contains(&class));
        let prior = if apart || self.is_at_home(index, context) {
            0
        } else {
            self.prior_under(&CONFIDENCE_PENALTY, index)
        };
        let extra = prior
            + context.map_or(0, |context| {
                self.penalty_under(
                    &CONFIDENCE_PENALTY,
                    index,
                    recognition.style,
                    recognition.ink,
                    context,
                )
            });
        Some(found.distance.saturating_add(extra))
    }

    /// The best candidates of a recognition, ordered by distance plus, when a context is given,
    /// the penalty for disagreeing with the size and position the line expects. The candidate the
    /// shape alone likes best is kept among the ones the decoder reads, in the last of their
    /// places when the penalty ranks it lower, so that the language model can still choose a
    /// glyph that the page sets taller or wider than the template fonts do.
    pub(crate) fn rank(&self, recognition: &Recognition, context: Option<&LineContext>) -> Ranked {
        let mut ranked = Ranked {
            items: [Candidate::default(); OUTPUT],
            len: 0,
            farther_dash: 0,
        };
        let mut shape_best = None;
        let judged = |candidate: &Candidate| {
            let class = candidate.class as usize;
            let prior = if self.is_at_home(class, context) {
                0
            } else {
                self.prior_under(&Penalty::of(&self.params), class)
            };
            let extra = prior
                + context.map_or(0, |context| {
                    self.penalty(class, recognition.style, recognition.ink, context)
                });
            candidate.distance.saturating_add(extra)
        };
        let set_in_cells = context.is_some_and(|context| context.set_in_cells);
        let same_stroke = if set_in_cells { BARS } else { STEMS };
        let is_of_the_stroke = |candidate: &Candidate| {
            same_stroke.contains(&self.templates.char_of(candidate.class as usize))
        };
        let leads = |wanted: bool| {
            recognition.shortlist[..recognition.len]
                .iter()
                .filter(|candidate| is_of_the_stroke(candidate) == wanted)
                .map(judged)
                .min()
        };
        let capital_leads = recognition.shortlist[..recognition.len]
            .iter()
            .filter(|candidate| is_of_the_stroke(candidate))
            .min_by_key(|candidate| judged(candidate))
            .is_some_and(|nearer| self.templates.char_of(nearer.class as usize) == STEMS[0]);
        let told_apart = !set_in_cells
            && (capital_leads
                || leads(false)
                    .zip(leads(true))
                    .is_some_and(|(other, stem)| other < stem));
        let is_tied = |candidate: &Candidate| !told_apart && is_of_the_stroke(candidate);
        let bar = recognition.shortlist[..recognition.len]
            .iter()
            .filter(|candidate| is_tied(candidate))
            .map(judged)
            .min();
        let is_dash = |candidate: &Candidate| {
            !set_in_cells && DASHES.contains(&self.templates.char_of(candidate.class as usize))
        };
        let dash = recognition.shortlist[..recognition.len]
            .iter()
            .filter(|candidate| is_dash(candidate))
            .map(judged)
            .min();
        for candidate in &recognition.shortlist[..recognition.len] {
            let scored = Candidate {
                class: candidate.class,
                distance: match (bar, dash) {
                    (Some(least), _) if is_tied(candidate) => {
                        least.saturating_add(u32::from(judged(candidate) > least))
                    }
                    (_, Some(least)) if is_dash(candidate) => {
                        least.saturating_add(u32::from(judged(candidate) > least))
                    }
                    _ => judged(candidate),
                },
            };
            if is_dash(candidate) && dash.is_some_and(|least| judged(candidate) > least) {
                ranked.farther_dash = judged(candidate);
            }
            insert_sorted(&mut ranked.items, &mut ranked.len, scored);
            if shape_best.is_none() {
                shape_best = Some(scored);
            }
        }
        if let Some(best) = shape_best {
            keep_within(&mut ranked, best, CANDIDATES - 1);
        }
        ranked
    }

    /// Estimates the em and baseline of a line from its glyphs. Every pair from a grid of ems and
    /// observed baselines is scored by how well the best few shape candidates of every glyph
    /// agree with it, and the best pair wins. Returns `None` for a line without ink.
    pub(crate) fn calibrate(&self, line: &[Recognition]) -> Option<LineContext> {
        self.calibrations(line, false).into_iter().next()
    }

    /// The best contexts of a line in the manner of [`Recognizer::calibrate`], best first: two
    /// with baselines of their own, and the best with another em where those two share theirs,
    /// since the pieces of glyphs cut apart in the first reading of a line, and digits drawn
    /// small, can fit a baseline or an em that its true glyphs do not.
    pub(crate) fn calibrations(&self, line: &[Recognition], middle: bool) -> Vec<LineContext> {
        let glyphs: Vec<&Recognition> = line.iter().filter(|r| r.len > 0).collect();
        if glyphs.is_empty() {
            return Vec::new();
        }
        let mut heights: Vec<i32> = glyphs.iter().map(|r| r.ink.y1 - r.ink.y0).collect();
        heights.sort_unstable();
        let typical = i64::from(heights[heights.len() / 2].max(1));
        let mut bottoms: Vec<i32> = glyphs.iter().map(|r| r.ink.y1).collect();
        bottoms.sort_unstable();
        let mut counted: Vec<(usize, i32)> = Vec::new();
        for &bottom in &bottoms {
            match counted.last_mut() {
                Some((count, seen)) if *seen == bottom => *count += 1,
                _ => counted.push((1, bottom)),
            }
        }
        counted.sort_by_key(|&(count, bottom)| (std::cmp::Reverse(count), bottom));
        let mut baselines: Vec<i32> = counted
            .iter()
            .take(CALIBRATION_BASELINES)
            .map(|&(_, bottom)| bottom * EM_SCALE as i32)
            .collect();
        baselines.push(bottoms[bottoms.len() / 2] * EM_SCALE as i32);
        let mut all: Vec<(u64, LineContext)> = Vec::new();
        for step in 0..CALIBRATION_EMS {
            work::add((glyphs.len() * baselines.len()) as u64);
            let percent = i64::from(self.params.em_start_percent)
                + i64::from(self.params.em_step_percent) * step as i64;
            let em = (typical * EM_SCALE * percent / 100) as i32;
            for &baseline in &baselines {
                let context = LineContext {
                    em,
                    baseline,
                    middle,
                    set_in_cells: false,
                };
                let mut total = 0u64;
                for recognition in &glyphs {
                    let nearest = recognition.shortlist
                        [..recognition.len.min(self.params.candidates as usize)]
                        .iter()
                        .map(|candidate| {
                            u64::from(candidate.distance)
                                + u64::from(self.penalty(
                                    candidate.class as usize,
                                    recognition.style,
                                    recognition.ink,
                                    &context,
                                ))
                        })
                        .min()
                        .unwrap_or(0);
                    total += nearest;
                }
                all.push((total, context));
            }
        }
        all.sort_by_key(|&(total, _)| total);
        let mut kept: Vec<LineContext> = Vec::new();
        for &(_, context) in &all {
            if kept.len() == CALIBRATION_KEPT {
                break;
            }
            if kept.iter().all(|held| held.baseline != context.baseline) {
                kept.push(context);
            }
        }
        if kept.iter().all(|held| held.em == kept[0].em) {
            kept.extend(
                all.iter()
                    .map(|&(_, context)| context)
                    .find(|context| context.em != kept[0].em),
            );
        }
        kept
    }
}

#[cfg(test)]
#[path = "recognizer.test.rs"]
mod tests;
