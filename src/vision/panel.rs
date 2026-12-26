//! One line per detected text row. A double newline marks a visual task
//! boundary. Only join lines inside the same section, never across headers.
use super::{
    ClueRead,
    task::{self, normalize},
};
use crate::ghost::Kind;
use std::ops::Range;

const MISSING: &str = "没找到捉鬼或鬼王，请框住任务标题和正文";
const INCOMPLETE: &str = "已找到抓鬼任务，坐标不完整，未更新";
pub const CONFLICT: &str = "同类任务有多组坐标，未更新，请单独框选该任务";
#[derive(Default)]
struct Section {
    kind: Option<Kind>,
    other: bool,
    body: String,
    rows: usize,
    first: usize,
}

fn starts(line: &str, keys: &[&str]) -> bool {
    keys.iter().any(|key| line.starts_with(key))
}

fn heading_text(line: &str) -> &str {
    line.trim_start_matches([
        '◆', '•', '◇', '·', '●', '▇', '★', '-', '*', '。', ':', '：', '①', '丨', '|', '◉', '○', '➤',
    ])
}

fn title(line: &str) -> Option<Kind> {
    let text = heading_text(line);
    // A sentence in the scenery or a help panel can start with the name of
    // the activity. Accept short labels and lines containing actual prompts.
    let label = text.chars().count() <= 5
        || text.contains(['去', '第', '(', ':', '：', ','])
        || text.contains("任务")
        || text.contains("附近")
        || task::map(text).is_some();
    if (label || starts(text, &["黑无常", "降服千年", "降眼千年"]))
        && starts(
            text,
            &[
                "鬼王",
                "大鬼",
                "抓鬼王",
                "捉鬼王",
                "黑无常",
                "降服千年",
                "降眼千年",
            ],
        )
        && !text.contains("剩余")
    {
        Some(Kind::King)
    } else if (label && starts(text, &["捉鬼", "抓鬼", "小鬼"]))
        || starts(text, &["钟馗", "钟道抓", "钟旭", "钟抓鬼"])
        || text.starts_with('钟') && text.chars().take(6).collect::<String>().contains("抓鬼")
    {
        Some(Kind::Small)
    } else {
        None
    }
}

fn boundary(line: &str) -> bool {
    let line = heading_text(line);
    starts(
        line,
        &[
            "活动提醒",
            "师门",
            "帮派",
            "飞行符",
            "跑商",
            "任务链",
            "宝图任务",
            "百晓",
            "召唤兽修炼",
            "押镖",
            "副本",
            "剧情",
            "任务追踪",
            "当前追踪",
            "其他任务",
            "常规任务",
            "种族任务",
            "日常活动",
            "时间提醒",
        ],
    ) || (line.chars().count() <= 10 && line.ends_with("任务"))
}

fn split(text: &str) -> Vec<Section> {
    let mut sections = vec![];
    let mut part = Section::default();
    for (index, raw) in text.lines().take(160).enumerate() {
        let line = normalize(raw);
        let heading = title(&line);
        let other = heading.is_none() && boundary(&line);
        let continuation = part.kind == heading
            && part.body.chars().count() <= 5
            && (starts(&line, &["钟", "降服", "降眼", "黑无常"])
                || part.body.ends_with("钟馗") && line.starts_with("抓鬼"));
        if line.is_empty() || other || (heading.is_some() && !continuation) {
            if !part.body.is_empty() {
                sections.push(std::mem::take(&mut part));
            }
            if line.is_empty() {
                continue;
            }
            part.other = other;
            part.kind = heading;
        }
        if part.rows == 0 {
            part.first = index;
        }
        if part.rows < 10 {
            part.body.push_str(&line);
            part.rows += 1;
        }
    }
    if !part.body.is_empty() {
        sections.push(part);
    }
    sections
}

/// Keep the task boundaries fixed when checking other colour channels. A
/// missing title in one enhancement must not switch to a different quest.
#[derive(Debug)]
pub struct TaskBlock {
    pub lines: Range<usize>,
    pub kind: Option<Kind>,
    pub map: Option<usize>,
}

impl TaskBlock {
    pub fn read(&self, raw: &str) -> Result<ClueRead, &'static str> {
        let normalized = normalize(raw);
        let text = normalized.as_str();
        // A line containing a timer is not a source of digits for the previous line.
        let task = text.split("剩余").next().unwrap_or(text);
        let task = task.split("倒计时").next().unwrap_or(task);
        let other = task::map(task);
        if let (Some(a), Some(b)) = (self.map, other)
            && a != b
        {
            return Err(CONFLICT);
        }
        let place = self.map.or(other);
        // OCR often sees a tiny comma as a period. Only separators surrounded by
        // digits can form the pair. Keep "1.2.3" joined so read_pair rejects it.
        let bytes = task.as_bytes();
        let s: String = task
            .char_indices()
            .map(|(i, ch)| {
                if !matches!(ch, ',' | '.' | '．' | '。') {
                    return ch;
                }
                let numeric = i > 0
                    && bytes[i - 1].is_ascii_digit()
                    && bytes.get(i + ch.len_utf8()).is_some_and(u8::is_ascii_digit);
                if numeric { ',' } else { '。' }
            })
            .collect();
        let point = task::read_pair(&s, true).map_err(|why| {
            if why == super::digits::MULTIPLE {
                CONFLICT
            } else {
                INCOMPLETE
            }
        })?;
        // With no title or scene, a number in a side panel might be any counter.
        if self.kind.is_none() && place.is_none() {
            return Err(MISSING);
        }
        Ok(ClueRead {
            point,
            map: place,
            kind: self.kind,
        })
    }
}

/// Locate a ghost section before reading numeric text. The chosen type
/// disambiguates two active tasks, but a sole visible ghost is accepted.
pub fn locate_task(text: &str, preferred: Kind) -> Result<TaskBlock, &'static str> {
    let sections = split(text);
    let selected = sections.iter().any(|s| s.kind == Some(preferred));
    let ghost = sections.iter().any(|s| s.kind.is_some());
    if !ghost && sections.iter().any(|s| s.other) {
        return Err(MISSING);
    }
    let mut found = None;
    for part in &sections {
        if part.other
            || (selected && part.kind != Some(preferred))
            || (ghost && part.kind.is_none())
        {
            continue;
        }
        if part.kind.is_some() && part.body.chars().count() <= 4 && !part.body.contains(',') {
            continue;
        }
        let place = task::map(&part.body);
        if part.kind.is_none() && place.is_none() {
            continue;
        }
        if found.is_some() {
            return Err(CONFLICT);
        }
        found = Some(TaskBlock {
            lines: part.first..part.first + part.rows,
            kind: part.kind,
            map: place,
        });
    }
    found.ok_or(if ghost { INCOMPLETE } else { MISSING })
}

pub fn parse_panel(text: &str, preferred: Kind) -> Result<ClueRead, &'static str> {
    let block = locate_task(text, preferred)?;
    let rows = text
        .lines()
        .skip(block.lines.start)
        .take(block.lines.len())
        .collect::<String>();
    block.read(&rows)
}
