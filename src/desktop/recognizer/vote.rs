//! Cross-check the same selected task, without pooling text from different
//! sections. In particular, never fall back to the first numbers on the page.
use super::{ClueRead, Text};
use xunji::{ghost::Point, vision};
pub(crate) const UNCERTAIN: &str = "坐标核对不一致，未更新，请放大任务文字";
pub(super) const INCOMPLETE: &str = "找到抓鬼任务，坐标不完整，未更新";

impl Text {
    pub(super) fn empty() -> Self {
        Text {
            value: String::new(),
            confidence: Vec::new(),
        }
    }
    pub(super) fn append(&mut self, part: &Self) {
        self.value.push_str(&part.value);
        self.confidence.extend_from_slice(&part.confidence);
    }

    // Take the least certain *digit* in the exact observed pair. Punctuation
    // is checked by the grammar and is typically much fainter than the digits.
    fn quality(&self, p: Point) -> u8 {
        let needle = format!("{},{}", p.x, p.y);
        let raw: Vec<u8> = self
            .value
            .chars()
            .map(|c| match c {
                '０'..='９' => b'0' + (c as u32 - '０' as u32) as u8,
                '〇' => b'0',
                '0'..='9' => c as u8,
                ',' | '，' | '、' | '﹐' | '﹑' | '､' | '.' | '．' | '。' => b',',
                _ => 0,
            })
            .collect();
        raw.windows(needle.len())
            .enumerate()
            .filter(|(_, v)| *v == needle.as_bytes())
            .filter_map(|(pos, v)| {
                v.iter()
                    .enumerate()
                    .filter(|(_, c)| c.is_ascii_digit())
                    .map(|(i, _)| self.confidence[i + pos])
                    .min()
            })
            .max()
            .unwrap_or(0)
    }

    pub(super) fn just_numbers(&self) -> bool {
        self.value
            .chars()
            .any(|c| c.is_ascii_digit() || matches!(c, '０'..='９'))
            && self.value.chars().all(|c| {
                c.is_ascii_digit()
                    || matches!(
                        c,
                        '０'
                            ..='９'
                                | ','
                                | '，'
                                | '、'
                                | '﹐'
                                | '﹑'
                                | '､'
                                | '('
                                | ')'
                                | '（'
                                | '）'
                                | '['
                                | ']'
                                | '【'
                                | '】'
                    )
            })
    }
}

struct Vote {
    reading: ClueRead,
    n: u16,
    score: u16,
    peak: u8,
}

fn shortened(candidate: Point, whole: Point) -> bool {
    fn part(a: u16, b: u16) -> bool {
        if a == b {
            return true;
        }
        let (a, b) = (a.to_string(), b.to_string());
        b.starts_with(&a) || b.ends_with(&a)
    }
    (candidate != whole) && part(candidate.x, whole.x) && part(candidate.y, whole.y)
}

#[derive(Default)]
pub(super) struct Votes(Vec<Vote>);
impl Votes {
    pub(super) fn record(&mut self, text: &Text, reading: ClueRead) -> Result<(), &'static str> {
        let q = text.quality(reading.point);
        if q < 35 {
            return Ok(());
        }
        if let Some(v) = self.0.iter_mut().find(|v| v.reading.point == reading.point) {
            if let (Some(a), Some(b)) = (v.reading.map, reading.map)
                && a != b
            {
                return Err(vision::TASK_CONFLICT);
            }
            v.reading.map = v.reading.map.or(reading.map);
            v.score += u16::from(q);
            v.peak = v.peak.max(q);
            v.n += 1;
        } else {
            self.0.push(Vote {
                reading,
                n: 1,
                score: u16::from(q),
                peak: q,
            });
        }
        Ok(())
    }

    // Two high-confidence readings from different treatments usually suffice.
    // Single digits deserve more scrutiny, particularly at either end.
    pub(super) fn clear(&self) -> Option<ClueRead> {
        if let [v] = &self.0[..]
            && v.n >= 2
            && v.score >= v.n * 84
            && v.reading.point.x >= 10
            && v.reading.point.y >= 10
        {
            Some(v.reading)
        } else {
            None
        }
    }
    pub(super) fn finish(&self) -> Result<ClueRead, &'static str> {
        let mut good = self
            .0
            .iter()
            .filter(|v| v.n >= 2 && v.peak >= 60 && v.score >= v.n * 52)
            .filter(|v| {
                !self.0.iter().any(|other| {
                    other.n >= 2
                        && other.peak >= 60
                        && shortened(v.reading.point, other.reading.point)
                })
            });
        let Some(winner) = good.next() else {
            return Err(if self.0.is_empty() {
                INCOMPLETE
            } else {
                UNCERTAIN
            });
        };
        if good.next().is_some() {
            return Err(UNCERTAIN);
        }
        let p = winner.reading.point;
        if (p.x < 10 || p.y < 10) && (winner.n < 3 || winner.peak < 80) {
            return Err(UNCERTAIN);
        }
        for v in &self.0 {
            if v.reading.point == p || shortened(v.reading.point, p) {
                continue;
            }
            if v.peak >= 85
                || (shortened(p, v.reading.point) && v.peak >= 50)
                || v.score * 2 >= winner.score
            {
                return Err(UNCERTAIN);
            }
        }
        Ok(winner.reading)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(set: &mut Votes, x: u16, y: u16, confidence: u8) {
        let raw = format!("第4个去大唐境外{x}，{y}附近");
        let text = Text {
            confidence: vec![confidence; raw.chars().count()],
            value: raw,
        };
        let reading = vision::parse_text(&text.value).unwrap();
        set.record(&text, reading).unwrap();
    }
    #[test]
    fn conflicting_pairs_never_replace_an_existing_result() {
        let mut votes = Votes::default();
        for _ in 0..2 {
            add(&mut votes, 508, 43, 97);
            add(&mut votes, 508, 48, 93);
        }
        assert!(votes.clear().is_none());
        assert_eq!(votes.finish(), Err(UNCERTAIN));
        let mut short = Votes::default();
        add(&mut short, 54, 132, 95);
        add(&mut short, 554, 132, 94);
        add(&mut short, 54, 132, 95);
        assert_eq!(short.finish(), Err(UNCERTAIN));
        add(&mut short, 554, 132, 89);
        assert_eq!(short.finish().unwrap().point, Point::new(554, 132));
    }
    #[test]
    fn single_digit_needs_more_than_two_agreeing_views() {
        let mut votes = Votes::default();
        add(&mut votes, 9, 7, 89);
        add(&mut votes, 9, 7, 92);
        assert!(votes.clear().is_none());
        assert_eq!(votes.finish(), Err(UNCERTAIN));
        add(&mut votes, 9, 7, 95);
        assert_eq!(votes.finish().unwrap().point, Point::new(9, 7));
    }
}
