//! 任务点来自公开玩家路线的近似值，格名按左上至右下编号。
//! 中间四格是初始棋子，不为这些格子编造任务坐标。
use crate::board::Square;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub map: &'static str,
    pub x: u16,
    pub y: u16,
}

impl Place {
    pub fn flag(self) -> bool {
        matches!(self.map, "长寿村" | "傲来国" | "朱紫国")
    }
    pub fn label(self) -> String {
        format!("{} 约 {},{}", self.map, self.x, self.y)
    }
}

const fn p(map: &'static str, x: u16, y: u16) -> Option<Place> {
    Some(Place { map, x, y })
}

#[rustfmt::skip]
const TABLE:[[Option<Place>;8];8] = [
    [p("长寿郊外",102,162),p("西梁女国",37,83),p("长寿村",31,24),p("长寿村",27,72),p("长寿村",82,102),p("长寿村",139,130),p("长寿村",69,140),p("花果山",18,98)],
    [p("长寿村",100,188),p("西梁女国",20,93),p("宝象国",26,95),p("长寿郊外",53,127),p("长寿郊外",93,122),p("长寿郊外",136,111),p("长寿郊外",152,102),p("长寿郊外",179,88)],
    [p("花果山",39,105),p("宝象国",8,61),p("朱紫国",110,23),p("大唐国境",31,230),p("大唐国境",51,188),p("大唐国境",86,266),p("傲来国",37,127),p("花果山",46,81)],
    [p("西梁女国",60,78),p("宝象国",16,19),p("朱紫国",35,65),None,None,p("东海湾",31,11),p("傲来国",59,114),p("花果山",19,72)],
    [p("西梁女国",52,50),p("宝象国",31,12),p("朱紫国",36,95),None,None,p("东海湾",75,11),p("傲来国",40,80),p("花果山",13,44)],
    [p("西梁女国",72,22),p("宝象国",67,3),p("大唐国境",252,226),p("大唐国境",262,140),p("大唐国境",330,89),p("东海湾",10,92),p("傲来国",65,42),p("花果山",25,35)],
    [p("西梁女国",114,9),p("江南野外",8,75),p("江南野外",31,81),p("江南野外",48,50),p("江南野外",112,46),p("江南野外",142,60),p("傲来国",187,19),p("花果山",24,3)],
    [p("大唐境外",43,51),p("建邺城",61,102),p("建邺城",126,130),p("建邺城",159,110),p("建邺城",185,101),p("建邺城",195,71),p("建邺城",250,48),p("建邺城",256,17)]
];

pub fn place(at: Square) -> Option<Place> {
    TABLE[at.row() as usize][at.col() as usize]
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Note {
    #[default]
    Unknown,
    Battle,
    Arrow,
    Flower,
    Rps,
    Challenge,
}

impl Note {
    pub const ALL: [Self; 6] = [
        Self::Battle,
        Self::Arrow,
        Self::Flower,
        Self::Rps,
        Self::Challenge,
        Self::Unknown,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Unknown => "未标",
            Self::Battle => "战斗",
            Self::Arrow => "射箭",
            Self::Flower => "种花",
            Self::Rps => "猜拳",
            Self::Challenge => "挑战",
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Self::Unknown => "",
            Self::Battle => "战",
            Self::Arrow => "箭",
            Self::Flower => "花",
            Self::Rps => "拳",
            Self::Challenge => "挑",
        }
    }
}
