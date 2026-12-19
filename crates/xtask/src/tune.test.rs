use super::*;

fn target() -> Weights {
    Weights {
        template: Params {
            height_weight: 20,
            candidates: 8,
            ..Params::default()
        },
        decode: DecodeParams {
            lambda: 96,
            unseen: 2000,
            ..DecodeParams::default()
        },
    }
}

fn distance(weights: Weights) -> u64 {
    let goal = target();
    let template = weights
        .template
        .height_weight
        .abs_diff(goal.template.height_weight)
        + weights
            .template
            .candidates
            .abs_diff(goal.template.candidates);
    let decode = weights.decode.lambda.abs_diff(goal.decode.lambda)
        + weights.decode.unseen.abs_diff(goal.decode.unseen);
    u64::from(template + decode)
}

fn start() -> Weights {
    Weights {
        template: Params::default(),
        decode: DecodeParams::default(),
    }
}

#[test]
fn the_search_walks_every_axis_to_the_lowest_score() {
    let (found, best) = search(start(), &axes(), ROUNDS, &mut |w| Ok(distance(w))).unwrap();
    assert_eq!(found, target());
    assert_eq!(best, 0);
}

#[test]
fn a_flat_objective_keeps_the_start() {
    let mut calls = 0;
    let (found, _) = search(start(), &axes(), ROUNDS, &mut |_| {
        calls += 1;
        Ok(7)
    })
    .unwrap();
    assert_eq!(found, start());
    assert!(calls > axes().len());
}

#[test]
fn a_failing_page_stops_the_search() {
    let error = search(start(), &axes(), ROUNDS, &mut |_| Err("page".to_string())).unwrap_err();
    assert_eq!(error, "page");
}

#[test]
fn a_perfect_reading_scores_zero_and_a_lost_page_scores_the_scale() {
    let page = ("one two".to_string(), "one two".to_string());
    assert_eq!(score(std::slice::from_ref(&page)), 0);
    let lost = ("one two".to_string(), String::new());
    assert_eq!(score(&[lost]), SCALE as u64);
    assert_eq!(score(&[]), 0);
}

#[test]
fn every_axis_moves_its_own_weight_and_no_grid_holds_a_zero_divisor() {
    for (values, set) in axes() {
        let mut outcomes: Vec<Weights> = Vec::new();
        for &value in values {
            let mut weights = start();
            set(&mut weights, value);
            if !outcomes.contains(&weights) {
                outcomes.push(weights);
            }
        }
        assert_eq!(outcomes.len(), values.len());
    }
    for divisor in [&TOLERANCES[..], &EM_STEPS, &CANDIDATES] {
        assert!(divisor.iter().all(|&v| v > 0));
    }
}
