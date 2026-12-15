use super::*;
use crate::testkit::scale_300;
use crate::trig::Frame;

fn component() -> Component {
    Component {
        x0: 10,
        y0: 20,
        x1: 40,
        y1: 50,
        pixels: 5,
        edges: 20,
    }
}

#[test]
fn four_quarter_turns_bring_a_box_home() {
    let scale = scale_300(200, 100);
    let start = component();
    let mut turned = start;
    for quarter in 0..4 {
        let size = if quarter % 2 == 0 {
            scale_300(200, 100)
        } else {
            scale_300(100, 200)
        };
        turned = turn_component(&turned, 1, size);
    }
    assert_eq!(turned, start);
    assert_eq!(turn_component(&start, 0, scale), start);
}

#[test]
fn a_turned_box_lands_where_its_pixels_are_looked_up() {
    let scale = scale_300(200, 100);
    let page = crate::testkit::bits_from(200, 100, |x, y| {
        (10..40).contains(&x) && (20..50).contains(&y)
    });
    for quarter in 0..4u8 {
        let turned = turn_component(&component(), quarter, scale);
        let frame = Frame::with_quarter(0, quarter);
        let (mut inside, mut total) = (0, 0);
        for y in turned.y0..turned.y1 {
            for x in turned.x0..turned.x1 {
                let (px, py) = frame.page_pixel(i64::from(x), i64::from(y), 200, 100);
                total += 1;
                inside += usize::from(
                    px >= 0
                        && py >= 0
                        && px < 200
                        && py < 100
                        && page.get(px as usize, py as usize),
                );
            }
        }
        assert_eq!((inside, total), (900, 900), "quarter {quarter}");
    }
}

#[test]
fn a_point_turns_back_to_where_it_came_from() {
    let scale = scale_300(200, 100);
    for quarter in 1..4u8 {
        let turned = turn_component(&component(), quarter, scale);
        let corner = turn_point_back(turned.x0 as f32, turned.y0 as f32, quarter, scale);
        let page_corners = [(10.0, 20.0), (40.0, 20.0), (10.0, 50.0), (40.0, 50.0)];
        assert!(
            page_corners.contains(&corner),
            "quarter {quarter}: {corner:?}"
        );
    }
}

#[test]
fn an_odd_number_of_quarter_turns_swaps_the_sides_of_the_page() {
    let scale = scale_300(200, 100);
    assert_eq!(turned_scale(scale, 0), scale);
    assert_eq!(turned_scale(scale, 2), scale);
    for quarter in [1, 3] {
        let turned = turned_scale(scale, quarter);
        assert_eq!((turned.width, turned.height), (100, 200));
        assert_eq!((turned.input_width, turned.input_height), (100, 200));
        assert_eq!(turned_scale(turned, quarter), scale);
    }
}
