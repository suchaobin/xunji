use xunji::{
    ghost::{Kind, Point},
    vision::{self, ClueRead, Image, Target},
};

fn read(s: &str, k: Kind) -> Result<ClueRead, &'static str> {
    vision::parse_panel(s, k)
}
fn want(k: Kind, m: usize, x: u16, y: u16) -> ClueRead {
    ClueRead {
        kind: Some(k),
        map: Some(m),
        point: Point::new(x, y),
    }
}

const SMALL: &str = "捉鬼\n钟馗抓鬼（第4个）：去大唐\n境外 508，43 处抓\n未时一刻冤魂。";
const KING: &str =
    "鬼王\n降服千年厉鬼（第5个）\n：去女娲神迹的90，\n123附近降服午时四刻怨\n气鬼王，剩余(37)分钟";
const OTHER: &str = "师门任务\n前往傲来国(99,16)找药师\n剩余（21）分钟";

#[test]
fn entire_tracking_column_including_high_dpi_fits_but_screen_sized_requests_do_not() {
    for (w, h) in [(240, 920), (385, 1440), (540, 2160)] {
        Target::Clue.check(w, h).unwrap();
        let data = vec![0; w * h * 4];
        assert!(Image::new(w, h, &data, false).is_some());
    }
    for (w, h) in [(1920, 1080), (1600, 2400), (768, 4500), (usize::MAX, 500)] {
        assert!(Target::Clue.check(w, h).is_err());
    }
}

#[test]
fn uses_ghost_section_only_and_respects_selected_type_in_either_order() {
    for (a, b) in [(SMALL, KING), (KING, SMALL)] {
        let t = format!("任务追踪\n{a}\n{OTHER}\n{b}\n活动提醒\n本日剩余 12:35");
        assert_eq!(
            read(&t, Kind::Small).unwrap(),
            want(Kind::Small, 1, 508, 43)
        );
        assert_eq!(read(&t, Kind::King).unwrap(), want(Kind::King, 18, 90, 123));
    }
    assert_eq!(
        read(&format!("{OTHER}\n{KING}"), Kind::Small).unwrap(),
        want(Kind::King, 18, 90, 123)
    );
    assert_eq!(
        read(&format!("{SMALL}\n{OTHER}"), Kind::King).unwrap(),
        want(Kind::Small, 1, 508, 43)
    );
}

#[test]
fn every_character_wrap_in_a_single_ghost_task_has_identical_meaning() {
    let content = "钟馗抓鬼（第3个）：去北俱芦洲的（１４７，８２）附近抓";
    for (i, _) in content.char_indices() {
        let text = format!("捉鬼\n{}\n{}\n申时四刻冤魂。", &content[..i], &content[i..]);
        assert_eq!(
            read(&text, Kind::Small).unwrap_or_else(|why| panic!("{text:?} {why}")),
            want(Kind::Small, 14, 147, 82),
            "{text}"
        );
    }
    assert_eq!(
        read(
            "鬼王\n降服千年厉鬼(第2个)\n去花果山的\n175，60附近，剩余(40)分钟",
            Kind::King
        )
        .unwrap(),
        want(Kind::King, 13, 175, 60)
    );
    assert_eq!(
        read("任务追踪\n捉鬼\n去长寿村\n9，7附近抓鬼", Kind::Small).unwrap(),
        want(Kind::Small, 4, 9, 7)
    );
}

#[test]
fn incomplete_tasks_clocks_and_unrelated_quests_cannot_supply_missing_digits() {
    for s in [
        "任务追踪\n当前追踪列表没有任务",
        OTHER,
        "任务追踪\n捉鬼\n钟馗抓鬼（第2个）\n去大唐境外\n师门任务\n建邺城 12，31",
        "捉鬼\n去傲来国 (18,\n鬼王\n42)附近",
        "捉鬼\n去傲来国\n剩余(12)分钟 17:21",
        "捉鬼\n去朱紫国(125,73)或者(89,14)附近",
        "捉鬼\n去傲来国(179,86)\n捉鬼\n去长寿村34,88附近",
        "任务追踪\n捉鬼\n前往麒麟山2O,44附近",
        "捉鬼\n去建邺城 123,\n\n23附近",
        "任务追踪\n百晓任务\n去长安城(222,172)找百晓星君",
        "任务追踪\n捉鬼\n第4个\n去大唐境外\n倒计时 12,30",
        "任务追踪\n捉鬼\n第4个\n去大唐境外\n\n普通寻人\n去天宫98，37",
        "任务追踪\n捉鬼\n第4个\n去大唐境外\n师门任务\n去天宫98，37",
        "任务追踪\n捉鬼\n第4个\n去大唐境外\n师门任务\n去天宫98，37\n鬼王\n去花果山175,60",
        "捉鬼\n去花果山的175，00附近",
        "捉鬼\n去大唐境外5.08.43附近",
    ] {
        assert!(read(s, Kind::Small).is_err(), "accepted {s:?}");
    }
}

#[test]
fn ocr_title_and_place_variations_are_local_to_the_detected_task() {
    for s in [
        "①任务追踪？\n鬼王。\n降服千年厉鬼（第5个）\n：去女神迹的90，123\n附近降服午时四刻精\n气鬼王，剩余（37）分钟",
        "任务追踪\n鬼王\n去女蜗神迹90.123附近\n\n去傲来国12,23",
    ] {
        assert_eq!(read(s, Kind::Small).unwrap(), want(Kind::King, 18, 90, 123));
    }
    assert_eq!(
        read(
            "师门任务\n去天宫(8,7)\n钟媚抓鬼（第个）：去\n大唐境外465.57附近\n抓未时一刻冤魂。",
            Kind::King
        )
        .unwrap(),
        want(Kind::Small, 1, 465, 57)
    );
    assert_eq!(
        read(
            "捉鬼\n钟馗抓鬼（第4个）：去\n大唐境外\n5\n08，4\n3附近",
            Kind::Small
        )
        .unwrap(),
        want(Kind::Small, 1, 508, 43)
    );
    assert_eq!(read("任务追踪？\n\n鬼王。\n降服千年厉鬼（第2个）\n：去花果山的175，60附\n近降服寅时四刻啖血鬼\n王，剩余（40）分钟\n\n地狱迷宫三层等。\n获得准确坐标）。\n鬼王有不同特点。",Kind::Small).unwrap(),want(Kind::King,13,175,60));
}

#[test]
fn a_tracker_pair_is_not_cut_short_by_sentence_punctuation_or_an_ideographic_zero() {
    for text in [
        "鬼王\n去花果山的175，\n6〇附近降服厉鬼",
        "鬼王\n降服千年厉鬼，第4个：去\n花果山的175.60附近，剩余（37）分钟",
        "鬼王\n去花果山，175，60，附近降服厉鬼",
        "鬼王\n去花果山，175．\n60附近降服厉鬼",
    ] {
        assert_eq!(
            read(text, Kind::King),
            Ok(want(Kind::King, 13, 175, 60)),
            "{text:?}"
        );
    }
    for text in [
        "丨任务追踪\n普通寻人\n去花果山的175，60",
        "①任务追踪？\n活动\n去花果山175，60附近",
        "鬼王\n去花果山17.5.60附近",
        "鬼王\n去花果山175.60附近或175,61附近",
        "鬼王\n去花果山175，，60附近",
        "鬼王\n去花果山，175，6O附近",
    ] {
        assert!(read(text, Kind::King).is_err(), "accepted {text:?}");
    }
}
