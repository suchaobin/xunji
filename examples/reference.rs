//! 离线文本版由同一题库生成，方便基础文本编辑器查阅。
use std::io::{self, Write};
use xunji::quiz::{Mode, entries};

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let facts = entries(Mode::Exam);
    let skills = entries(Mode::Skill);
    writeln!(out, "寻迹  ·  答题知识库    v{}", env!("CARGO_PKG_VERSION"))?;
    writeln!(
        out,
        "{} 条科举参考问答    /    {} 条教师节技能记录",
        facts.len(),
        skills.len()
    )?;
    writeln!(
        out,
        "用 Ctrl+F 查关键词。包含自编问答和同一知识点的不同问法，无法覆盖全部游戏题目。"
    )?;
    writeln!(
        out,
        "否定题请对照原题选项。技能同名时请核对类别。来源与使用方法见项目 README。"
    )?;
    writeln!(
        out,
        "这份文字版可独立查阅。修改此文件不会改变程序内置题库。"
    )?;
    let mut index = 0;
    for group in [
        "梦幻", "西游", "科举", "诗词", "文学", "典故", "历史", "文化", "地理", "常识",
    ] {
        let block: Vec<_> = facts.iter().filter(|e| e.category == group).collect();
        writeln!(out, "\n━━  {}    {} 条  ━━\n", group, block.len())?;
        for e in block {
            index += 1;
            let extra = if e.extra.is_empty() {
                String::new()
            } else {
                format!("    {}", e.extra)
            };
            writeln!(out, "{index:04}    {}    {}{}", e.question, e.answer, extra)?;
        }
    }
    assert_eq!(index, facts.len());
    writeln!(out, "\n━━  教师节看图说话    技能与法术  ━━")?;
    let mut prev = "";
    for (i, e) in skills.iter().enumerate() {
        if e.question != prev {
            writeln!(out, "\n〔{}〕", e.question)?;
            prev = &e.question;
        }
        writeln!(out, "{:03}    {}    {}", i + 1, e.answer, e.question)?;
    }
    out.flush()
}
