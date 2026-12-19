use crate::components::Component;
use crate::input::Scale;

/// A component as seen on the page after `quarter` quarter turns clockwise, where only its box
/// is turned and no pixel moves.
pub(crate) fn turn_component(component: &Component, quarter: u8, scale: Scale) -> Component {
    let (width, height) = (scale.width as u32, scale.height as u32);
    let Component {
        x0,
        y0,
        x1,
        y1,
        pixels,
        edges,
    } = *component;
    let (x0, y0, x1, y1) = match quarter % 4 {
        0 => (x0, y0, x1, y1),
        1 => (height - y1, x0, height - y0, x1),
        2 => (width - x1, height - y1, width - x0, height - y0),
        _ => (y0, width - x1, y1, width - x0),
    };
    Component {
        x0,
        y0,
        x1,
        y1,
        pixels,
        edges,
    }
}

/// The size of the page after `quarter` quarter turns, where an odd count swaps its sides.
pub(crate) fn turned_scale(scale: Scale, quarter: u8) -> Scale {
    if quarter.is_multiple_of(2) {
        return scale;
    }
    Scale {
        input_width: scale.input_height,
        input_height: scale.input_width,
        width: scale.height,
        height: scale.width,
        ..scale
    }
}

/// A point of the turned page as a point of the page itself, in edge coordinates.
pub(crate) fn turn_point_back(x: f32, y: f32, quarter: u8, scale: Scale) -> (f32, f32) {
    let (width, height) = (scale.width as f32, scale.height as f32);
    match quarter % 4 {
        0 => (x, y),
        1 => (y, height - x),
        2 => (width - x, height - y),
        _ => (width - y, x),
    }
}

pub(crate) fn turn_point(x: f32, y: f32, quarter: u8, scale: Scale) -> (f32, f32) {
    let (width, height) = (scale.width as f32, scale.height as f32);
    match quarter % 4 {
        0 => (x, y),
        1 => (height - y, x),
        2 => (width - x, height - y),
        _ => (y, width - x),
    }
}

#[cfg(test)]
#[path = "orient.test.rs"]
mod tests;
