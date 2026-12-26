//! 桌面答题页。输入框只同步本程序的 EDIT 控件，右侧始终显示当前条目的出处或题意。
use super::*;
use crate::quiz::{Mode as Topic, count};

const ROWS: usize = 4;

fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_owned();
    }
    s.chars().take(n - 1).chain(['…']).collect()
}

// 中文并列项按完整名称分行，避免把技能名拆开或让顿号落在行首。
fn name_rows(s: &str, limit: usize) -> Vec<String> {
    let mut result = Vec::new();
    let mut line = String::new();
    for part in s.split('、') {
        if !line.is_empty() {
            if line.chars().count() + part.chars().count() < limit {
                line.push('、');
            } else {
                result.push(std::mem::take(&mut line));
            }
        }
        line.push_str(part);
    }
    result.push(line);
    result
}

fn lines(f: &mut Frame, r: Rect, s: &str, px: i32, col: Color) {
    let per = (r.w / (px + 1)).max(1) as usize;
    let max = (r.h / (px + 8)).max(1) as usize;
    let text = short(s, per * max);
    for (i, chunk) in text.chars().collect::<Vec<_>>().chunks(per).enumerate() {
        f.left(
            rect(r.x, r.y + i as i32 * (px + 8), r.w, px + 8),
            chunk.iter().collect::<String>(),
            px,
            col,
        );
    }
}

fn corners(f: &mut Frame, r: Rect) {
    for (x, y, dx, dy) in [
        (r.x, r.y, 1, 1),
        (r.right(), r.y, -1, 1),
        (r.x, r.bottom(), 1, -1),
        (r.right(), r.bottom(), -1, -1),
    ] {
        f.rule(x, y, x + dx * 13, y, 3, SUN);
        f.rule(x, y, x, y + dy * 13, 3, SUN);
    }
}

pub(super) fn sample(f: &mut Frame, r: Rect, skill: bool) {
    f.fill(r, 12, NAVY);
    let x = r.cx();
    let y = r.cy();
    if skill {
        let x = x - 91;
        let tile = rect(x - 33, y - 33, 66, 66);
        f.outline(tile, 6, 2, 0x63b8a4, 0x225c59);
        // 原创示意图，与游戏内图标无关。
        for d in [-1, 1] {
            f.rule(x, y - 22, x + d * 18, y + 2, 3, MINT);
            f.rule(x + d * 18, y + 2, x, y + 20, 3, MINT);
            f.rule(x, y - 10, x + d * 9, y + 2, 2, SUN);
            f.rule(x + d * 9, y + 2, x, y + 10, 2, SUN);
        }
        corners(f, tile.inset(-6));
        f.strong(rect(x + 65, y - 32, 190, 31), "只框一个图标", 18, WHITE);
        f.left(
            rect(x + 65, y + 1, 184, 30),
            "沿着方形图标四边拖选",
            14,
            MINT,
        );
    } else {
        let bx = rect(x - 132, y - 40, 264, 80);
        f.fill(bx, 6, 0x1f5058);
        corners(f, bx);
        f.left(
            rect(bx.x + 19, bx.y + 10, 222, 30),
            "科举考试中，乡试的",
            17,
            WHITE,
        );
        f.left(
            rect(bx.x + 19, bx.y + 39, 226, 30),
            "第一名被称为什么？",
            17,
            WHITE,
        );
    }
}

fn row(f: &mut Frame, r: Rect, action: Action, category: &str, label: &str, on: bool) {
    let p = f.colors;
    f.outline(
        r,
        8,
        1,
        if on { p.jade } else { p.line },
        if on { p.soft } else { p.panel },
    );
    let tag = rect(r.x + 8, r.y + 8, 69, r.h - 16);
    f.fill(tag, 5, if on { p.panel } else { p.sub });
    f.center(tag, category, 13, if on { p.jade } else { p.muted });
    f.left(
        rect(r.x + 88, r.y, r.w - 120, r.h),
        short(label, 19),
        15,
        if on { p.jade } else { p.ink },
    );
    let (x, y) = (r.right() - 18, r.cy());
    for d in [-1, 1] {
        f.rule(
            x - 3,
            y + d * 5,
            x + 2,
            y,
            2,
            if on { p.jade } else { p.border },
        );
    }
    f.mark(r, action, format!("{category}  {label}"), on);
}

pub(super) fn view(f: &mut Frame, app: &App, a: Rect, b: Rect) {
    let p = f.colors;
    let q = &app.quiz;
    let skill = q.mode == Topic::Skill;
    let (x, y, w) = (a.x + 20, a.y, a.w - 40);
    f.panel(a);
    f.heading(x, y + 16, 174, "答题知识库");
    let count = count(q.mode);
    let unit = if skill {
        "条图标记录"
    } else {
        "条问答"
    };
    f.right(
        rect(x + 178, y + 16, w - 178, 30),
        format!("本地收录  {count} {unit}"),
        14,
        p.muted,
    );
    let half = (w - 8) / 2;
    for (i, (mode, name)) in [(Topic::Exam, "科举问答"), (Topic::Skill, "教师节看图说话")]
        .into_iter()
        .enumerate()
    {
        f.button(
            rect(x + i as i32 * (half + 8), y + 59, half, 42),
            Action::QuizMode(mode),
            name,
            if mode == q.mode {
                Style::Primary
            } else {
                Style::Quiet
            },
        );
    }
    f.strong(
        rect(x, y + 115, 212, 26),
        if skill {
            "技能名或门派"
        } else {
            "题干或关键词"
        },
        15,
        p.ink,
    );
    f.right(
        rect(x + 212, y + 115, w - 212, 26),
        "输入后自动查询",
        13,
        p.muted,
    );
    f.field(
        rect(x, y + 149, w - 76, 44),
        Field::Query,
        &q.query,
        if skill {
            "例如  横扫千军"
        } else {
            "输入关键词或粘贴题干"
        },
        false,
    );
    f.button(
        rect(x + w - 68, y + 149, 68, 44),
        Action::QuizClear,
        "清空",
        Style::Quiet,
    );
    for (i, &s) in q.mode.examples()[..3].iter().enumerate() {
        f.button(
            rect(x + i as i32 * 144, y + 205, 138, 34),
            Action::QuizExample(i),
            s,
            Style::Quiet,
        );
    }
    f.rule(x, y + 254, x + w, y + 254, 1, p.line);
    let idle = q.query.trim().is_empty() && !q.visual;
    let waiting = app.scan.running() && !app.scan.has_reading();
    let n = q.results.len();
    let page = q.selected / ROWS;
    let caption = if waiting {
        "等待识别"
    } else if idle {
        if skill {
            "按分类查找"
        } else {
            "试试这些题目"
        }
    } else if q.visual {
        "图标候选"
    } else {
        "相关条目"
    };
    f.strong(rect(x, y + 267, 152, 34), caption, 16, p.ink);
    if n > ROWS {
        let pages = n.div_ceil(ROWS);
        f.right(
            rect(x + 135, y + 267, w - 287, 34),
            format!("{} / {} 页", page + 1, pages),
            14,
            p.muted,
        );
        f.button(
            rect(x + w - 140, y + 267, 66, 34),
            Action::QuizSelect(page.saturating_sub(1) * ROWS),
            "上一页",
            if page > 0 {
                Style::Outline
            } else {
                Style::Disabled
            },
        );
        f.button(
            rect(x + w - 66, y + 267, 66, 34),
            Action::QuizSelect((page + 1) * ROWS),
            "下一页",
            if page + 1 < pages {
                Style::Outline
            } else {
                Style::Disabled
            },
        );
    } else if !waiting {
        f.right(
            rect(x + 154, y + 267, w - 154, 34),
            if idle {
                "点选即可查询".into()
            } else {
                format!("共 {n} 条")
            },
            14,
            p.muted,
        );
    }
    if waiting || (!idle && n == 0) {
        f.fill(rect(x, y + 316, w, 208), 10, p.sub);
        f.center(
            rect(x + 8, y + 379, w - 16, 34),
            if waiting {
                "正在等待清晰画面"
            } else {
                "未找到相关条目"
            },
            18,
            p.ink,
        );
        let help = if waiting {
            "请让选区保持可见"
        } else if skill {
            "可试试门派名或技能名中的两个字"
        } else {
            "试着保留人名、地名或诗句中的几个字"
        };
        f.center(rect(x + 8, y + 421, w - 16, 30), help, 14, p.muted);
    } else {
        for i in 0..ROWS {
            let r = rect(x, y + 313 + i as i32 * 54, w, 46);
            let index = page * ROWS + i;
            if idle {
                let label = q.mode.examples()[i + 3];
                let cat = if skill {
                    ["门派", "通用", "通用", "门派"][i]
                } else {
                    ["梦幻", "文化", "诗词", "文学"][i]
                };
                row(f, r, Action::QuizExample(i + 3), cat, label, false);
            } else if let Some(e) = q.entry(index) {
                let label = if skill {
                    format!(
                        "{}  ·  {}",
                        e.answer,
                        e.question.split(' ').next().unwrap_or("")
                    )
                } else {
                    e.question.clone()
                };
                row(
                    f,
                    r,
                    Action::QuizSelect(index),
                    e.category,
                    &label,
                    index == q.selected,
                );
            }
        }
    }
    detail(f, app, b);
}

pub(super) fn detail(f: &mut Frame, app: &App, b: Rect) {
    let q = &app.quiz;
    let p = f.colors;
    let skill = q.mode == Topic::Skill;
    let (x, y, w) = (b.x + 20, b.y, b.w - 40);
    f.panel(b);
    let Some(e) = q.current() else {
        let missing = !q.query.trim().is_empty();
        let title = if missing {
            "未找到匹配"
        } else if skill {
            "图标怎么选"
        } else {
            "如何查题"
        };
        f.heading(x, y + 17, w, title);
        sample(f, rect(x, y + 65, w, 155), skill);
        let steps = if skill {
            [
                ("点右上角「框选图标」", "框完整的方形技能图标，不用框选项。"),
                ("对照候选技能名", "若图标相似，可按门派或技能名查找。"),
                ("自己核对选项", "只显示名称和分类，不操作游戏。"),
            ]
        } else {
            [
                ("输入几个关键词", "也可以点右上角「框选题干」。"),
                ("跨行一起框", "保留完整题干，尽量避开下方选项。"),
                ("按原题核对", "留意否定词和上下句，识别错字可改。"),
            ]
        };
        for (i, (title, text)) in steps.iter().enumerate() {
            let top = y + 239 + i as i32 * 82;
            f.circle(x + 15, top + 16, 14, p.soft);
            f.center(
                rect(x + 2, top + 2, 26, 28),
                (i + 1).to_string(),
                15,
                p.jade,
            );
            f.strong(rect(x + 44, top, w - 45, 32), *title, 16, p.ink);
            f.left(rect(x + 44, top + 33, w - 44, 28), *text, 14, p.muted);
        }
        f.rule(x, y + 486, x + w, y + 486, 1, p.line);
        f.left(
            rect(x, y + 496, w, 36),
            "本机处理   ·   不保存截图   ·   仅供参考",
            14,
            p.muted,
        );
        f.summary = format!("{title}。可输入关键词，或主动框选。");
        return;
    };
    let sure = q.reliable();
    let manual = q.selected != 0;
    let (tip, bg, fg) = if manual {
        ("已选条目", p.sub, p.ink)
    } else if sure {
        ("匹配较好", p.soft, p.jade)
    } else {
        ("请核对", p.sand, p.gold)
    };
    f.heading(
        x,
        y + 17,
        w - 108,
        if skill {
            "技能名称"
        } else if sure || manual {
            "参考答案"
        } else {
            "相关资料"
        },
    );
    f.fill(rect(x + w - 92, y + 17, 92, 31), 14, bg);
    f.center(rect(x + w - 92, y + 17, 92, 31), tip, 14, fg);
    let area = rect(x, y + 65, w, 158);
    f.fill(area, 12, NAVY);
    f.center(rect(x + 10, area.y + 17, w - 20, 26), e.category, 15, MINT);
    let n = e.answer.chars().count().max(1);
    let px = ((w - 24) / n as i32).clamp(16, 34);
    if n as i32 * px <= w - 18 {
        f.text(
            rect(x + 10, area.y + 51, w - 20, 62),
            &e.answer,
            px,
            Face::Bold,
            Align::Center,
            WHITE,
        );
    } else if e.answer.contains('、') {
        let (px, rows) = [18, 16, 15, 14, 13, 12]
            .into_iter()
            .find_map(|size| {
                let limit = ((w - 24) / size) as usize;
                let rows = name_rows(&e.answer, limit);
                (rows.len() as i32 * (size + 5) <= 96
                    && rows.iter().all(|line| line.chars().count() <= limit))
                .then_some((size, rows))
            })
            .unwrap_or_else(|| (12, name_rows(&e.answer, 25)));
        let top = area.y + 89 - rows.len() as i32 * (px + 5) / 2;
        for (i, line) in rows.into_iter().enumerate() {
            f.center(
                rect(x + 10, top + i as i32 * (px + 5), w - 20, px + 5),
                line,
                px,
                WHITE,
            );
        }
    } else {
        lines(
            f,
            rect(x + 16, area.y + 46, w - 32, 92),
            &e.answer,
            15,
            WHITE,
        );
    }
    f.rule(
        x + w / 2 - 28,
        area.bottom() - 19,
        x + w / 2 + 28,
        area.bottom() - 19,
        2,
        SUN,
    );
    f.strong(
        rect(x, y + 245, w, 30),
        if skill {
            "所属分类"
        } else {
            "匹配到的题目"
        },
        16,
        p.ink,
    );
    lines(f, rect(x, y + 283, w, 81), &e.question, 17, p.ink);
    if !e.extra.is_empty() {
        lines(f, rect(x, y + 364, w, 48), &e.extra, 14, p.muted);
    } else if q.visual {
        f.left(rect(x, y + 357, w, 26), "其他候选", 14, p.muted);
        let more = q
            .results
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != q.selected)
            .filter_map(|(i, _)| q.entry(i))
            .take(2)
            .map(|v| v.answer.as_str())
            .collect::<Vec<_>>()
            .join("  /  ");
        f.strong(rect(x, y + 382, w, 30), short(&more, 18), 16, p.jade);
    } else if f.compact && !q.query.is_empty() {
        f.left(rect(x, y + 357, w, 26), "识别文字", 14, p.muted);
        f.strong(rect(x, y + 382, w, 30), short(&q.query, 19), 16, p.jade);
    }
    let highlight = !sure && !manual;
    f.fill(
        rect(x, y + 430, w, 96),
        9,
        if highlight { p.sand } else { p.sub },
    );
    let (a, c) = if skill {
        if highlight && q.visual {
            ("多个图标相似", "请对照选项，或贴着图标外沿重新框选。")
        } else if highlight {
            ("查看相关技能", "在左侧点选条目，或输入更完整的技能名。")
        } else {
            ("请核对技能名", "同名技能可能属于不同分类。")
        }
    } else if highlight {
        (
            "相关条目可能与题意不同",
            "请核对题干，尤其是“不属于”和“错误”。",
        )
    } else {
        ("对照原题再选", "识别有误可以改字。题库未覆盖所有题目。")
    };
    f.strong(
        rect(x + 13, y + 441, w - 26, 30),
        a,
        15,
        if highlight { p.gold } else { p.ink },
    );
    lines(
        f,
        rect(x + 13, y + 471, w - 26, 46),
        c,
        14,
        if highlight { p.gold } else { p.muted },
    );
    f.summary = format!("{}，{}，{}。{}", e.category, e.question, e.answer, tip);
}
