/// A box in pixel edge coordinates, where `x1` and `y1` are exclusive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FloatBox {
    pub(crate) x0: f32,
    pub(crate) y0: f32,
    pub(crate) x1: f32,
    pub(crate) y1: f32,
}

impl FloatBox {
    pub(crate) fn height(&self) -> f32 {
        self.y1 - self.y0
    }

    pub(crate) fn union(&self, other: &FloatBox) -> FloatBox {
        FloatBox {
            x0: self.x0.min(other.x0),
            y0: self.y0.min(other.y0),
            x1: self.x1.max(other.x1),
            y1: self.y1.max(other.y1),
        }
    }

    pub(crate) fn vertical_overlap(&self, other: &FloatBox) -> f32 {
        (self.y1.min(other.y1) - self.y0.max(other.y0)).max(0.0)
    }
}
