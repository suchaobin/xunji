//! 共享的逻辑坐标、语义控件和绘制命令。桌面版与离线网页使用同一状态机。
use crate::board::{Side, Square};
use crate::engine::Preference;
use crate::ghost::Kind;
use crate::places::Note;
use crate::session::{App, Field, Mode, Page};

mod board_view;
mod floating;
mod ghost_view;
mod map_view;
mod quiz_view;
mod scan_view;
mod scene;
mod shell;
pub use floating::{FLOAT_H, FLOAT_W, floating_map};
pub use scan_view::desktop;
pub use scene::*;
pub use shell::layout;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Page(Page),
    QuizMode(crate::quiz::Mode),
    QuizExample(usize),
    QuizSelect(usize),
    QuizClear,
    Scan,
    Pick(bool),
    Stop,
    ToggleSize,
    MapMode(crate::atlas::MapMode),
    Enlarge,
    ResetCap,
    SetBackdrop,
    ClearBackdrop,
    Theme,
    Type(Kind),
    Maps,
    PickMap(usize),
    Bias,
    Example,
    NewClue,
    Compute,
    Zone(usize),
    Record,
    Remove,
    Mode(Mode),
    Preference(Preference),
    TrialNext(bool),
    Compare,
    AcceptTrial,
    Cell(Square),
    Note(Note),
    Paint(Option<Side>),
    Turn(Side),
    Undo,
    Redo,
    Restart,
    Clear,
    Input(Field),
}

impl App {
    /// 只改变手记，不存在向外部窗口发指令的路径。
    pub fn activate(&mut self, action: Action) -> Option<Field> {
        use Action::*;
        if self.scan.dialog() && !matches!(action, Pick(_) | Stop | ClearBackdrop) {
            return None;
        }
        if self.scan.running()
            && !matches!(
                action,
                Stop | Theme | Zone(_) | Preference(_) | ToggleSize | MapMode(_) | Enlarge
            )
        {
            self.scan.stop("已切回手动，屏幕识别已停止", false);
        } else if !self.scan.running()
            && !self.scan.dialog()
            && !matches!(
                action,
                Theme | Zone(_) | Preference(_) | MapMode(_) | Enlarge
            )
        {
            self.scan.clear();
        }
        let has_target = self.target().is_some();
        let g = &mut self.ghost;
        let b = &mut self.game;
        if self.maps_open && !matches!(action, Maps | PickMap(_)) {
            return None;
        }
        match action {
            Scan => {
                if has_target {
                    self.scan.open();
                }
            }
            Pick(live) => {
                if self.page == crate::session::Page::Quiz && self.scan.dialog() {
                    self.quiz.clear();
                }
                self.scan.pick(live);
            }
            QuizMode(mode) => self.quiz.switch(mode),
            QuizSelect(i) => self.quiz.select(i),
            QuizExample(i) => {
                if let Some(text) = self.quiz.mode.examples().get(i) {
                    self.quiz.edit(text);
                }
            }
            QuizClear => {
                self.quiz.clear();
                return Some(Field::Query);
            }
            ToggleSize => {}
            MapMode(view) => g.view = view,
            Enlarge => {
                if g.map != 0 {
                    g.enlarged = !g.enlarged;
                }
            }
            ResetCap => g.reset_cap(),
            SetBackdrop => {
                if self.page == crate::session::Page::Ghost && g.map != 0 {
                    self.scan.open();
                    self.scan.backdrop = true;
                }
            }
            ClearBackdrop => {
                g.images[g.map] = None;
                g.view = crate::atlas::MapMode::Full;
                self.scan.stop("已恢复参考小地图", false);
            }
            Stop => {
                if self.scan.dialog() {
                    self.scan.clear();
                } else {
                    self.scan.stop("屏幕识别已停止", false);
                }
            }
            Page(p) => {
                g.enlarged = false;
                self.page = p;
            }
            Theme => self.dark = !self.dark,
            Maps => self.maps_open = !self.maps_open,
            PickMap(i) => {
                self.maps_open = false;
                g.select_scene(i);
                return Some(Field::Clue);
            }
            Type(k) => {
                g.change(k, g.map, g.bias);
                return Some(Field::Clue);
            }
            Bias => g.change(g.kind, g.map, !g.bias),
            Example => {
                g.example();
                return Some(Field::Clue);
            }
            NewClue => {
                g.next();
                return Some(Field::Clue);
            }
            Compute => {
                g.compute();
                return Some(g.error.map_or(Field::Clue, |e| e.0));
            }
            Zone(z) => g.jump(z),
            Record => {
                g.save();
                if let Some((which, _)) = g.error {
                    return Some(which);
                }
            }
            Remove => g.remove_last(),
            Mode(m) => b.set_mode(m),
            Preference(p) => b.set_preference(p),
            TrialNext(next) => b.cycle_trial(next),
            Compare => {
                if b.trial().is_some() {
                    b.show_original = !b.show_original;
                }
            }
            AcceptTrial => b.accept_trial(),
            Note(n) => b.note = n,
            Paint(s) => b.paint = s,
            Cell(s) => b.choose(s),
            Turn(s) => b.set_side(s),
            Undo => b.undo(),
            Redo => b.redo(),
            Restart => b.restart(),
            Clear => b.clear_marks(),
            Input(f) => return Some(f),
        }
        None
    }
}
