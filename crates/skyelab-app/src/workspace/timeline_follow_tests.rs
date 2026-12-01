use super::{Frame, Glide, Step, Target, reveal_delta};
use std::time::{Duration, Instant};

fn frame(top: f32, rest: f32, at: Instant) -> Frame {
    Frame {
        top,
        rest,
        viewport: 600.,
        now: at,
        reduce_motion: false,
        keep_following: false,
        moved: true,
    }
}

/// Runs a glide from `top` toward `rest` at 60 Hz; the tops it visits, the last one where it arrived.
fn run(g: &mut Glide, mut top: f32, rest: f32) -> Vec<f32> {
    let t0 = Instant::now();
    let mut tops = vec![top];
    for n in 1..200 {
        match g.step(frame(top, rest, t0 + Duration::from_millis(16 * n))) {
            Step::Move(d) => top += d,
            Step::Rest(d) => {
                tops.push(top + d);
                return tops;
            }
            Step::Idle => return tops,
        }
        tops.push(top);
    }
    panic!("never arrived: {tops:?}");
}

#[test]
fn a_glide_to_the_end_eases_there_without_overshoot() {
    let mut g = Glide::default();
    g.start(Target::End);
    let tops = run(&mut g, 0., 300.);
    assert!(tops.len() >= 6, "{tops:?}");
    assert_eq!(*tops.last().expect("tops"), 300.);
    for w in tops.windows(2) {
        assert!(w[1] >= w[0], "went back: {tops:?}");
        assert!(w[1] <= 300., "overshot: {tops:?}");
        let left = 300. - w[0];
        if left > 8. {
            assert!(
                w[1] - w[0] <= left * 0.6,
                "a frame covered most of the way: {tops:?}"
            );
        }
    }
    assert!(
        !g.is_active(),
        "a glide with no turn running ends at the end"
    );
    assert_eq!(g.step(frame(300., 300., Instant::now())), Step::Idle);
}

#[test]
fn while_a_turn_runs_a_glide_stays_on_the_end_and_moves_on_when_it_grows() {
    let mut g = Glide::default();
    g.start(Target::End);
    let t0 = Instant::now();
    let mut f = frame(300., 300., t0);
    f.keep_following = true;
    assert_eq!(g.step(f), Step::Rest(0.));
    assert!(g.follows_end(), "left the end");
    f.rest = 340.;
    f.now = t0 + Duration::from_millis(16);
    let Step::Move(d) = g.step(f) else {
        panic!("didn't move on")
    };
    assert!(d > 0. && d < 40. * 0.6, "moved {d}");
}

#[test]
fn reduce_motion_arrives_in_one_step() {
    let mut g = Glide::default();
    g.start(Target::End);
    let mut f = frame(0., 300., Instant::now());
    f.reduce_motion = true;
    assert_eq!(g.step(f), Step::Rest(300.));
    assert!(!g.is_active());
}

#[test]
fn the_list_moving_up_from_where_the_glide_left_it_stops_the_glide() {
    let mut g = Glide::default();
    g.start(Target::End);
    let t0 = Instant::now();
    let Step::Move(d) = g.step(frame(0., 300., t0)) else {
        panic!("no move")
    };
    // The user wheels up 40 px before the next frame.
    assert_eq!(
        g.step(frame(d - 40., 300., t0 + Duration::from_millis(16))),
        Step::Idle
    );
    assert!(!g.is_active());
}

#[test]
fn rows_getting_shorter_under_the_glide_are_no_scroll_up() {
    let t0 = Instant::now();
    let start = || {
        let mut g = Glide::default();
        g.start(Target::End);
        let Step::Move(d) = g.step(frame(0., 300., t0)) else {
            panic!("no move")
        };
        (g, d)
    };
    let next = t0 + Duration::from_millis(16);
    // A tall row above the reader laid out 200 px shorter while the reply grew 50: the list's row and offset are
    // where the glide left them.
    let (mut g, d) = start();
    let above = Frame {
        moved: false,
        ..frame(d - 200., 150., next)
    };
    assert_ne!(g.step(above), Step::Idle, "a row above read as a scroll up");
    // The reply laid out shorter than the list's top: the list is clamped to its nearer end.
    let (mut g, d) = start();
    assert_ne!(
        g.step(frame(d - 40., d - 40., next)),
        Step::Idle,
        "a clamp read as a scroll up"
    );
    assert!(
        !g.is_active(),
        "the glide ends there, handing the end to the tail follow"
    );
}

#[test]
fn a_far_end_jumps_to_a_viewport_away_first() {
    let mut g = Glide::default();
    g.start(Target::End);
    let Step::Move(d) = g.step(frame(0., 10_000., Instant::now())) else {
        panic!("no move")
    };
    assert!(d >= 10_000. - 600. - 1., "walked a far end: moved {d}");
    assert!(d < 10_000., "jumped all the way");
}

#[test]
fn the_end_moving_on_keeps_the_glide_going_from_its_speed() {
    let mut g = Glide::default();
    g.start(Target::End);
    let t0 = Instant::now();
    let mut top = 0.;
    for n in 1..5 {
        if let Step::Move(d) = g.step(frame(top, 100., t0 + Duration::from_millis(16 * n))) {
            top += d;
        }
    }
    // The end grows by a line: the next step keeps moving forward, by no more than 60% of the way left.
    let Step::Move(d) = g.step(frame(top, 130., t0 + Duration::from_millis(80))) else {
        panic!("stopped")
    };
    assert!(
        d > 0. && d <= (130. - top) * 0.6,
        "moved {d} of {}",
        130. - top
    );
}

#[test]
fn a_set_top_glide_stops_there_not_at_the_end() {
    let mut g = Glide::default();
    g.start(Target::Top(120.));
    let tops = run(&mut g, 0., 900.);
    assert_eq!(*tops.last().expect("tops"), 120.);
}

#[test]
fn a_set_top_past_the_end_stops_at_the_end() {
    let mut g = Glide::default();
    g.start(Target::Top(2_000.));
    let tops = run(&mut g, 0., 300.);
    assert_eq!(*tops.last().expect("tops"), 300.);
}

#[test]
fn reveal_brings_the_bottom_in_without_losing_the_top() {
    // Already in view.
    assert_eq!(reveal_delta((100., 300.), (0., 600.)), 0.);
    // Bottom 200 below: scroll 200.
    assert_eq!(reveal_delta((300., 800.), (0., 600.)), 200.);
    // Taller than the view: stop with its top at the view's top.
    assert_eq!(reveal_delta((400., 1_400.), (0., 600.)), 400.);
    // Its top already above the view: nothing.
    assert_eq!(reveal_delta((-50., 900.), (0., 600.)), 0.);
}
