//! 抓鬼线索。只保留有限的坐标、地图、类别字段，不向界面传递或记录原始 OCR 文本。
use super::{
    Image, Target,
    digits::{self, MULTIPLE, NONE, UNCERTAIN},
};
use crate::ghost::{Kind, MAPS, Point};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClueRead {
    pub point: Point,
    pub map: Option<usize>,
    pub kind: Option<Kind>,
}

pub(super) fn normalize(s: &str) -> String {
    s.chars()
        .take(1024)
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '０'..='９' => char::from(b'0' + (c as u32 - '０' as u32) as u8),
            '〇' => '0',
            '，' | '、' | '﹐' | '﹑' | '､' => ',',
            '（' | '【' | '〔' | '[' => '(',
            '）' | '】' | '〕' | ']' => ')',
            _ => c,
        })
        .collect()
}

pub(super) fn read_point(s: &str) -> Result<Point, &'static str> {
    read_pair(s, false)
}

pub(super) fn read_pair(s: &str, tracker: bool) -> Result<Point, &'static str> {
    let b = s.as_bytes();
    let mut found = None;
    for (i, _) in s.match_indices(',') {
        let mut l = i;
        let mut r = i + 1;
        while l > 0 && b[l - 1].is_ascii_digit() {
            l -= 1;
        }
        while r < b.len() && b[r].is_ascii_digit() {
            r += 1;
        }
        if l == i || i - l > 3 || r == i + 1 || r - i > 4 {
            continue;
        }
        let bad =
            |k: u8| k.is_ascii_alphanumeric() || matches!(k, b',' | b'.' | b'-' | b':' | b'/');
        if (l > 0 && bad(b[l - 1])) || (r < b.len() && bad(b[r])) {
            continue;
        }
        let open = l > 0 && b[l - 1] == b'(';
        let close = r < b.len() && b[r] == b')';
        // Avoid silently cropping off digits that OCR substituted with Chinese
        // characters or punctuation between a bracket and the coordinate.
        if open != close
            || (!open
                && s[..l]
                    .rsplit_once('(')
                    .is_some_and(|(_, after)| !after.contains(')')))
        {
            continue;
        }
        // Unlike typed input, the tracker never pads numbers. A leading zero
        // can be a misread digit in a tiny or heavily compressed capture.
        if tracker && ((i - l > 1 && b[l] == b'0') || (r - i > 2 && b[i + 1] == b'0')) {
            return Err(UNCERTAIN);
        }
        let p = Point::parse(&s[l..r]).map_err(|_| NONE)?;
        if found.is_some_and(|other| other != p) {
            return Err(MULTIPLE);
        }
        found = Some(p);
    }
    found.ok_or(NONE)
}

pub(super) fn map(s: &str) -> Option<usize> {
    let cleaned = s
        .replace("北俱卢洲", "北俱芦洲")
        .replace("北俱卢州", "北俱芦洲")
        .replace("北俱芦州", "北俱芦洲")
        .replace("西凉女国", "西梁女国")
        .replace("女蜗神迹", "女娲神迹")
        .replace("女神迹", "女娲神迹")
        .replace("建业城", "建邺城")
        .replace("傲來國", "傲来国")
        .replace("地狱迷宫3层", "地狱迷宫三层")
        .replace("海底迷宫1层", "海底迷宫一层");
    let mut names = MAPS
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(_, m)| cleaned.contains(**m))
        .map(|(i, _)| i);
    let first = names.next()?;
    names.next().is_none().then_some(first)
}

fn kind(s: &str) -> Option<Kind> {
    if ["鬼王", "大鬼", "黑无常"].iter().any(|k| s.contains(k)) {
        Some(Kind::King)
    } else if ["小鬼", "钟馗", "捉鬼任务", "抓鬼任务"]
        .iter()
        .any(|k| s.contains(k))
    {
        Some(Kind::Small)
    } else {
        None
    }
}
pub fn parse_text(raw: &str) -> Result<ClueRead, &'static str> {
    let s = normalize(raw);
    Ok(ClueRead {
        point: read_point(&s)?,
        map: map(&s),
        kind: kind(&s),
    })
}
pub fn clue(img: Image<'_>, texts: &[String]) -> Result<ClueRead, &'static str> {
    Target::Clue.check(img.w, img.h)?;
    combine(digits::digits(img), texts)
}
pub fn combine(
    pixels: Result<Point, &'static str>,
    texts: &[String],
) -> Result<ClueRead, &'static str> {
    let mut point = match pixels {
        Ok(p) => Some(p),
        Err(e) if e == MULTIPLE => return Err(e),
        _ => None,
    };
    let mut agreeing = 0;
    let (mut m, mut k) = (None, None);
    for raw in texts {
        let text = normalize(raw);
        match read_point(&text) {
            // Windows OCR can leave just one digit of a longer number. Never
            // take single-digit axes from this source, even for a tie-break.
            Ok(p) if p.x < 10 || p.y < 10 => {}
            Ok(p) if point.is_some_and(|prior| prior != p) => return Err(UNCERTAIN),
            Ok(p) => {
                point = Some(p);
                agreeing += 1;
            }
            Err(e) if e == MULTIPLE => return Err(e),
            _ => {}
        }
        if let Some(v) = map(&text) {
            if m.is_some_and(|prior| prior != v) {
                return Err("读到多个地图名称，请只框一条任务");
            }
            m = Some(v);
        }
        if let Some(v) = kind(&text) {
            if k.is_some_and(|prior| prior != v) {
                return Err("任务类型不明确，请只框一条任务");
            }
            k = Some(v);
        }
    }
    // A lone digit can be the remnant of a two- or three-digit number. Only
    // accept it when the local glyph-by-glyph reader found both endpoints.
    if let Err(reason) = pixels
        && agreeing < 2
    {
        return Err(reason);
    }
    Ok(ClueRead {
        point: point.ok_or(NONE)?,
        map: m,
        kind: k,
    })
}
