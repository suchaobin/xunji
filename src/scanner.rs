//! 任务识别只保留结构化结果。用户另选的地图以压缩像素在本次会话保留。
use crate::{
    board::{Board, Side, squares},
    ghost::MAPS,
    session::{App, Field, Mode, Page},
    vision::{BoardRead, ClueRead, Target},
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Off,
    Dialog,
    Picking,
    Reading,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultData {
    Task(ClueRead),
    Position(BoardRead),
    Question(crate::quiz::Question),
    Skill(crate::quiz::SkillRead),
}
pub type Reading = Result<ResultData, &'static str>;

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Scanner {
    pub phase: Phase,
    pub live: bool,
    pub backdrop: bool,
    pub note: String,
    pub failed: bool,
    pending: Option<ResultData>,
    applied: Option<ResultData>,
    success: String,
}

impl Scanner {
    pub fn has_reading(&self) -> bool {
        self.applied.is_some()
    }
    /// The full notebook retains its last entry across a gap. A floating
    /// map has no history or status panel, so only show a current reading.
    pub fn current_task(&self) -> Option<ClueRead> {
        match self.applied {
            Some(ResultData::Task(r)) if self.pending.is_none() && !self.failed => Some(r),
            _ => None,
        }
    }
    pub fn confirming(&self) -> bool {
        self.pending.is_some()
    }
    pub fn running(&self) -> bool {
        matches!(self.phase, Phase::Picking | Phase::Reading)
    }
    pub fn dialog(&self) -> bool {
        self.phase == Phase::Dialog
    }
    pub fn open(&mut self) {
        *self = Self {
            phase: Phase::Dialog,
            ..Self::default()
        };
    }
    pub fn pick(&mut self, live: bool) {
        if self.dialog() {
            self.phase = Phase::Picking;
            self.live = live && !self.backdrop;
            self.note = "请拖选识别区域，Esc 取消".to_owned();
        }
    }
    pub fn begin(&mut self) {
        if self.phase == Phase::Picking {
            self.phase = Phase::Reading;
            self.note = "正在本机识别选区…".to_owned();
        }
    }
    pub fn stop(&mut self, reason: &str, failed: bool) {
        *self = Self {
            note: reason.to_owned(),
            failed,
            ..Self::default()
        };
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
impl App {
    /// Manual edits supersede both a pending result and any previous scan notice.
    pub fn manual_edit(&mut self, field: Field, value: String) {
        self.scan.clear();
        if field == Field::Query {
            self.quiz.edit(&value);
        } else {
            self.ghost.edit(field, value);
        }
    }
    pub fn target(&self) -> Option<Target> {
        match self.page {
            Page::Ghost if self.scan.backdrop => Some(Target::Map),
            Page::Ghost => Some(Target::Clue),
            Page::Board => Some(Target::Board),
            Page::Quiz => Some(if self.quiz.mode == crate::quiz::Mode::Exam {
                Target::Question
            } else {
                Target::Skill
            }),
            Page::Help => None,
        }
    }
    pub fn install_background(&mut self, img: crate::vision::Image<'_>) {
        if self.scan.phase != Phase::Reading || self.target() != Some(Target::Map) {
            return;
        }
        let i = self.ghost.map;
        match crate::atlas::Backdrop::from_selection(i, img) {
            Ok(photo) => {
                self.ghost.images[i] = Some(photo);
                self.ghost.view = crate::atlas::MapMode::Full;
                self.scan.stop("已换成本次选择的小地图，关窗后清除", false);
            }
            Err(e) => self.scan.stop(e, true),
        }
    }
    // Retries are idempotent. Requiring two consecutive matches suppresses transient
    // frames. An error invalidates the pending observation, never the user's last entry.
    pub fn observe(&mut self, reading: Reading) {
        if self.scan.phase != Phase::Reading {
            return;
        }
        let live = self.scan.live;
        let item = match reading {
            Err(reason) => {
                self.scan.pending = None;
                if self.page == Page::Quiz {
                    self.scan.applied = None;
                    self.quiz.clear();
                }
                if live {
                    self.scan.failed = true;
                    self.scan.note = reason.to_owned();
                } else {
                    self.scan.stop(reason, true);
                }
                return;
            }
            Ok(v) => v,
        };
        let target = match item {
            ResultData::Task(_) => Target::Clue,
            ResultData::Position(_) => Target::Board,
            ResultData::Question(_) => Target::Question,
            ResultData::Skill(_) => Target::Skill,
        };
        if Some(target) != self.target() {
            self.scan.stop("已切换页面，识别已停止", false);
            return;
        }
        let interrupted = self.page == Page::Ghost
            && (self.scan.failed || self.scan.pending.is_some_and(|v| v != item));
        self.scan.failed = false;
        if self.scan.applied == Some(item) && !interrupted {
            self.scan.pending = None;
            self.scan.note.clone_from(&self.scan.success);
            return;
        }
        if live && self.scan.pending != Some(item) {
            self.scan.pending = Some(item);
            if self.page == Page::Quiz {
                self.scan.applied = None;
                self.quiz.clear();
                self.scan.note = "正在复核本题…".to_owned();
            } else {
                self.scan.note = "正在复核新画面，暂时保留上次结果".to_owned();
            }
            return;
        }
        let note = match item {
            ResultData::Task(r) => self.apply_task(r),
            ResultData::Position(r) => self.apply_position(r),
            ResultData::Question(q) => {
                self.quiz.edit(&q.text());
                Ok(if self.quiz.current().is_some() {
                    "题干已读入，请核对关键词和题意"
                } else {
                    "没有找到对应条目，可改用关键词搜索"
                }
                .to_owned())
            }
            ResultData::Skill(s) => {
                self.quiz.picture(s);
                Ok(if self.quiz.reliable() {
                    "已比对图标，请核对选项"
                } else {
                    "图标相近，请核对候选或重新框选"
                }
                .to_owned())
            }
        };
        self.scan.pending = None;
        match note {
            Err(reason) => {
                self.scan.applied = None;
                self.observe(Err(reason));
            }
            Ok(message) if live => {
                self.scan.applied = Some(item);
                self.scan.note.clone_from(&message);
                self.scan.success = message;
            }
            Ok(message) => self.scan.stop(&message, false),
        }
    }

    fn apply_task(&mut self, r: ClueRead) -> Result<String, &'static str> {
        let g = &mut self.ghost;
        // A cropped numeric pair cannot identify the scene. Keep the explicitly
        // displayed map and ask for verification instead of silently dropping it.
        let map = r.map.unwrap_or(g.map);
        if map >= MAPS.len() {
            return Err("地图无法确认，请手动选择");
        }
        let kind = r.kind.unwrap_or(g.kind);
        let mut draft = g.clone();
        draft.change(kind, map, g.bias);
        draft.edit(Field::Clue, r.point.to_string());
        draft.needs_map_check = r.map.is_none();
        if draft.plan.is_none() {
            return Err("识别坐标超出所选地图，请核对地图上限");
        }
        *g = draft;
        let extra = if r.map.is_none() {
            "，请核对地图"
        } else if r.kind.is_none() {
            "，请核对类型"
        } else {
            ""
        };
        Ok(format!(
            "{} {} · {}{}，已重算",
            MAPS[map],
            r.point,
            kind.label(),
            extra
        ))
    }
    fn apply_position(&mut self, r: BoardRead) -> Result<String, &'static str> {
        let g = &mut self.game;
        let mut pos = g.pos;
        let old = pos.board;
        let b = r.board;
        let mut turn = None;
        let mut last = None;
        if b == Board::opening() {
            turn = Some(Side::White);
        } else if b == old {
            turn = Some(pos.expected);
            last = pos.last;
        } else if let Some(side) = pos.turn() {
            for at in squares(old.legal(side)) {
                if old.play(side, at) == Some(b) {
                    turn = Some(side.other());
                    last = Some((side, at));
                    break;
                }
            }
        }
        // The computer may already have replied. Exact matches of the displayed
        // legal squares provide a stronger turn signal than parity (passes exist).
        if turn.is_none() && r.highlighted != 0 {
            let m = |s| b.legal(s) & !r.chests;
            let white = m(Side::White) == r.highlighted;
            let black = m(Side::Black) == r.highlighted;
            if white != black {
                turn = Some(if white { Side::White } else { Side::Black });
            }
        }
        let unknown = turn.is_none() && b.legal(Side::White) != 0 && b.legal(Side::Black) != 0;
        pos.board = b;
        pos.last = last;
        pos.expected = turn.unwrap_or(Side::White);
        pos.chests = r.chests & !b.occupied();
        g.set_mode(Mode::Play);
        g.commit(pos);
        let tip = if unknown {
            "暂按白棋，请核对"
        } else {
            match pos.turn() {
                Some(Side::White) => "白棋回合",
                Some(Side::Black) => "黑棋回合",
                None => "已终局",
            }
        };
        Ok(format!(
            "白 {} · 黑 {} · 宝箱 {}，{tip}",
            b.count(Side::White),
            b.count(Side::Black),
            pos.chests.count_ones()
        ))
    }
}
