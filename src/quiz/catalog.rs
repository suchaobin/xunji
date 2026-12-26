use super::{
    Mode,
    fingerprint::Print,
    search::{Index, normalize},
};
use std::collections::BTreeSet;
use std::sync::OnceLock;

#[derive(Debug)]
pub struct Entry {
    pub category: &'static str,
    pub question: String,
    pub answer: String,
    pub extra: String,
    pub(super) keys: Vec<String>,
    pub(super) answer_key: String,
}

impl Entry {
    fn new(
        category: &'static str,
        question: impl Into<String>,
        answer: &str,
        extra: &str,
        aliases: &str,
    ) -> Self {
        let question = question.into();
        let mut keys = vec![normalize(&question)];
        for k in aliases.split_whitespace().map(normalize) {
            if !k.is_empty() && !keys.contains(&k) {
                keys.push(k);
            }
        }
        Self {
            category,
            question,
            answer: answer.into(),
            extra: extra.into(),
            keys,
            answer_key: normalize(answer),
        }
    }
}

pub(super) struct Icon {
    pub group: &'static str,
    pub kind: &'static str,
    pub name: &'static str,
    pub print: Print,
    pub inner: Print,
}

pub(super) fn icons() -> &'static [Icon] {
    static ICONS: OnceLock<Vec<Icon>> = OnceLock::new();
    ICONS.get_or_init(|| {
        include_str!("../../res/quiz/skills.tsv")
            .lines()
            .map(|line| {
                let [group, kind, name, s, t] = columns(line);
                Icon {
                    group,
                    kind,
                    name,
                    print: Print::parse(s).expect("图标特征格式"),
                    inner: Print::parse(t).expect("图标中心特征格式"),
                }
            })
            .collect()
    })
}

fn columns<const N: usize>(line: &'static str) -> [&'static str; N] {
    line.split('\t')
        .collect::<Vec<_>>()
        .try_into()
        .expect("题库字段数")
}

fn records(source: &'static str) -> impl Iterator<Item = &'static str> {
    source
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
}
fn exam_entries() -> Vec<Entry> {
    let mut entries = Vec::new();
    for line in records(include_str!("../../res/quiz/facts.tsv")) {
        let [category, question, answer, keywords] = columns(line);
        entries.push(Entry::new(category, question, answer, "", keywords));
    }
    let mut works = BTreeSet::new();
    for line in records(include_str!("../../res/quiz/verses.tsv")) {
        let [title, author, first, second] = columns(line);
        let source = format!("{author}《{title}》");
        entries.push(Entry::new(
            "诗词",
            format!("“{first}”的下一句是什么？"),
            second,
            &source,
            &format!("{first} 下句{first}"),
        ));
        entries.push(Entry::new(
            "诗词",
            format!("“{second}”的上一句是什么？"),
            first,
            &source,
            &format!("{second} 上句{second}"),
        ));
        if works.insert((title, author)) {
            entries.push(Entry::new(
                "诗词",
                format!("《{title}》的作者是谁？"),
                author,
                &format!("{first}，{second}"),
                &format!("{title}作者 {title}谁写"),
            ));
        }
        entries.push(Entry::new(
            "诗词",
            format!("“{first}，{second}”是谁的名句？"),
            author,
            &format!("《{title}》"),
            &format!("{first}作者 {second}作者 {first}谁写 {second}谁写"),
        ));
    }
    for line in records(include_str!("../../res/quiz/regions.tsv")) {
        let (region, other) = line.split_once('\t').expect("行政区名称");
        let (short, capital) = other.split_once('\t').unwrap_or((other, ""));
        let local = region.strip_suffix(['省', '市']).unwrap_or_else(|| {
            region
                .split(['壮', '回', '维', '自', '特'])
                .next()
                .unwrap_or(region)
        });
        entries.push(Entry::new(
            "地理",
            format!("{region}的简称是什么？"),
            short,
            "",
            &format!("{region}简称 {local}简称"),
        ));
        if !capital.is_empty() {
            let kind = if region.ends_with("自治区") {
                "首府"
            } else {
                "省会"
            };
            entries.push(Entry::new(
                "地理",
                format!("{region}的{kind}是哪里？"),
                capital,
                "",
                &format!("{region}{kind} {local}{kind}"),
            ));
        }
    }
    let mut groups = std::collections::BTreeMap::<_, Vec<&str>>::new();
    let mut unique = BTreeSet::new();
    for icon in icons() {
        let group = icon.group;
        let name = icon.name;
        if group != "其他" {
            groups.entry((group, icon.kind)).or_default().push(name);
        }
        if !unique.insert((name, group)) || group == "其他" {
            continue;
        }
        let (thing, target) = if icon.kind == "通用" {
            ("技能", "哪类技能")
        } else if icon.kind == "技能" {
            ("技能", "哪个门派")
        } else {
            ("法术", "哪个门派")
        };
        entries.push(Entry::new(
            "梦幻",
            format!("“{name}”是{target}的{thing}？"),
            group,
            "",
            &format!("{name}属于{target} {name}门派 {name}技能 {name}法术"),
        ));
    }
    for ((group, kind), names) in groups {
        let keys = if kind == "通用" {
            group.to_owned()
        } else {
            format!("{group}{kind} {group}门派{kind} {group}有哪些{kind} {kind}属于{group}")
        };
        let label = if kind == "通用" {
            group.to_owned()
        } else {
            format!("{group}的{kind}")
        };
        entries.push(Entry::new(
            "梦幻",
            format!("已收录的{label}有哪些？"),
            &names.join("、"),
            "按图标库整理，未列出不代表一定不属于。",
            &keys,
        ));
    }
    entries
}

fn skill_entries() -> Vec<Entry> {
    icons()
        .iter()
        .map(|item| {
            let category = match item.kind {
                "法术" => "门派法术",
                "技能" => "门派技能",
                _ => "通用技能",
            };
            let summary = if item.kind == "通用" {
                item.group.to_owned()
            } else {
                format!("{} · {}", item.group, category)
            };
            let synonyms = if item.name == "莲华妙法" {
                "莲花妙法"
            } else {
                ""
            };
            Entry::new(
                category,
                summary,
                item.name,
                "",
                &format!(
                    "{} {} {} {} {}{}",
                    item.name, item.group, category, synonyms, item.group, item.name
                ),
            )
        })
        .collect()
}

pub(super) fn catalog(mode: Mode) -> &'static Index {
    static EXAM: OnceLock<Index> = OnceLock::new();
    static SKILL: OnceLock<Index> = OnceLock::new();
    match mode {
        Mode::Exam => EXAM.get_or_init(|| Index::new(exam_entries())),
        Mode::Skill => SKILL.get_or_init(|| Index::new(skill_entries())),
    }
}

pub fn count(mode: Mode) -> usize {
    catalog(mode).entries.len()
}
