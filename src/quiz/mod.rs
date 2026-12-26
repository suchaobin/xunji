//! 科举与教师节的本地索引。只接收调用方主动传入的短文本或图标像素。

mod catalog;
mod fingerprint;
mod search;
mod skills;
use catalog::catalog;
pub use catalog::{Entry, count};
pub use skills::{SkillRead, recognize};

/// 返回只读目录供本地核对，条目与窗口查询共享同一份编译数据。
pub fn entries(mode: Mode) -> &'static [Entry] {
    &catalog(mode).entries
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Exam,
    Skill,
}
impl Mode {
    pub fn examples(self) -> [&'static str; 7] {
        match self {
            Self::Exam => [
                "乡试第一名",
                "战斗查看气血",
                "海内存知己",
                "大唐官府的师父是谁？",
                "弱冠是指男子多少岁？",
                "“春风又绿江南岸”的下一句",
                "《西游记》的作者是谁？",
            ],
            Self::Skill => [
                "横扫千军",
                "龙宫",
                "剧情技能",
                "大唐官府",
                "坐骑技能",
                "辅助技能",
                "方寸山",
            ],
        }
    }
}

/// 最多保留 96 个 UTF-16 单元用于回显与手工纠错。不会记录图像和查询历史。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Question([u16; 96]);
impl Question {
    pub fn new(s: &str) -> Self {
        let mut data = [0; 96];
        let mut end = 0;
        for c in s.chars().filter(|c| !c.is_control()) {
            if end + c.len_utf16() > data.len() {
                break;
            }
            end += c.encode_utf16(&mut data[end..]).len();
        }
        Self(data)
    }
    pub fn text(&self) -> String {
        let end = self.0.iter().position(|&c| c == 0).unwrap_or(self.0.len());
        String::from_utf16_lossy(&self.0[..end])
    }
}

#[derive(Debug, Clone, Default)]
pub struct Quiz {
    pub mode: Mode,
    pub query: String,
    pub results: Vec<usize>,
    pub selected: usize,
    pub visual: bool,
    confident: bool,
}

impl Quiz {
    pub fn switch(&mut self, mode: Mode) {
        if self.mode != mode {
            *self = Self {
                mode,
                ..Default::default()
            };
        }
    }
    pub fn clear(&mut self) {
        *self = Self {
            mode: self.mode,
            ..Default::default()
        };
    }
    pub fn edit(&mut self, text: &str) {
        self.query = Question::new(&text.replace(['\n', '\r'], " ")).text();
        self.visual = false;
        self.selected = 0;
        (self.results, self.confident) = search::find(self.mode, &self.query);
    }
    pub fn picture(&mut self, result: SkillRead) {
        self.clear();
        self.mode = Mode::Skill;
        self.visual = true;
        self.confident = result.certain;
        self.results = result.ids.into_iter().map(usize::from).collect();
    }
    pub fn select(&mut self, i: usize) {
        if i < self.results.len() {
            self.selected = i;
        }
    }
    pub fn entry(&self, i: usize) -> Option<&'static Entry> {
        catalog(self.mode).entries.get(*self.results.get(i)?)
    }
    pub fn current(&self) -> Option<&'static Entry> {
        self.entry(self.selected)
    }
    pub fn reliable(&self) -> bool {
        self.selected == 0 && self.confident && !self.results.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_is_well_formed_and_passes_full_text_lookup() {
        use std::collections::BTreeSet;
        let mut unique = BTreeSet::new();
        for mode in [Mode::Exam, Mode::Skill] {
            let table = catalog::catalog(mode);
            let mut state = Quiz::default();
            state.switch(mode);
            for (i, item) in table.entries.iter().enumerate() {
                assert!(!item.question.is_empty() && !item.answer.is_empty());
                assert!(
                    unique.insert((item.category, &item.question, &item.answer)),
                    "{item:?}"
                );
                let query = if mode == Mode::Exam {
                    &item.question
                } else {
                    &item.answer
                };
                state.edit(query);
                assert!(state.results.contains(&i), "missing {item:?}");
                if state.reliable() {
                    assert_eq!(
                        state.current().unwrap().answer,
                        item.answer,
                        "failed {query}"
                    );
                }
            }
        }
    }
}
