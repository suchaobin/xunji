use super::Action;
use crate::session::Field;

pub type Color = u32;
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
pub const fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub fn inset(self, d: i32) -> Self {
        rect(self.x + d, self.y + d, self.w - 2 * d, self.h - 2 * d)
    }
    pub fn cx(self) -> i32 {
        self.x + self.w / 2
    }
    pub fn cy(self) -> i32 {
        self.y + self.h / 2
    }
    pub fn right(self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(self) -> i32 {
        self.y + self.h
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Align {
    Left,
    Center,
    Right,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Face {
    Normal,
    Bold,
    Digits,
    Title,
}

#[derive(Debug, Clone)]
pub enum Draw {
    Map(crate::atlas::Panel),
    Shade(Rect, Color, u8),
    Fill(Rect, i32, Color),
    Oval(Rect, Color),
    Line(i32, i32, i32, i32, i32, Color),
    Label(Rect, String, i32, Face, Align, Color),
}

#[derive(Debug, Clone)]
pub struct Item {
    pub bounds: Rect,
    pub action: Action,
    pub label: String,
    pub selected: bool,
    pub enabled: bool,
    pub value: String,
}

#[derive(Debug, Clone)]
pub struct Frame {
    pub w: i32,
    pub h: i32,
    pub ops: Vec<Draw>,
    pub items: Vec<Item>,
    pub colors: Palette,
    pub compact: bool,
    pub summary: String,
    pub pointer_label: Option<Rect>,
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg: Color,
    pub panel: Color,
    pub sub: Color,
    pub line: Color,
    pub border: Color,
    pub ink: Color,
    pub muted: Color,
    pub jade: Color,
    pub accent: Color,
    pub soft: Color,
    pub gold: Color,
    pub sand: Color,
    pub alert: Color,
    pub plot: Color,
    pub grid: Color,
    pub band: Color,
    pub input: Color,
    pub dim: Color,
}

pub const WHITE: Color = 0xffffff;
pub const NAVY: Color = 0x133945;
pub const MINT: Color = 0x9fdfc6;
pub const SUN: Color = 0xf4c574;
pub const BUTTON: Color = 0x116858;
pub const FOCUS: Color = 0xd88519;
pub const LIGHT: Palette = Palette {
    bg: 0xf0f3f1,
    panel: 0xffffff,
    sub: 0xf4f7f6,
    line: 0xd9e2df,
    border: 0x829b95,
    ink: 0x173539,
    muted: 0x4e6567,
    jade: 0x086252,
    accent: 0x086252,
    soft: 0xdff3ea,
    gold: 0x855210,
    sand: 0xfff2d7,
    alert: 0xa23724,
    plot: 0xf4f8f6,
    grid: 0xc7d9d2,
    band: 0xb4e4cc,
    input: 0xfbfdfc,
    dim: 0x677a78,
};
pub const DARK: Palette = Palette {
    bg: 0x0e1b22,
    panel: 0x192c34,
    sub: 0x213842,
    line: 0x34515b,
    border: 0x77989d,
    ink: 0xebf4f2,
    muted: 0xb1c9cb,
    jade: 0x95e3c7,
    accent: 0x93e5c5,
    soft: 0x1b4b46,
    gold: 0xffd68c,
    sand: 0x4a3c23,
    alert: 0xffb0a1,
    plot: 0x15272e,
    grid: 0x34545c,
    band: 0x245f54,
    input: 0x12252b,
    dim: 0x96abad,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Primary,
    Quiet,
    On,
    Outline,
    Warm,
    Disabled,
}

impl Frame {
    pub fn new(w: i32, h: i32, dark: bool, compact: bool) -> Self {
        let colors = if dark { DARK } else { LIGHT };
        Self {
            w,
            h,
            ops: vec![Draw::Fill(rect(0, 0, w, h), 0, colors.bg)],
            items: Vec::new(),
            colors,
            compact,
            summary: String::new(),
            pointer_label: None,
        }
    }
    pub fn maps(&self) -> impl Iterator<Item = &crate::atlas::Panel> {
        self.ops.iter().filter_map(|op| match op {
            Draw::Map(map) => Some(map),
            _ => None,
        })
    }
    pub fn fill(&mut self, r: Rect, radius: i32, c: Color) {
        if r.w > 0 && r.h > 0 {
            self.ops
                .push(Draw::Fill(r, radius.min(r.w / 2).min(r.h / 2), c));
        }
    }
    pub fn circle(&mut self, x: i32, y: i32, r: i32, c: Color) {
        self.ops
            .push(Draw::Oval(rect(x - r, y - r, r * 2, r * 2), c));
    }
    pub fn rule(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, w: i32, c: Color) {
        self.ops.push(Draw::Line(x1, y1, x2, y2, w, c));
    }
    pub fn outline(&mut self, r: Rect, radius: i32, width: i32, border: Color, fill: Color) {
        self.fill(r, radius, border);
        self.fill(r.inset(width), (radius - width).max(0), fill);
    }
    pub fn panel(&mut self, r: Rect) {
        self.outline(r, 14, 1, self.colors.line, self.colors.panel);
    }
    pub fn text(
        &mut self,
        r: Rect,
        s: impl Into<String>,
        size: i32,
        face: Face,
        align: Align,
        c: Color,
    ) {
        self.ops
            .push(Draw::Label(r, s.into(), size, face, align, c));
    }
    pub fn left(&mut self, r: Rect, s: impl Into<String>, size: i32, c: Color) {
        self.text(r, s, size, Face::Normal, Align::Left, c);
    }
    pub fn strong(&mut self, r: Rect, s: impl Into<String>, size: i32, c: Color) {
        self.text(r, s, size, Face::Bold, Align::Left, c);
    }
    pub fn right(&mut self, r: Rect, s: impl Into<String>, size: i32, c: Color) {
        self.text(r, s, size, Face::Normal, Align::Right, c);
    }
    pub fn center(&mut self, r: Rect, s: impl Into<String>, size: i32, c: Color) {
        self.text(r, s, size, Face::Normal, Align::Center, c);
    }
    pub fn mark(&mut self, bounds: Rect, action: Action, label: impl Into<String>, selected: bool) {
        self.items.push(Item {
            bounds,
            action,
            label: label.into(),
            selected,
            enabled: true,
            value: String::new(),
        });
    }
    pub fn button(&mut self, r: Rect, action: Action, label: &str, style: Style) {
        let p = self.colors;
        let (fill, ink, border) = match style {
            Style::Primary => (BUTTON, WHITE, BUTTON),
            Style::Quiet => (p.sub, p.muted, p.sub),
            Style::On => (p.soft, p.jade, p.jade),
            Style::Outline => (p.panel, p.ink, p.border),
            Style::Warm => (p.sand, p.gold, p.gold),
            Style::Disabled => (p.sub, p.dim, p.line),
        };
        self.outline(r, 8, 1, border, fill);
        let face = if matches!(style, Style::Primary | Style::On | Style::Warm) {
            Face::Bold
        } else {
            Face::Normal
        };
        let font = if r.w < 54 {
            13
        } else if r.h >= 42 {
            16
        } else {
            14
        };
        self.text(r, label, font, face, Align::Center, ink);
        self.items.push(Item {
            bounds: r,
            action,
            label: label.to_owned(),
            selected: matches!(style, Style::On | Style::Warm),
            enabled: style != Style::Disabled,
            value: String::new(),
        });
    }
    pub fn field(&mut self, r: Rect, f: Field, value: &str, hint: &str, err: bool) {
        let p = self.colors;
        self.outline(r, 8, 1, if err { p.alert } else { p.border }, p.input);
        self.items.push(Item {
            bounds: r,
            action: Action::Input(f),
            label: f.title().into(),
            selected: false,
            enabled: true,
            value: value.to_owned(),
        });
        if value.is_empty() {
            self.left(rect(r.x + 12, r.y, r.w - 20, r.h), hint, 14, p.muted);
        }
    }
    pub fn item_at(&self, x: i32, y: i32) -> Option<usize> {
        self.items
            .iter()
            .position(|i| i.enabled && i.bounds.contains(x, y))
    }
    pub fn index(&self, a: Action) -> Option<usize> {
        self.items.iter().position(|i| i.enabled && i.action == a)
    }
    pub fn heading(&mut self, x: i32, y: i32, w: i32, text: &str) {
        self.fill(rect(x, y + 6, 4, 18), 2, self.colors.jade);
        self.strong(rect(x + 13, y, w - 13, 30), text, 19, self.colors.ink);
    }
}
