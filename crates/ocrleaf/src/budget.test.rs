use super::*;

#[test]
fn charges_add_up_and_a_charge_past_the_limit_changes_nothing() {
    let mut governor = Governor::new(100, u64::MAX);
    governor.charge(60).unwrap();
    assert_eq!(governor.available(), 40);
    assert_eq!(governor.charge(41), Err(Exceeded::Memory));
    assert_eq!(governor.available(), 40);
    governor.charge(40).unwrap();
    assert_eq!(governor.available(), 0);
    assert_eq!(governor.peak(), 100);
}

#[test]
fn released_bytes_can_be_charged_again_and_the_peak_stays() {
    let mut governor = Governor::new(100, u64::MAX);
    governor.charge(90).unwrap();
    governor.release(70);
    governor.charge(50).unwrap();
    assert_eq!(governor.available(), 30);
    assert_eq!(governor.peak(), 90);
    governor.release(1000);
    assert_eq!(governor.available(), 100);
}

#[test]
fn a_charge_that_overflows_is_refused() {
    let mut governor = Governor::new(usize::MAX, u64::MAX);
    governor.charge(usize::MAX - 1).unwrap();
    assert_eq!(governor.charge(usize::MAX), Err(Exceeded::Memory));
}

#[test]
fn work_is_taken_from_the_thread_counter_and_checked_against_the_limit() {
    let mut governor = Governor::new(usize::MAX, 50);
    governor.begin();
    work::add(30);
    governor.spend().unwrap();
    assert_eq!(governor.work(), 30);
    governor.spend().unwrap();
    assert_eq!(governor.work(), 30);
    work::add(21);
    assert_eq!(governor.spend(), Err(Exceeded::Work));
    assert_eq!(governor.work(), 51);
}

#[test]
fn work_counted_before_a_page_began_is_not_the_pages() {
    let mut governor = Governor::new(usize::MAX, 10);
    work::add(1_000);
    governor.begin();
    governor.spend().unwrap();
    assert_eq!(governor.work(), 0);
}
