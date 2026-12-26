use xunji::ghost::{Kind, MAPS, Plan, Point, Query};
use xunji::session::{Field, Ghost};

fn query(x: u16, y: u16) -> Query {
    Query {
        clue: Point::new(x, y),
        kind: Kind::Small,
        map: 0,
        cap: None,
        use_bias: true,
    }
}

#[test]
fn delimiters_and_malformed_inputs() {
    for s in [
        "１２３，４５",
        "(123 45)",
        "（123，45）",
        "123.45",
        "123， 45",
        "123/45",
        "【 123×45 】",
        "123,45",
    ] {
        assert_eq!(Point::parse(s), Ok(Point::new(123, 45)));
    }
    for bad in [
        "", "    ", "123", "(-1, 3)", "12.34,5", "1000 100", "一,二", "11,22,33", "-1 5", "0,,0",
        "+1 10", "9 9 9", "8 3x", "(90 60",
    ] {
        assert!(Point::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn edge_rules_and_fallback() {
    let small = Plan::make(query(49, 49), &[]).unwrap();
    assert_eq!(small.zones[0].direction(small.query.clue), "左下");
    assert_eq!(small.range.lo, Point::new(0, 0));
    let high = Plan::make(query(151, 151), &[]).unwrap();
    assert_eq!(high.zones[0].direction(high.query.clue), "右上");
    let king = Plan::make(
        Query {
            kind: Kind::King,
            ..query(185, 65)
        },
        &[],
    )
    .unwrap();
    assert_eq!(king.zones[0].direction(king.query.clue), "左下");
    let neutral = Plan::make(query(50, 150), &[]).unwrap();
    assert_eq!(neutral.zones[0].center(), Point::new(50, 150));
    let mut q = query(266, 113);
    q.map = 1;
    q.cap = Some(Point::new(630, 120));
    let plan = Plan::make(q, &[]).unwrap();
    assert_eq!(plan.zones[0].center(), Point::new(291, 88));
    assert_eq!(plan.range.hi, Point::new(316, 120));
    assert_eq!(plan.range.lo, Point::new(216, 63));
    assert!(!plan.record(Point::new(216, 120)).in_first);
    assert!(plan.record(Point::new(216, 120)).in_range);
    assert!(!plan.record(Point::new(495, 93)).in_range);
    q.use_bias = false;
    let raw = Plan::make(q, &[]).unwrap();
    assert_eq!(raw.range, plan.range);
    assert_ne!(raw.zones[0], plan.zones[0]);
}

#[test]
fn no_negative_or_phantom_intersections() {
    let mut q = query(680, 170);
    q.cap = Some(Point::new(630, 120));
    let p = Plan::make(q, &[]).unwrap();
    assert_eq!(p.zones.len(), 1);
    assert_eq!(p.range.cells(), 1);
    assert_eq!(p.zones[0].center(), Point::new(630, 120));
    q.clue.x = 681;
    assert!(Plan::make(q, &[]).is_err());
    q.map = MAPS.len();
    assert!(Plan::make(q, &[]).is_err());
    q.map = 1;
    q.clue = Point::new(0, 0);
    q.cap = Some(Point::new(0, 30));
    assert!(Plan::make(q, &[]).is_err());
    q.cap = None;
    assert_eq!(Plan::make(q, &[]).unwrap().range.lo, Point::new(0, 0));
}

#[test]
fn all_zones_form_an_exact_partition_even_when_clipped() {
    let mut checked = 0;
    for k in 0..10000u32 {
        let x = (k * 59 % 760) as u16;
        let y = (k * 17 % 225) as u16;
        let mut q = query(x, y);
        q.map = k as usize % MAPS.len();
        q.kind = if k % 4 == 0 { Kind::King } else { Kind::Small };
        q.use_bias = k % 5 != 2;
        if k % 3 != 0 {
            q.cap = Some(Point::new(630, 120));
        }
        let Ok(p) = Plan::make(q, &[]) else {
            assert!(q.cap.is_some() && (x > 680 || y > 170));
            continue;
        };
        checked += 1;
        assert!((1..=9).contains(&p.zones.len()));
        let mut count = 0;
        for (i, a) in p.zones.iter().enumerate() {
            assert!(a.contains(a.center()));
            assert!(p.range.contains(a.lo) && p.range.contains(a.hi));
            for b in &p.zones[i + 1..] {
                assert!(a.hi.x < b.lo.x || a.lo.x > b.hi.x || a.hi.y < b.lo.y || a.lo.y > b.hi.y);
            }
            count += a.cells();
        }
        assert_eq!(count, p.range.cells());
    }
    assert!(checked > 7000);
}

#[test]
fn recorded_bias_requires_nearby_confirmations_and_respects_map_and_kind() {
    let mut q = query(110, 110);
    q.map = 2;
    let base = Plan::make(q, &[]).unwrap();
    let samples: Vec<_> = (0..5)
        .map(|i| base.record(Point::new(80 + i, 140)))
        .collect();
    assert!(!Plan::make(q, &samples[..4]).unwrap().adjusted);
    let learned = Plan::make(q, &samples).unwrap();
    assert!(learned.adjusted);
    assert_eq!(learned.zones[0].direction(q.clue), "左上");
    assert_eq!(learned.range, base.range);
    for other in [
        Query {
            kind: Kind::King,
            ..q
        },
        Query { map: 1, ..q },
        Query {
            use_bias: false,
            ..q
        },
        Query {
            clue: Point::new(250, 220),
            ..q
        },
    ] {
        assert_eq!(Plan::make(other, &samples).unwrap().nearby, 0);
    }
}

#[test]
fn no_stale_result_after_invalid_input_or_new_round() {
    let mut app = Ghost::default();
    app.edit(Field::Clue, "oops".into());
    assert!(app.plan.is_none() && app.error.is_some());
    app.edit(Field::Clue, "260 100".into());
    app.edit(Field::Actual, "270 85".into());
    app.save();
    assert!(app.recorded.unwrap().in_first);
    app.save();
    assert_eq!(app.records.len(), 1);
    app.next();
    assert!(app.plan.is_none() && app.recorded.is_none());
    assert!(app.get(Field::Actual).is_empty());
    app.remove_last();
    assert!(app.records.is_empty());
    app.change(Kind::Small, 4, true);
    app.edit(Field::Limit, "110 188".into());
    app.change(Kind::Small, 1, true);
    assert_eq!(app.get(Field::Limit), "638, 118");
    app.change(Kind::Small, 4, true);
    assert_eq!(app.get(Field::Limit), "110 188");
}

#[test]
fn route_is_shortest_among_all_permutations_of_the_remaining_centers() {
    fn dist(a: Point, b: Point) -> u32 {
        (u64::from(a.distance2(b)) * 1_000_000).isqrt() as u32
    }
    fn brute(head: Point, rest: &mut [Point]) -> u32 {
        if rest.is_empty() {
            return 0;
        }
        let mut best = u32::MAX;
        for i in 0..rest.len() {
            rest.swap(i, 0);
            let v = rest[0];
            best = best.min(dist(head, v) + brute(v, &mut rest[1..]));
            rest.swap(i, 0);
        }
        best
    }
    for q in [
        query(100, 100),
        query(53, 77),
        query(32, 150),
        Query {
            cap: Some(Point::new(138, 121)),
            ..query(74, 80)
        },
    ] {
        let p = Plan::make(q, &[]).unwrap();
        let mut points: Vec<_> = p.zones.iter().map(|z| z.center()).collect();
        let total: u32 = points.windows(2).map(|p| dist(p[0], p[1])).sum();
        assert_eq!(total, brute(points[0], &mut points[1..]));
    }
}

#[test]
fn clipping_does_not_repeat_conflicting_directions() {
    let p = Plan::make(
        Query {
            map: 1,
            cap: Some(Point::new(630, 120)),
            ..query(655, 85)
        },
        &[],
    )
    .unwrap();
    assert_eq!(p.zones[0].direction(p.query.clue), "左下");
    assert!(!p.reason.contains("右下"));
    let p = Plan::make(query(999, 999), &[]).unwrap();
    assert_eq!(p.range.hi, Point::new(999, 999));
    let mut g = Ghost::default();
    g.edit(Field::Limit, "638 124".into());
    g.example();
    assert_eq!(g.get(Field::Limit), "638, 118");
    g.change(Kind::Small, 3, true);
    g.change(Kind::Small, 1, true);
    assert_eq!(g.get(Field::Limit), "638 124");
}
