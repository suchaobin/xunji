use Side::*;
use xunji::board::{Board, Side, Square, squares};
use xunji::engine::{Preference, analyze};
use xunji::places::{Place, place};

fn sq(s: &str) -> Square {
    Square::parse(s).unwrap()
}

#[test]
fn standard_layout_and_places() {
    let b = Board::opening();
    assert_eq!(b.count(White), 2);
    assert_eq!(b.get(sq("d4")), Some(White));
    let legal: Vec<_> = squares(b.legal(White)).map(|s| s.to_string()).collect();
    assert_eq!(legal, ["E3", "F4", "C5", "D6"]);
    assert_eq!(b.play(White, sq("A1")), None);
    let next = b.play(White, sq("E3")).unwrap();
    assert_eq!(next.get(sq("E4")), Some(White));
    assert_eq!(next.count(White), 4);
    assert_eq!(next.count(Black), 1);
    assert!(next.play(Black, sq("E3")).is_none());
    assert_eq!(
        place(sq("C5")),
        Some(Place {
            map: "朱紫国",
            x: 36,
            y: 95
        })
    );
    assert_eq!(place(sq("H8")).unwrap().map, "建邺城");
    assert_eq!(squares(!0).filter(|s| place(*s).is_some()).count(), 60);
    for i in squares(!0) {
        assert_eq!(Square::parse(&i.to_string()), Some(i));
        assert_eq!(place(i).is_none(), b.get(i).is_some());
    }
    for bad in ["", "Z1", "A0", "A9", "@1", "a", "A12", "一二", "👀"] {
        assert!(Square::parse(bad).is_none());
    }
    assert!(Square::of(64).is_none());
    assert!(Square::at(7, 8).is_none());
    assert!(Board::from_bits(1, 1).is_none());
}

fn perft(b: Board, s: Side, d: u32) -> usize {
    if d == 0 {
        return 1;
    }
    let Some(actual) = b.to_play(s) else {
        return 1;
    };
    squares(b.legal(actual))
        .map(|at| perft(b.play(actual, at).unwrap(), actual.other(), d - 1))
        .sum()
}

#[test]
fn opening_move_tree_counts() {
    for (d, n) in [1, 4, 12, 56, 244, 1396, 8200, 55092]
        .into_iter()
        .enumerate()
    {
        assert_eq!(perft(Board::opening(), White, d as u32), n);
    }
}

/// 不使用位移传播，逐个邻格走直线，独立校验八方向翻子。
fn scan(b: Board, side: Side, p: Square) -> u64 {
    if b.get(p).is_some() {
        return 0;
    }
    let mut ans = 0;
    for dy in -1_i16..=1 {
        for dx in -1_i16..=1 {
            if (dx, dy) == (0, 0) {
                continue;
            }
            let (mut y, mut x) = (p.row() as i16 + dy, p.col() as i16 + dx);
            let mut line = 0;
            while (0..8).contains(&y) && (0..8).contains(&x) {
                let q = Square::at(y as u8, x as u8).unwrap();
                match b.get(q) {
                    None => break,
                    Some(s) if s == side => {
                        ans |= line;
                        break;
                    }
                    _ => line |= q.bit(),
                }
                y += dy;
                x += dx;
            }
        }
    }
    ans
}

fn draw(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state
}

#[test]
fn bitboards_agree_with_independent_coordinate_scan() {
    let mut state = 789;
    for _ in 0..512 {
        let white = draw(&mut state) & draw(&mut state);
        let black = draw(&mut state) & !white;
        let board = Board::from_bits(white, black).unwrap();
        for side in [White, Black] {
            let mut expected = 0;
            for pos in squares(!0) {
                let flip = scan(board, side, pos);
                assert_eq!(board.flips(side, pos), flip);
                if flip != 0 {
                    expected |= pos.bit();
                }
            }
            assert_eq!(board.legal(side), expected);
        }
    }
}

#[test]
fn flip_eight_rays_and_no_wrap() {
    let mut b = Board::default();
    for k in ["B2", "D2", "F2", "B4", "F4", "B6", "D6", "F6"] {
        b.set(sq(k), Some(White));
    }
    for k in ["C3", "D3", "E3", "C4", "E4", "C5", "D5", "E5"] {
        b.set(sq(k), Some(Black));
    }
    assert_eq!(b.flips(White, sq("D4")).count_ones(), 8);
    assert_eq!(b.play(White, sq("D4")).unwrap().to_play(Black), None);
    let b = Board::from_bits(sq("H1").bit(), sq("A2").bit()).unwrap();
    assert!(b.play(White, sq("B2")).is_none());
    assert_eq!(b.to_play(White), None);
}

fn random_end(state: &mut u64, n: u32) -> (Board, Side) {
    let (mut b, mut turn) = (Board::opening(), White);
    while b.empty() > n {
        let Some(side) = b.to_play(turn) else {
            break;
        };
        let moves = b.legal(side);
        let j = (draw(state) >> 32) % u64::from(moves.count_ones());
        let at = squares(moves).nth(j as usize).unwrap();
        b = b.play(side, at).unwrap();
        turn = side.other();
    }
    (b, b.to_play(turn).unwrap_or(turn))
}
fn exhaustive(b: Board, s: Side) -> i32 {
    let Some(actual) = b.to_play(s) else {
        return b.diff(s);
    };
    let best = squares(b.legal(actual))
        .map(|a| -exhaustive(b.play(actual, a).unwrap(), actual.other()))
        .max()
        .unwrap();
    if actual == s { best } else { -best }
}

#[test]
fn every_endgame_candidate_and_reply_matches_exhaustive_search() {
    let mut state = 1234;
    for n in (4..=8).cycle().take(25) {
        let (b, turn) = random_end(&mut state, n);
        if b.legal(turn) == 0 {
            continue;
        }
        let analysis = analyze(b, turn);
        assert!(analysis.exact);
        assert_eq!(analysis.choices.len(), b.legal(turn).count_ones() as usize);
        for c in &analysis.choices {
            let next = b.play(turn, c.at).unwrap();
            let exp = -exhaustive(next, turn.other());
            assert_eq!(c.exact_margin(), exp);
            if let Some(response) = c.reply {
                let replied = next.play(turn.other(), response).unwrap();
                assert_eq!(exp, exhaustive(replied, turn));
            } else {
                assert_eq!(next.legal(turn.other()), 0);
            }
        }
        let best = exhaustive(b, turn);
        assert_eq!(analysis.choices[0].exact_margin(), best);
        for pref in [
            Preference::Travel,
            Preference::Treasure,
            Preference::Position,
        ] {
            let sorted = analysis.ranked(turn, pref, analysis.choices.last().unwrap().at.bit());
            assert_eq!(sorted[0].score.signum(), best.signum());
        }
    }
}

#[test]
fn opening_ties_respect_manual_preference() {
    let a = analyze(Board::opening(), White);
    assert!(a.depth >= 2 && a.nodes <= 82_000);
    assert_eq!(a.choices.len(), 4);
    assert!(a.choices.iter().all(|c| c.score == a.choices[0].score));
    assert_eq!(a.ranked(White, Preference::Travel, 0)[0].at, sq("C5"));
    assert_eq!(
        a.ranked(White, Preference::Treasure, sq("F4").bit())[0].at,
        sq("F4")
    );
    for c in a.choices {
        assert!(
            Board::opening()
                .play(White, c.at)
                .unwrap()
                .play(Black, c.reply.unwrap())
                .is_some()
        );
    }
}

#[test]
fn passes_and_early_finish() {
    let b = Board::from_bits(sq("A1").bit(), sq("B1").bit()).unwrap();
    assert_eq!(b.to_play(Black), Some(White));
    assert!(analyze(b, Black).choices.is_empty());
    let next = b.play(White, sq("C1")).unwrap();
    assert!(next.empty() > 0);
    assert_eq!(next.to_play(Black), None);
}
