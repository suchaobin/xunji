//! 手工棋局的有限深度分析。每个候选都使用独立的完整窗口，
//! 不把剪枝给出的上下界当成候选的准确分数。预算耗尽只保留整轮结果。
//! 这里没有随机数、时钟、线程或对外部程序的访问。
use crate::board::{Board, CORNERS, EDGES, Side, Square, neighbors, squares};
use crate::places::{Place, place};
use std::cmp::Reverse;

const WIN: i32 = 100_000;
const INF: i32 = 200_000;
const BUDGET: usize = 82_000;
const REACH_END: u32 = 8;
const DIAGONALS: u64 = 0x0042_0000_0000_4200;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preference {
    #[default]
    Position,
    Treasure,
    Travel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub at: Square,
    pub gain: u32,
    /// 当前一方视角，数值仅用于同一局面下的排序。
    pub score: i32,
    /// 若对方采用最强防守，可能走的第一步。停手或终局时为 None。
    pub reply: Option<Square>,
    pub replies: u32,
    pub exposes_corner: bool,
    pub ends: bool,
}

impl Choice {
    pub fn reply_text(self) -> String {
        match self.reply {
            Some(pos) => format!("防守推演 {pos}"),
            None if self.ends => "双方终局".into(),
            None => "对方停手".into(),
        }
    }
    pub fn exact_margin(self) -> i32 {
        if self.score.abs() >= WIN {
            self.score - self.score.signum() * WIN
        } else {
            0
        }
    }
    pub fn reason(self, board: Board) -> &'static str {
        if self.ends {
            "落子后终局"
        } else if self.at.corner() {
            "占角，棋子无法再被翻转"
        } else if self.replies == 0 {
            "对方无棋可下，可继续落子"
        } else if self.exposes_corner {
            "留意对方下一手可占角"
        } else if self.at.near_corner() & !board.occupied() != 0 {
            "靠近空角，注意后续防守"
        } else if self.at.edge() {
            "沿边展开，保留后续落点"
        } else if self.replies <= 3 {
            "限制对方下一手的选择"
        } else {
            "比较后续落点和边角得失"
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Analysis {
    pub choices: Vec<Choice>,
    pub depth: u32,
    pub exact: bool,
    pub nodes: usize,
}

impl Analysis {
    /// 只在白方使用偏好。走到终局时先保胜负，再按偏好挑选落点。
    pub fn ranked(&self, side: Side, prefer: Preference, chests: u64) -> Vec<Choice> {
        let mut result = self.choices.clone();
        result.sort_unstable_by_key(|c| {
            let chest = side == Side::White && chests & c.at.bit() != 0;
            let flag = side == Side::White && place(c.at).is_some_and(Place::flag);
            let extra = match prefer {
                Preference::Position => false,
                Preference::Treasure => chest,
                Preference::Travel => flag,
            };
            let outcome = if self.exact || c.score.abs() >= WIN {
                c.score.signum()
            } else {
                0
            };
            (
                Reverse(outcome),
                Reverse(extra),
                Reverse(c.score),
                Reverse(chest),
                Reverse(flag),
                c.at,
            )
        });
        result
    }
}

// 与已占角同色、从角连续延伸的边子不可被翻走，按两条边去重计数。
fn anchored(bits: u64) -> i32 {
    let mut fixed = 0;
    for s in squares(bits & CORNERS) {
        let start = s.index() as i32;
        for d in [
            if s.col() == 0 { 1 } else { -1 },
            if s.row() == 0 { 8 } else { -8 },
        ] {
            for i in 1..7 {
                let mark = 1u64 << (start + d * i);
                if mark & bits == 0 {
                    break;
                }
                fixed |= mark;
            }
        }
    }
    fixed.count_ones() as i32
}

#[inline]
fn balance(mask: u64, ours: u64, theirs: u64) -> i32 {
    (ours & mask).count_ones() as i32 - (theirs & mask).count_ones() as i32
}

fn evaluation(board: Board, who: Side, moves: u64) -> i32 {
    let them = who.other();
    let ours = board.bits(who);
    let theirs = board.bits(them);
    let empty = !board.occupied();
    let foe_moves = board.legal(them);
    let vacant_corner_zone = neighbors(CORNERS & empty);
    let mobility = moves.count_ones() as i32 - foe_moves.count_ones() as i32;
    let proximity = (neighbors(theirs) & empty).count_ones() as i32
        - (neighbors(ours) & empty).count_ones() as i32;
    let weight = match board.empty() {
        0..=12 => 8,
        13..=24 => 2,
        25..=44 => 0,
        _ => -1,
    };
    460 * balance(CORNERS, ours, theirs)
        + 148 * balance(CORNERS, moves, foe_moves)
        + 52 * (anchored(ours) - anchored(theirs))
        - 112 * balance(vacant_corner_zone & DIAGONALS, ours, theirs)
        - 46 * balance(vacant_corner_zone & EDGES, ours, theirs)
        + 9 * balance(EDGES & !CORNERS, ours, theirs)
        + 16 * mobility
        + 4 * proximity
        - 7 * balance(neighbors(empty), ours, theirs)
        + weight * board.diff(who)
}

fn end_score(b: Board, side: Side) -> i32 {
    let d = b.diff(side);
    d.signum() * WIN + d
}

fn order_key(at: Square, b: Board) -> i32 {
    if at.corner() {
        40
    } else if at.near_corner() & !b.occupied() != 0 {
        -30
    } else if at.edge() {
        8
    } else {
        0
    }
}

struct Search {
    left: usize,
}

impl Search {
    fn solve(
        &mut self,
        b: Board,
        side: Side,
        depth: u32,
        mut alpha: i32,
        beta: i32,
    ) -> Option<(i32, Option<Square>)> {
        self.left = self.left.checked_sub(1)?;
        let moves = b.legal(side);
        if moves == 0 {
            if b.legal(side.other()) == 0 {
                return Some((end_score(b, side), None));
            }
            // 停手不消耗一层，一次深度代表实际落一子。
            let (s, _) = self.solve(b, side.other(), depth, -beta, -alpha)?;
            return Some((-s, None));
        }
        if depth == 0 {
            return Some((evaluation(b, side, moves), None));
        }
        // 用栈上缓冲区按角、边、行动力排序，搜索过程中不做堆分配。
        let mut buf = [(0_i32, Square::of(0).unwrap(), 0_u64); 64];
        let mut n = 0;
        for at in squares(moves) {
            let flip = b.flips(side, at);
            let mut priority = order_key(at, b);
            if depth >= 3 {
                let next = b.with_capture(side, at, flip);
                priority -= next.legal(side.other()).count_ones() as i32;
            }
            buf[n] = (priority, at, flip);
            n += 1;
        }
        buf[..n].sort_unstable_by_key(|&(p, s, _)| (Reverse(p), s));
        let mut best = -INF;
        let mut reply = None;
        for &(_, at, flip) in &buf[..n] {
            let child = b.with_capture(side, at, flip);
            let (s, _) = self.solve(child, side.other(), depth - 1, -beta, -alpha)?;
            if -s > best {
                best = -s;
                reply = Some(at);
                alpha = alpha.max(best);
                if alpha >= beta {
                    break;
                }
            }
        }
        Some((best, reply))
    }

    fn layer(&mut self, b: Board, side: Side, depth: u32) -> Option<Vec<Choice>> {
        let mut choices = Vec::new();
        for at in squares(b.legal(side)) {
            let flip = b.flips(side, at);
            let next = b.with_capture(side, at, flip);
            let opponent = next.legal(side.other());
            let (s, reply) = self.solve(next, side.other(), depth - 1, -INF, INF)?;
            choices.push(Choice {
                at,
                gain: flip.count_ones(),
                score: -s,
                reply,
                replies: opponent.count_ones(),
                exposes_corner: opponent & CORNERS != 0,
                ends: opponent == 0 && next.legal(side) == 0,
            });
        }
        choices.sort_unstable_by_key(|c| (Reverse(c.score), c.at));
        Some(choices)
    }
}

pub fn analyze(board: Board, side: Side) -> Analysis {
    if board.legal(side) == 0 {
        return Analysis::default();
    }
    let empty = board.empty();
    // 八个空位以内，即使没有剪枝也能完成，最多 8! 种填满棋盘的次序。
    let full = empty <= REACH_END;
    let budget = if full { usize::MAX } else { BUDGET };
    let mut search = Search { left: budget };
    let mut analysis = Analysis::default();
    let first = if full { empty } else { 2 };
    let last = if empty <= 12 { empty } else { 6 };
    for depth in first..=last {
        let Some(choices) = search.layer(board, side, depth) else {
            break;
        };
        analysis.choices = choices;
        analysis.depth = depth;
        analysis.exact = depth == empty;
    }
    analysis.nodes = budget - search.left;
    analysis
}
