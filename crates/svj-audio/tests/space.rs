//! The listener through its public surface. Measured quality lives in tools/check_space.py; these
//! are the facts that must hold on every commit.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use svj_audio::space::{bands::BLOCK, Feed, Space};
use svj_core::glam::Vec3;
use svj_core::ControlState;

thread_local! { static ALLOCATIONS: Cell<usize> = const { Cell::new(0) }; }
struct Counting;
// SAFETY: forwards to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.set(ALLOCATIONS.get() + 1);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        System.dealloc(p, layout);
    }
}
#[global_allocator]
static COUNTING: Counting = Counting;

fn standing(at: Vec3, looking_at: Vec3) -> ControlState {
    ControlState {
        master_volume: [1.0],
        room_amount: [1.0],
        listener_pos: at.to_array(),
        listener_forward: (looking_at - at).normalize().to_array(),
        ..Default::default()
    }
}

/// Noise on every source.
fn roar(seed: &mut u32) -> Feed {
    let mut feed = Feed::SILENT;
    let mut noise = |x: &mut [f32; BLOCK]| {
        for v in x {
            *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *v = *seed as i32 as f32 / 2_147_483_648.0 * 0.05;
        }
    };
    feed.tail.iter_mut().chain(&mut feed.intake).for_each(&mut noise);
    noise(&mut feed.bay);
    noise(&mut feed.tunnel);
    feed
}

/// Energy per ear over `blocks` blocks of noise.
fn energy(space: &mut Space, c: &ControlState, blocks: usize, feed: impl Fn(Feed) -> Feed) -> [f64; 2] {
    let mut seed = 7;
    let mut sum = [0.0f64; 2];
    let (mut l, mut r) = ([0.0; BLOCK], [0.0; BLOCK]);
    for _ in 0..blocks {
        space.render(&feed(roar(&mut seed)), c, &mut l, &mut r);
        for (s, x) in sum.iter_mut().zip([&l, &r]) {
            *s += x.iter().map(|v| (v * v) as f64).sum::<f64>();
        }
    }
    sum
}

/// `+X` is the car's left. The left scoop is judged from the left of the car, where it is in plain
/// view: across the car the body takes its treble, and low notes differ little between the ears.
#[test]
fn left_is_left_and_turning_round_swaps_it() {
    let side = |x: f32, pick: fn(Feed) -> Feed| {
        let at = Vec3::new(x, 1.4, -0.7);
        [Vec3::Z, Vec3::NEG_Z].map(|ahead| energy(&mut Space::new(48_000.0), &standing(at, at + ahead), 200, pick))
    };
    let bay = |f: Feed| Feed { bay: f.bay, ..Feed::SILENT };
    let scoop = |f: Feed| Feed { intake: [f.intake[0], [0.0; BLOCK]], ..Feed::SILENT };
    let [ahead, back] = side(-1.0, bay);
    assert!(ahead[0] > 1.5 * ahead[1], "right of the car, looking forward, the bay is on the left: {ahead:?}");
    assert!(back[1] > 1.5 * back[0], "looking back {back:?}");
    let [ahead, back] = side(2.5, scoop);
    assert!(ahead[1] > 5.0 * ahead[0], "left of the car, looking forward, its left scoop is on the right: {ahead:?}");
    assert!(back[0] > 5.0 * back[1], "looking back {back:?}");
    let [hidden, _] = side(-2.5, scoop);
    assert!(ahead[1] > 5.0 * (hidden[0] + hidden[1]), "the body hides it from the other side: {hidden:?}");
}

#[test]
fn never_allocates_whatever_the_listener_does() {
    let mut space = Space::new(48_000.0);
    let mut c = standing(Vec3::new(1.0, 1.5, -5.0), Vec3::ZERO);
    let mut seed = 3;
    let (mut l, mut r) = ([0.0; BLOCK], [0.0; BLOCK]);
    let feed = roar(&mut seed);
    let before = ALLOCATIONS.get();
    for i in 0..600 {
        match i {
            100 => c.listener_pos = [3.0, 1.2, 6.0],
            200 => (c.in_cabin, c.listener_pos) = ([1.0], [0.37, 0.94, -0.12]),
            300 => (c.door, c.engine_deck) = ([1.0; 2], [1.0]),
            400 => (c.audio_output, c.room_amount) = ([1], [0.0]),
            500 => c.in_cabin = [0.0],
            _ => {}
        }
        let n = if i % 7 == 0 { 37 } else { BLOCK };
        space.render(&feed, &c, &mut l[..n], &mut r[..n]);
        assert!(l[..n].iter().chain(&r[..n]).all(|v| v.abs() < 1.0));
    }
    assert_eq!(ALLOCATIONS.get(), before);
}

/// Places a camera can reach but a head cannot: inside parts, under the floor, through a wall,
/// straight above, and a direction of zero length.
#[test]
fn stays_finite_in_impossible_places() {
    let tip = svj_core::hardpoints::TAILPIPE_L;
    for at in [tip, Vec3::new(0.0, 0.4, 0.0), Vec3::new(0.0, -1.0, 0.0), Vec3::new(40.0, 30.0, -40.0), Vec3::new(0.0, 11.5, 0.03)] {
        for forward in [Vec3::NEG_Y, Vec3::Y, Vec3::ZERO, Vec3::X] {
            let c = ControlState { listener_forward: forward.to_array(), ..standing(at, at + Vec3::Z) };
            let sum = energy(&mut Space::new(48_000.0), &c, 40, |f| f);
            assert!(sum.iter().all(|v| v.is_finite() && *v > 0.0), "{at} {forward}: {sum:?}");
        }
    }
}

#[test]
fn settles_to_silence() {
    let mut space = Space::new(48_000.0);
    let c = standing(Vec3::new(1.0, 1.5, -5.0), Vec3::ZERO);
    energy(&mut space, &c, 100, |f| f);
    energy(&mut space, &c, 3000, |_| Feed::SILENT);
    let rest = energy(&mut space, &c, 10, |_| Feed::SILENT);
    assert!(rest[0] + rest[1] < 1e-8, "{rest:?}");
}
