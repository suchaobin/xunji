//! 善恶棋的规则层。A1 对应左上角（bit 0），H8 对应右下角。
//! 每一行恰好占一个字节。横向和斜向移位时必须消掉绕行到下一行的位。
use std::fmt;

pub const CORNERS: u64 = 0x8100_0000_0000_0081;
pub const EDGES: u64 = 0xff81_8181_8181_81ff;
const A: u64 = 0x0101_0101_0101_0101;
const H: u64 = A << 7;
const DIRS: [i8; 8] = [-9, -8, -7, -1, 1, 7, 8, 9];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Side {
    #[default]
    White,
    Black,
}

impl Side {
    pub const fn other(self) -> Self {
        match self {
            Self::White => Self::Black,
            Self::Black => Self::White,
        }
    }
    pub const fn name(self) -> &'static str {
        match self {
            Self::White => "白棋",
            Self::Black => "黑棋",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
pub struct Square(u8);

impl Square {
    pub const fn of(index: u8) -> Option<Self> {
        if index < 64 { Some(Self(index)) } else { None }
    }

    pub fn at(row: u8, col: u8) -> Option<Self> {
        (row < 8 && col < 8).then(|| Self(row * 8 + col))
    }

    pub fn parse(s: &str) -> Option<Self> {
        let [a, b] = *s.trim().as_bytes() else {
            return None;
        };
        Self::at(
            b.checked_sub(b'1')?,
            a.to_ascii_uppercase().checked_sub(b'A')?,
        )
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }
    pub const fn row(self) -> u8 {
        self.0 / 8
    }
    pub const fn col(self) -> u8 {
        self.0 % 8
    }
    pub const fn bit(self) -> u64 {
        1 << self.0
    }
    pub const fn corner(self) -> bool {
        self.bit() & CORNERS != 0
    }
    pub const fn edge(self) -> bool {
        self.bit() & EDGES != 0
    }
    pub const fn near_corner(self) -> u64 {
        match (self.row(), self.col()) {
            (0..=1, 0..=1) => 1,
            (0..=1, 6..=7) => 1 << 7,
            (6..=7, 0..=1) => 1 << 56,
            (6..=7, 6..=7) => 1 << 63,
            _ => 0,
        }
    }
}

impl fmt::Display for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", char::from(b'A' + self.col()), self.row() + 1)
    }
}

pub fn squares(mut bits: u64) -> impl Iterator<Item = Square> {
    std::iter::from_fn(move || {
        if bits == 0 {
            return None;
        }
        let i = bits.trailing_zeros() as u8;
        bits &= bits - 1;
        Some(Square(i))
    })
}

#[inline(always)]
fn shift(bits: u64, dir: i8) -> u64 {
    match dir {
        -9 => (bits & !A) >> 9,
        -8 => bits >> 8,
        -7 => (bits & !H) >> 7,
        -1 => (bits & !A) >> 1,
        1 => (bits & !H) << 1,
        7 => (bits & !A) << 7,
        8 => bits << 8,
        9 => (bits & !H) << 9,
        _ => unreachable!(),
    }
}

pub(crate) fn neighbors(bits: u64) -> u64 {
    let lr = shift(bits, 1) | shift(bits, -1);
    let band = bits | lr;
    lr | (band << 8) | (band >> 8)
}

/// 一条线上最多夹住六枚棋子。固定次数的传播也适用于多起点求所有合法着。
#[inline(always)]
fn ray(seed: u64, them: u64, dir: i8) -> u64 {
    let mut line = shift(seed, dir) & them;
    for _ in 0..5 {
        line |= shift(line, dir) & them;
    }
    line
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Board {
    white: u64,
    black: u64,
}

impl Board {
    pub const fn opening() -> Self {
        Self {
            white: (1 << 27) | (1 << 36),
            black: (1 << 28) | (1 << 35),
        }
    }
    pub const fn from_bits(white: u64, black: u64) -> Option<Self> {
        if white & black == 0 {
            Some(Self { white, black })
        } else {
            None
        }
    }
    pub const fn occupied(self) -> u64 {
        self.white | self.black
    }
    pub const fn empty(self) -> u32 {
        self.occupied().count_zeros()
    }
    pub const fn bits(self, side: Side) -> u64 {
        match side {
            Side::White => self.white,
            Side::Black => self.black,
        }
    }
    pub const fn count(self, side: Side) -> u32 {
        self.bits(side).count_ones()
    }
    pub const fn diff(self, side: Side) -> i32 {
        self.count(side) as i32 - self.count(side.other()) as i32
    }
    pub const fn get(self, at: Square) -> Option<Side> {
        if self.white & at.bit() != 0 {
            Some(Side::White)
        } else if self.black & at.bit() != 0 {
            Some(Side::Black)
        } else {
            None
        }
    }
    /// 手工校正一格，不会触发夹子或换手。
    pub fn set(&mut self, at: Square, piece: Option<Side>) {
        self.white &= !at.bit();
        self.black &= !at.bit();
        match piece {
            Some(Side::White) => self.white |= at.bit(),
            Some(Side::Black) => self.black |= at.bit(),
            None => {}
        }
    }
    #[inline]
    pub fn legal(self, side: Side) -> u64 {
        let (us, them) = (self.bits(side), self.bits(side.other()));
        let mut mask = 0;
        for dir in DIRS {
            mask |= shift(ray(us, them, dir), dir);
        }
        mask & !(us | them)
    }
    pub fn flips(self, side: Side, at: Square) -> u64 {
        if self.occupied() & at.bit() != 0 {
            return 0;
        }
        let (us, them) = (self.bits(side), self.bits(side.other()));
        let mut captured = 0;
        for dir in DIRS {
            let line = ray(at.bit(), them, dir);
            if shift(line, dir) & us != 0 {
                captured |= line;
            }
        }
        captured
    }
    pub(crate) fn with_capture(self, side: Side, at: Square, captured: u64) -> Self {
        debug_assert_ne!(captured, 0);
        debug_assert_eq!(self.occupied() & at.bit(), 0);
        let ours = self.bits(side) | captured | at.bit();
        let theirs = self.bits(side.other()) & !captured;
        match side {
            Side::White => Self {
                white: ours,
                black: theirs,
            },
            Side::Black => Self {
                white: theirs,
                black: ours,
            },
        }
    }
    pub fn play(self, side: Side, at: Square) -> Option<Self> {
        let cap = self.flips(side, at);
        (cap != 0).then(|| self.with_capture(side, at, cap))
    }
    /// 应走的一方无棋可下则让手。双方都没有合法着才终局。
    pub fn to_play(self, expected: Side) -> Option<Side> {
        if self.legal(expected) != 0 {
            Some(expected)
        } else if self.legal(expected.other()) != 0 {
            Some(expected.other())
        } else {
            None
        }
    }
}
