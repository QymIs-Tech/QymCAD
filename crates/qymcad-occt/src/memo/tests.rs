//! THE MEMORY OF BLENDS IS BOUNDED BY BYTES: outcomes kept past [`HELD_BYTES`] of their inputs let the oldest go, an
//! input heavier than the whole budget is not kept at all, a stop is never kept, and an outcome kept again stands once,
//! as the newest.

use qymcad_kernel_port::RefusalReason;

use super::{BlendMemo, HELD_BYTES, MemoKey, weight};
use crate::bridge::{Context, Lanes, Refused};

/// A key whose input weighs `bytes`, its first byte `tag` so keys of one size stand apart.
fn key_of(tag: u8, bytes: usize) -> MemoKey {
    let mut input = vec![0_u8; bytes];
    if let Some(first) = input.first_mut() {
        *first = tag;
    }
    MemoKey::of_input(input)
}

/// A refusal that is no stop.
fn refused() -> Refused {
    Refused::of(RefusalReason::NeedsSourceBody, "memo check")
}

#[test]
fn past_its_bytes_the_memory_lets_the_oldest_go_and_keeps_the_newest() {
    let cx = Context::new(Lanes::OneThread);
    let mut memo = BlendMemo::default();
    // five inputs of a fifth of the budget's input each weigh two fifths of it apiece: two and a half of them fill it
    let each = HELD_BYTES / 5;
    let keys: Vec<MemoKey> = (0..5_u8).map(|tag| key_of(tag, each)).collect();
    assert!(weight(&keys[0]) * 3 > HELD_BYTES, "GUARD: three of the keys weigh more than the budget");
    for key in &keys {
        memo.keep(&cx, key.clone(), &Err(refused()));
    }
    let found: Vec<bool> = keys.iter().map(|key| memo.find(&cx, key).is_some()).collect();
    assert_eq!(found, [false, false, false, true, true], "the oldest let go, the two newest kept");
}

#[test]
fn an_input_heavier_than_the_whole_budget_is_not_kept() {
    let cx = Context::new(Lanes::OneThread);
    let mut memo = BlendMemo::default();
    let heavy = key_of(1, HELD_BYTES);
    assert!(weight(&heavy) > HELD_BYTES, "GUARD: the key weighs more than the budget");
    memo.keep(&cx, heavy.clone(), &Err(refused()));
    assert!(memo.find(&cx, &heavy).is_none(), "an input heavier than the budget was kept");
}

#[test]
fn a_stop_is_never_kept() {
    let cx = Context::new(Lanes::OneThread);
    let mut memo = BlendMemo::default();
    let key = key_of(2, 16);
    memo.keep(&cx, key.clone(), &Err(Refused::of(RefusalReason::Stopped, "memo check")));
    assert!(memo.find(&cx, &key).is_none(), "a stop was kept as an outcome");
    memo.keep(&cx, key.clone(), &Err(refused()));
    assert!(memo.find(&cx, &key).is_some(), "GUARD: a refusal that is no stop is kept");
}

#[test]
fn an_outcome_kept_again_stands_once_as_the_newest() {
    // inputs of a fifth of the budget weigh two fifths of it: two fit, three do not; the first kept again stands once,
    // so a third lets the second go - the oldest now - and keeps the first
    let cx = Context::new(Lanes::OneThread);
    let mut memo = BlendMemo::default();
    let each = HELD_BYTES / 5;
    let [first, second, third] = [0_u8, 1, 2].map(|tag| key_of(tag, each));
    memo.keep(&cx, first.clone(), &Err(refused()));
    memo.keep(&cx, second.clone(), &Err(refused()));
    memo.keep(&cx, first.clone(), &Err(refused()));
    assert_eq!(memo.kept.len(), 2, "an outcome kept again stands twice");
    memo.keep(&cx, third.clone(), &Err(refused()));
    let found = [&first, &second, &third].map(|key| memo.find(&cx, key).is_some());
    assert_eq!(found, [true, false, true], "the outcome kept again is not the newest");
}
