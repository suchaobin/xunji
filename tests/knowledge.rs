use xunji::quiz::{self, Mode, Quiz};
use xunji::vision::{Image, Target};

#[test]
fn choice_prompts_show_reference_sets_and_unknowns_abstain() {
    let mut q = Quiz::default();
    for (query, expected) in [
        ("下面哪项不属于龙宫的门派法术？", "龙卷雨击"),
        ("下列技能中哪一个是大唐官府的技能", "为官之道"),
        ("下列哪项不是古代四大发明之一？", "造纸术"),
        ("以下哪个人不属于唐宋八大家", "苏辙"),
        ("下列哪一项不属于君子六艺？", "御"),
        ("下面哪个不属于辅助技能？", "冥想"),
    ] {
        q.edit(query);
        assert!(
            q.current().is_some_and(|e| e.answer.contains(expected)),
            "{query} -> {:?}",
            q.current()
        );
        if query.contains('不') {
            assert!(!q.reliable());
        }
    }
    for query in [
        "红宝石的价格是多少",
        "今天的最高气温是多少摄氏度",
        "神秘果现在售价多少",
        "青铜机器人维修费多少钱",
    ] {
        q.edit(query);
        assert!(q.current().is_none(), "{query} -> {:?}", q.current());
    }
    for (s, want) in [
        ("山西省会", "太原"),
        ("陕西省会", "西安"),
        ("四川简称", "川或蜀"),
        ("长安是现在哪个城市", "西安"),
        ("建业现在哪里", "南京"),
        ("火克什么", "金"),
        ("什么克火", "水"),
        ("龙宫克制哪个门派", "盘丝洞"),
        ("哪个门派克制龙宫", "大唐官府"),
        ("龙宫被哪个门派克制", "大唐官府"),
    ] {
        q.edit(s);
        assert_eq!(q.current().map(|e| e.answer.as_str()), Some(want), "{s}");
    }
}

#[test]
fn desktop_has_separate_query_and_clears_stale_readings() {
    use xunji::{
        quiz::Question,
        scanner::ResultData,
        session::{App, Field, Page},
        ui::{Action, desktop},
    };
    let mut app = App::default();
    let ghost = app.ghost.get(Field::Clue).to_owned();
    let jump = Action::Page(Page::Quiz);
    assert!(desktop(&app, false).index(jump).is_some());
    app.activate(jump);
    assert_eq!(app.target(), Some(Target::Question));
    assert!(
        desktop(&app, false)
            .index(Action::Input(Field::Query))
            .is_some()
    );
    app.manual_edit(Field::Query, "乡试第一名".into());
    assert_eq!(app.quiz.current().unwrap().answer, "解元");
    assert_eq!(app.ghost.get(Field::Clue), ghost);
    app.activate(Action::Scan);
    assert!(desktop(&app, false).index(Action::Pick(true)).is_some());
    app.activate(Action::Pick(true));
    app.scan.begin();
    let r = ResultData::Question(Question::new("殿试第一名"));
    app.observe(Ok(r));
    assert!(app.quiz.current().is_none());
    app.observe(Ok(r));
    assert_eq!(app.quiz.current().unwrap().answer, "状元");
    app.observe(Err("遮挡"));
    assert!(app.quiz.current().is_none());
    assert!(!app.scan.has_reading());
    app.observe(Ok(r));
    app.observe(Ok(r));
    assert_eq!(app.quiz.current().unwrap().answer, "状元");
    app.activate(Action::QuizMode(Mode::Skill));
    assert!(!app.scan.running() && app.quiz.current().is_none());
    assert_eq!(app.target(), Some(Target::Skill));
    app.activate(Action::QuizExample(0));
    assert_eq!(app.quiz.current().unwrap().answer, "横扫千军");
    app.activate(Action::Scan);
    app.activate(Action::Pick(false));
    app.scan.begin();
    app.observe(Ok(r));
    assert!(app.quiz.current().is_none());
    assert!(!app.scan.running());
    app.activate(Action::Page(Page::Ghost));
    assert_eq!(app.ghost.get(Field::Clue), ghost);
}

#[test]
fn short_queries_multiline_questions_and_direction() {
    let mut quiz = Quiz::default();
    for (query, answer) in [
        ("第１２题  我国古代“弱冠”\n是指男子多少岁？", "20岁"),
        ("名著《西游记》的作者是哪一位？", "吴承恩"),
        ("诗仙", "李白"),
        ("科举考试中乡试的第一名被称为什么？", "解元"),
        ("会试 第一名", "会元"),
        ("殿试第一名", "状元"),
        ("“海内存知己”的下一句是什么", "天涯若比邻"),
        ("“天涯若比邻”的上一句", "海内存知己"),
        ("《静夜思》的作者是？ A. 杜甫 B. 李白 C. 白居易", "李白"),
        ("请问游戏中大唐官府的师傅是哪一位？", "程咬金"),
        ("横扫千军是哪个门派的法术", "大唐官府"),
        ("在战斗中可以查看怪物气血的物品叫做什么？", "洞冥草"),
        ("唐僧的大徒弟叫什么？", "孙悟空"),
    ] {
        quiz.edit(query);
        assert_eq!(
            quiz.current().map(|e| e.answer.as_str()),
            Some(answer),
            "{query}"
        );
    }
}
#[test]
fn unrelated_ambiguous_and_negative_questions_have_no_decisive_answer() {
    let mut quiz = Quiz::default();
    for q in [
        "",
        "是",
        "   。 ，",
        "随机没有出现的飞船口令",
        "以下哪项不属于唐宋八大家",
        "谁是作者",
        "第一名",
        "如下哪项是错误的",
        "月球的邮政编码是多少",
    ] {
        quiz.edit(q);
        assert!(!quiz.reliable(), "{q}");
    }
    quiz.edit("诗仙");
    assert!(quiz.current().is_some());
    quiz.edit(" ！？ ");
    assert!(quiz.current().is_none());
    quiz.edit("李白");
    assert!(quiz.results.len() >= 5);
    quiz.select(3);
    assert_eq!(quiz.selected, 3);
    quiz.edit("诗圣");
    assert_eq!(quiz.selected, 0);
    assert_eq!(quiz.current().unwrap().answer, "杜甫");
}
#[test]
fn reference_table_is_local_and_searchable_in_both_directions() {
    assert!(quiz::count(Mode::Exam) >= 500);
    assert!(quiz::count(Mode::Skill) >= 400);
    let mut q = Quiz::default();
    q.edit("弱冠");
    q.switch(Mode::Skill);
    assert!(q.current().is_none());
    for (name, group) in [
        ("横扫千军", "大唐官府"),
        ("为官之道", "大唐官府"),
        ("龙卷雨击", "龙宫"),
        ("当头一棒", "花果山"),
        ("乾坤借速", "坐骑技能"),
        ("奇门遁甲", "剧情技能"),
        ("强身术", "辅助技能"),
    ] {
        q.edit(name);
        let entry = q.current().unwrap();
        assert_eq!(entry.answer, name);
        assert!(entry.question.contains(group));
    }
    q.edit("大唐官府");
    assert!(q.results.len() >= 10);
    q.edit("破釜沉舟");
    assert!(q.results.len() >= 2);
    q.switch(Mode::Exam);
    assert!(q.current().is_none());
}
#[test]
fn blank_or_unrelated_images_do_not_turn_into_answers() {
    for &(w, h) in &[(42, 42), (64, 64), (150, 150)] {
        let mut b = vec![100u8; 4 * w * h];
        assert!(quiz::recognize(Image::new(w, h, &b, false).unwrap()).is_err());
        for (i, v) in b.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            if (i / w + i % w) % 3 == 0 {
                v[0] = 240;
                v[1] = 20;
            }
        }
        assert!(quiz::recognize(Image::new(w, h, &b, true).unwrap()).is_err());
    }
    assert!(Target::Skill.check(42, 45).is_ok());
    assert!(Target::Skill.check(320, 80).is_err());
    assert!(Target::Question.check(320, 80).is_ok());
    assert!(Target::Question.check(1600, 900).is_err());
}
