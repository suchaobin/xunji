//! 所有状态只留在本进程内。棋局、标注和历史都有明确上限。
use crate::board::{Board, Side, Square};
use crate::engine::{Analysis, Choice, Preference, analyze};
use crate::ghost::{Kind, MAPS, Plan, Point, Query, Record, suggested_cap};
use crate::places::{Note, place};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Ghost,
    Board,
    Help,
    Quiz,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Play,
    Chests,
    Edit,
    Notes,
    Preview,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub board: Board,
    pub expected: Side,
    pub last: Option<(Side, Square)>,
    pub chests: u64,
    pub notes: [Note; 64],
}

impl Default for Position {
    fn default() -> Self {
        Self {
            board: Board::opening(),
            expected: Side::White,
            last: None,
            chests: 0,
            notes: [Note::Unknown; 64],
        }
    }
}

impl Position {
    pub fn turn(self) -> Option<Side> {
        self.board.to_play(self.expected)
    }
    pub fn skipped(self) -> bool {
        self.turn() == Some(self.expected.other())
    }
    pub fn legal(self) -> u64 {
        self.turn().map_or(0, |s| self.board.legal(s))
    }
    pub fn result(self) -> String {
        match self.board.diff(Side::White) {
            0 => "双方平局".to_owned(),
            n if n > 0 => format!("白棋胜 {n} 子"),
            n => format!("黑棋胜 {} 子", -n),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Game {
    pub pos: Position,
    pub mode: Mode,
    pub show_original: bool,
    pub paint: Option<Side>,
    pub prefer: Preference,
    pub note: Note,
    pub inspect: Option<Square>,
    pub analysis: Analysis,
    pub choices: Vec<Choice>,
    pub notice: Option<&'static str>,
    past: Vec<Position>,
    future: Vec<Position>,
    analyzed: Option<(Board, Side)>,
    // 从推荐落点再算一次对方局面，与实际记下这一步时使用的预算一致。
    // 若对局沿着预测进行，直接复用这个结果。
    forecast: Option<(Board, Side, Analysis)>,
}

impl Default for Game {
    fn default() -> Self {
        let mut game = Self {
            pos: Position::default(),
            mode: Mode::Play,
            show_original: false,
            paint: Some(Side::White),
            prefer: Preference::Position,
            note: Note::Unknown,
            inspect: None,
            analysis: Analysis::default(),
            choices: Vec::new(),
            notice: None,
            past: Vec::new(),
            future: Vec::new(),
            analyzed: None,
            forecast: None,
        };
        game.refresh();
        game
    }
}

impl Game {
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }
    /// 试算独立于记谱和悔棋栈，只有确认时才记录手选的落点。
    pub fn trial(&self) -> Option<(usize, Choice, Board)> {
        if self.mode != Mode::Preview {
            return None;
        }
        let at = self.inspect?;
        let i = self.choices.iter().position(|c| c.at == at)?;
        Some((
            i,
            self.choices[i],
            self.pos.board.play(self.pos.turn()?, at)?,
        ))
    }
    pub fn cycle_trial(&mut self, next: bool) {
        let Some((i, _, _)) = self.trial() else {
            return;
        };
        let n = self.choices.len();
        let j = if next { (i + 1) % n } else { (i + n - 1) % n };
        self.choose(self.choices[j].at);
    }
    pub fn accept_trial(&mut self) {
        if let Some((_, c, _)) = self.trial() {
            self.mode = Mode::Play;
            self.choose(c.at);
        }
    }
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        if mode == Mode::Notes {
            self.note = Note::Unknown;
        }
        self.inspect = None;
        self.notice = None;
        self.refresh();
    }
    pub fn set_preference(&mut self, pref: Preference) {
        self.prefer = pref;
        self.notice = None;
        self.inspect = None;
        self.refresh();
    }
    fn refresh(&mut self) {
        self.show_original = false;
        if self.mode == Mode::Edit {
            self.choices.clear();
            return;
        }
        if let Some(side) = self.pos.turn() {
            if self.analyzed != Some((self.pos.board, side)) {
                self.analysis = match self.forecast.take() {
                    Some((board, turn, cached)) if board == self.pos.board && side == turn => {
                        cached
                    }
                    _ => analyze(self.pos.board, side),
                };
                self.analyzed = Some((self.pos.board, side));
            }
            self.choices = self.analysis.ranked(side, self.prefer, self.pos.chests);
            let selected = if self.mode == Mode::Preview {
                let i = self
                    .choices
                    .iter()
                    .position(|c| Some(c.at) == self.inspect)
                    .unwrap_or(0);
                self.inspect = self.choices.get(i).map(|c| c.at);
                i
            } else {
                0
            };
            let other = side.other();
            if (self.mode == Mode::Play && side == Side::White || self.mode == Mode::Preview)
                && let Some(first) = self.choices.get_mut(selected)
                && first.replies != 0
                && let Some(board) = self.pos.board.play(side, first.at)
            {
                if !matches!(&self.forecast, Some((b, s, _)) if *b == board && *s==other) {
                    self.forecast = Some((board, other, analyze(board, other)));
                }
                first.reply = self
                    .forecast
                    .as_ref()
                    .and_then(|(_, _, a)| a.choices.first())
                    .map(|c| c.at);
            }
        } else {
            self.choices.clear();
            self.analyzed = None;
            self.forecast = None;
            self.analysis = Analysis::default();
        }
    }
    pub(crate) fn commit(&mut self, p: Position) {
        if p == self.pos {
            return;
        }
        if self.past.len() >= 256 {
            self.past.remove(0);
        }
        self.past.push(self.pos);
        self.future.clear();
        self.pos = p;
        self.notice = None;
        self.refresh();
    }
    pub fn undo(&mut self) {
        if let Some(p) = self.past.pop() {
            self.future.push(self.pos);
            self.pos = p;
            self.inspect = None;
            self.notice = None;
            self.refresh();
        }
    }
    pub fn redo(&mut self) {
        if let Some(p) = self.future.pop() {
            self.past.push(self.pos);
            self.pos = p;
            self.inspect = None;
            self.notice = None;
            self.refresh();
        }
    }
    pub fn restart(&mut self) {
        self.mode = Mode::Play;
        self.inspect = None;
        self.notice = None;
        self.commit(Position {
            notes: self.pos.notes,
            ..Position::default()
        });
        self.refresh();
    }
    pub fn clear_marks(&mut self) {
        match self.mode {
            Mode::Chests => self.commit(Position {
                chests: 0,
                ..self.pos
            }),
            Mode::Notes => self.commit(Position {
                notes: [Note::Unknown; 64],
                ..self.pos
            }),
            Mode::Edit => self.commit(Position {
                board: Board::default(),
                last: None,
                chests: 0,
                ..self.pos
            }),
            Mode::Play | Mode::Preview => {}
        }
        self.inspect = None;
    }
    pub fn set_side(&mut self, side: Side) {
        if self.mode == Mode::Edit {
            self.commit(Position {
                expected: side,
                last: None,
                ..self.pos
            });
        }
    }
    pub fn choose(&mut self, sq: Square) {
        self.notice = None;
        if self.mode == Mode::Preview && self.pos.legal() & sq.bit() == 0 {
            self.notice = Some("只能试算当前合法的空格");
            return;
        }
        self.inspect = Some(sq);
        let mut next = self.pos;
        match self.mode {
            Mode::Preview => {
                self.refresh();
                return;
            }
            Mode::Play => {
                let Some(side) = self.pos.turn() else {
                    self.notice = Some("双方都无法落子，本局结束");
                    return;
                };
                let Some(board) = self.pos.board.play(side, sq) else {
                    self.notice = Some(if self.pos.board.get(sq).is_some() {
                        "此格已有棋子，可切到校正模式"
                    } else {
                        "此格不能翻子，请点有标记的空格"
                    });
                    return;
                };
                next.board = board;
                next.expected = side.other();
                next.last = Some((side, sq));
                next.chests &= !sq.bit();
            }
            Mode::Chests => {
                if self.pos.board.get(sq).is_some() || place(sq).is_none() {
                    self.notice = Some("请在非中心的空格标记宝箱");
                    return;
                }
                if self.pos.chests.count_ones() >= 3 && self.pos.chests & sq.bit() == 0 {
                    self.notice = Some("最多标三个宝箱，再点原格可取消");
                    return;
                }
                next.chests ^= sq.bit();
            }
            Mode::Edit => {
                next.board.set(sq, self.paint);
                next.chests &= !sq.bit();
                next.last = None;
            }
            Mode::Notes => {
                if place(sq).is_none() {
                    self.notice = Some("中心四格没有任务点");
                    return;
                }
                if self.note == Note::Unknown {
                    return;
                }
                let slot = &mut next.notes[sq.index()];
                *slot = if *slot == self.note {
                    Note::Unknown
                } else {
                    self.note
                };
            }
        }
        self.commit(next);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Clue,
    Limit,
    Actual,
    Query,
}
impl Field {
    pub const ALL: [Self; 3] = [Self::Clue, Self::Limit, Self::Actual];
    pub const DESKTOP: [Self; 4] = [Self::Clue, Self::Limit, Self::Actual, Self::Query];
    pub fn index(self) -> usize {
        match self {
            Self::Clue => 0,
            Self::Limit => 1,
            Self::Actual => 2,
            Self::Query => 3,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Clue => "任务坐标",
            Self::Limit => "地图右上限",
            Self::Actual => "实际坐标",
            Self::Query => "答题关键词",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Ghost {
    pub view: crate::atlas::MapMode,
    pub(crate) needs_map_check: bool,
    pub enlarged: bool,
    pub images: [Option<crate::atlas::Backdrop>; MAPS.len()],
    pub kind: Kind,
    pub map: usize,
    pub bias: bool,
    pub example: bool,
    pub entries: [String; 3],
    pub plan: Option<Plan>,
    pub error: Option<(Field, &'static str)>,
    pub zone: usize,
    pub records: Vec<Record>,
    pub recorded: Option<Record>,
    caps: [String; MAPS.len()],
}

impl Default for Ghost {
    fn default() -> Self {
        let caps =
            std::array::from_fn(|i| suggested_cap(i).map(|p| p.to_string()).unwrap_or_default());
        let mut g = Self {
            view: crate::atlas::MapMode::Full,
            needs_map_check: false,
            enlarged: false,
            images: std::array::from_fn(|_| None),
            kind: Kind::Small,
            map: 1,
            bias: true,
            example: true,
            entries: ["266, 113".into(), caps[1].clone(), String::new()],
            plan: None,
            error: None,
            zone: 0,
            records: Vec::new(),
            recorded: None,
            caps,
        };
        g.compute();
        g
    }
}

impl Ghost {
    pub fn background(&self) -> Option<crate::atlas::Backdrop> {
        self.images
            .get(self.map)?
            .clone()
            .or_else(|| crate::atlas::reference(self.map))
    }
    pub fn reset_cap(&mut self) {
        if let Some(limit) = suggested_cap(self.map) {
            self.caps[self.map] = limit.to_string();
            self.edit(Field::Limit, limit.to_string());
        }
    }
    pub fn get(&self, field: Field) -> &str {
        self.entries.get(field.index()).map_or("", String::as_str)
    }
    pub fn edit(&mut self, field: Field, value: String) {
        if field == Field::Query || self.get(field) == value {
            return;
        }
        self.entries[field.index()] = value;
        if field == Field::Clue {
            self.needs_map_check = false;
        }
        self.error = None;
        self.recorded = None;
        if field != Field::Actual {
            self.example = false;
            self.entries[2].clear();
            if field == Field::Limit {
                self.caps[self.map].clone_from(&self.entries[1]);
            }
            self.compute();
        } else if self.plan.is_none() {
            self.compute();
        }
    }
    /// Switching scenes in the demo always shows a range. No generated
    /// coordinate may replace a field that has been entered or scanned.
    pub fn select_scene(&mut self, map: usize) {
        if map >= MAPS.len() {
            return;
        }
        self.needs_map_check = false;
        if map == self.map {
            return;
        }
        let demo = self.example && self.get(Field::Actual).is_empty();
        if demo && let Some(default) = suggested_cap(map) {
            let limit = Point::parse(&self.caps[map]).unwrap_or(default);
            let clue = match map {
                1 => Point::new(266, 113),
                2 => Point::new(154, 65),
                _ => Point::new(limit.x * 11 / 20, limit.y * 9 / 20),
            };
            self.entries[0] = Point::new(clue.x.min(limit.x), clue.y.min(limit.y)).to_string();
            self.view = crate::atlas::MapMode::Full;
        }
        self.change(self.kind, map, self.bias);
        self.example = demo;
    }
    pub fn change(&mut self, kind: Kind, map: usize, bias: bool) {
        if map >= MAPS.len() {
            return;
        }
        if self.map != map {
            if self.map == 0 || map == 0 {
                self.view = crate::atlas::MapMode::Full;
            }
            if map == 0 {
                self.enlarged = false;
            }
            self.map = map;
            self.entries[1].clone_from(&self.caps[map]);
        }
        self.kind = kind;
        self.bias = bias;
        self.entries[2].clear();
        self.example = false;
        self.recorded = None;
        self.compute();
    }
    pub fn next(&mut self) {
        self.needs_map_check = false;
        self.entries[0].clear();
        self.entries[2].clear();
        self.plan = None;
        self.zone = 0;
        self.recorded = None;
        self.error = None;
        self.example = false;
    }
    pub fn example(&mut self) {
        self.needs_map_check = false;
        self.view = crate::atlas::MapMode::Full;
        self.enlarged = false;
        self.map = 1;
        self.entries[0] = "266, 113".into();
        self.entries[1] = suggested_cap(1).unwrap().to_string();
        self.change(Kind::Small, 1, true);
        self.example = true;
    }
    fn build(&self) -> Result<Plan, (Field, &'static str)> {
        let clue = Point::parse(self.get(Field::Clue)).map_err(|s| (Field::Clue, s))?;
        let raw = self.get(Field::Limit).trim();
        let cap = if raw.is_empty() {
            suggested_cap(self.map)
        } else {
            Some(Point::parse(raw).map_err(|_| (Field::Limit, "上限需填 X,Y，或留空"))?)
        };
        let q = Query {
            clue,
            kind: self.kind,
            map: self.map,
            cap,
            use_bias: self.bias,
        };
        Plan::make(q, &self.records).map_err(|s| (Field::Limit, s))
    }
    pub fn compute(&mut self) {
        self.zone = 0;
        self.error = None;
        self.recorded = None;
        match self.build() {
            Ok(p) => self.plan = Some(p),
            Err(e) => {
                self.error = Some(e);
                self.plan = None;
            }
        }
    }
    pub fn save(&mut self) {
        let Some(plan) = self.plan.as_ref() else {
            self.compute();
            return;
        };
        let actual = match Point::parse(self.get(Field::Actual)) {
            Ok(p) => p,
            Err(_) => {
                self.error = Some((Field::Actual, "请填写实际坐标，例如 291,88"));
                return;
            }
        };
        let record = plan.record(actual);
        self.error = None;
        if self.records.iter().any(|r| {
            r.actual == actual
                && r.query.kind == self.kind
                && r.query.map == self.map
                && r.query.clue == plan.query.clue
        }) {
            self.error = Some((Field::Actual, "相同记录已存在，未重复计入"));
            return;
        }
        if self.records.len() >= 256 {
            self.records.remove(0);
        }
        self.records.push(record);
        self.recorded = Some(record);
    }
    pub fn remove_last(&mut self) {
        if let Some(last) = self.records.pop() {
            if Some(last) == self.recorded {
                self.recorded = None;
                self.entries[2].clear();
            }
            self.error = None;
            if !self.get(Field::Clue).is_empty() {
                self.compute();
            }
        }
    }
    pub fn jump(&mut self, z: usize) {
        if self.plan.as_ref().is_some_and(|p| z < p.zones.len()) {
            self.zone = z;
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct App {
    pub quiz: crate::quiz::Quiz,
    pub scan: crate::scanner::Scanner,
    pub page: Page,
    pub game: Game,
    pub ghost: Ghost,
    pub maps_open: bool,
    pub dark: bool,
}
