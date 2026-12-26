//! 优先完整短语，同时用字符与相邻字对的文档频率容忍少量漏字。
//! 置信标记表示检索有无歧义，不代表游戏一定采纳某个答案。
use super::{
    Mode,
    catalog::{Entry, catalog},
};
use std::collections::BTreeMap;

pub(super) struct Index {
    pub entries: Vec<Entry>,
    freq: BTreeMap<char, usize>,
}

impl Index {
    pub fn new(entries: Vec<Entry>) -> Self {
        let mut freq = BTreeMap::new();
        for item in &entries {
            let mut chars: Vec<_> = item.keys.iter().flat_map(|s| s.chars()).collect();
            chars.sort_unstable();
            chars.dedup();
            for c in chars {
                *freq.entry(c).or_default() += 1;
            }
        }
        Self { entries, freq }
    }
}

fn question_part(input: &str) -> String {
    let s = input.trim().replace(['\n', '\r', '\t'], " ");
    let mut start = 0;
    if s.starts_with('第')
        && let Some((p, _)) = s.char_indices().take(7).find(|&(_, c)| c == '题')
    {
        start = p + '题'.len_utf8();
    }
    let q = &s[start..];
    let end = [
        "A.", "A．", "A、", "A：", "A:", "Ａ．", "Ａ、", " A ", "（A）", "(A)", "?", "？",
    ]
    .iter()
    .filter_map(|m| q.find(m))
    .filter(|&i| i > 0)
    .min()
    .unwrap_or(q.len());
    q[..end].to_owned()
}

pub(super) fn normalize(text: &str) -> String {
    let mut s: String = text
        .chars()
        .filter_map(|c| {
            let c = if ('！'..='～').contains(&c) {
                char::from_u32(c as u32 - 0xfee0)?
            } else {
                c
            };
            c.is_alphanumeric().then_some(c.to_ascii_lowercase())
        })
        .collect();
    for (word, to) in [
        ("梦幻西游电脑版", ""),
        ("梦幻西游中", ""),
        ("在游戏中", ""),
        ("游戏中", ""),
        ("请问", ""),
        ("题目", ""),
        ("我国古代", ""),
        ("中国古代", ""),
        ("下列", ""),
        ("下面", ""),
        ("以下", ""),
        ("哪一位", "谁"),
        ("哪一项", "哪项"),
        ("门派师傅", "师父"),
        ("门派师父", "师父"),
        ("多大年纪", "多少岁"),
        ("多少摄氏度", "多少"),
        ("古人所称", ""),
        ("出自谁的诗句", "谁的名句"),
        ("血量", "气血"),
        ("哪位", "谁"),
        ("被称作为", "称"),
        ("被称为", "称"),
        ("被誉为", "称"),
        ("指的是", "指"),
        ("是指", "指"),
        ("叫做", "叫"),
        ("著名", ""),
        ("一下", ""),
        ("师傅", "师父"),
        ("师尊", "师父"),
        ("下一句", "下句"),
        ("上一句", "上句"),
        ("后一句", "下句"),
        ("前一句", "上句"),
        ("下半句", "下句"),
        ("上半句", "上句"),
        ("莲花妙法", "莲华妙法"),
        ("力劈苍穹", "力辟苍穹"),
        ("的", ""),
        ("哪座城市", "哪个城市"),
        ("今天哪个城市", "现在哪里"),
        ("现在哪个城市", "现在哪里"),
        ("今天哪里", "现在哪里"),
        ("指现在", "现在"),
        ("是现在", "现在"),
        ("是什么", ""),
        ("有什么", ""),
        ("属于哪个", "哪个"),
        ("属于哪种", "哪种"),
        ("是哪个", "哪个"),
        ("是谁", "谁"),
    ] {
        if s.contains(word) {
            s = s.replace(word, to);
        }
    }
    s
}

struct Tokens<'a> {
    q: &'a str,
    terms: Vec<(&'a str, u32)>,
    n: usize,
    total: u32,
}
impl<'a> Tokens<'a> {
    fn new(q: &'a str, table: &Index) -> Self {
        let mut terms = Vec::new();
        let mut last = None;
        for (i, ch) in q.char_indices() {
            let f = table.freq.get(&ch).copied().unwrap_or(0);
            let weight = match f {
                0 => 3,
                1..=7 => 9,
                8..=30 => 6,
                31..=100 => 4,
                _ => 1,
            };
            let end = i + ch.len_utf8();
            terms.push((&q[i..end], weight));
            if let Some((p, w)) = last {
                let pair = &q[p..end];
                if !matches!(
                    pair,
                    "多少"
                        | "什么"
                        | "哪个"
                        | "哪里"
                        | "一个"
                        | "称为"
                        | "哪种"
                        | "现在"
                        | "今天"
                        | "我国"
                        | "以下"
                        | "关于"
                        | "哪项"
                ) {
                    terms.push((pair, weight + w + 2));
                }
            }
            last = Some((i, weight));
        }
        Self {
            q,
            n: q.chars().count(),
            total: terms.iter().map(|v| v.1).sum(),
            terms,
        }
    }
    fn score(&self, key: &str) -> u32 {
        let n = self.n;
        let len = key.chars().count();
        if len == 0 {
            return 0;
        }
        if self.q == key {
            return 1600;
        }
        if key.contains(self.q) {
            return 1050 + 240 * n as u32 / len as u32;
        }
        if len >= 2 && self.q.contains(key) {
            return 480 + 820 * len as u32 / n as u32 + (len.min(6) as u32) * 19;
        }
        let mut weight = 0;
        let mut singles = 0;
        let mut pairs = 0;
        for &(term, points) in &self.terms {
            if key.contains(term) {
                weight += points;
                if term.chars().count() == 1 {
                    singles += 1;
                } else {
                    pairs += 1;
                }
            }
        }
        if singles < 2
            || (pairs == 0 && singles < 3)
            || (n >= 5 && pairs < 2 && singles * 3 < n * 2)
        {
            return 0;
        }
        let coverage = weight * 1000 / self.total;
        let relevance = (singles * 1000 / len.max(singles)) as u32;
        let score = (coverage * 3 + relevance) / 4 + 10 * (pairs as u32).min(7);
        if score >= 390 && (pairs >= 2 || n < 6 || coverage >= 525) {
            score
        } else {
            0
        }
    }
}

/// A short query is useful for browsing even when there is no unique answer.
pub(super) fn find(mode: Mode, text: &str) -> (Vec<usize>, bool) {
    let question = question_part(text);
    let q = normalize(&question);
    if q.chars().count() < 2 {
        return (vec![], false);
    }
    let table = catalog(mode);
    let query = Tokens::new(&q, table);
    let mut ranked = Vec::new();
    for (i, item) in table.entries.iter().enumerate() {
        let mut score = 0;
        for key in &item.keys {
            score = score.max(query.score(key));
            if score >= 1600 {
                break;
            }
        }
        if item.answer_key == q {
            score = score.max(if mode == Mode::Skill { 1750 } else { 970 });
        } else if item.answer_key.contains(&q) {
            score = score.max(if mode == Mode::Skill { 1300 } else { 710 })
        }
        if score > 0 {
            ranked.push((score, i));
        }
    }
    ranked.sort_unstable_by_key(|&(n, i)| (std::cmp::Reverse(n), i));
    let first = ranked.first().map_or(0, |v| v.0);
    let second = ranked.get(1).map_or(0, |v| v.0);
    let caution = [
        "不是",
        "不属于",
        "不正确",
        "不包括",
        "不包含",
        "不符合",
        "不在",
        "不能",
        "错误",
        "有误",
        "例外",
        "无关",
        "除了",
        "不可能",
        "没有",
        "未曾",
    ]
    .iter()
    .any(|s| question.contains(s));
    let ambiguous = [
        "第一名",
        "作者",
        "谁作者",
        "谁是作者",
        "门派",
        "是什么",
        "哪个",
        "多少",
        "以下",
        "哪种",
        "地方",
        "谁写",
    ]
    .contains(&q.as_str());
    let browsing = mode == Mode::Exam && ranked.len() > 1 && query.n <= 3 && first < 1500;
    let sure = first >= 865
        && first >= second + 70
        && !browsing
        && !caution
        && !ambiguous
        && !(mode == Mode::Exam && first == 970);
    let limit = if first >= 1250 {
        705
    } else {
        first.saturating_mul(2) / 3
    };
    (
        ranked
            .into_iter()
            .take_while(|v| v.0 >= limit)
            .map(|(_, id)| id)
            .collect(),
        sure,
    )
}
