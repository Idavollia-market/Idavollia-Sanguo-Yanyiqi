//! 棋盘坐标、兵种和驻地。坐标沿用原图朝向，左吴、下魏、上蜀，右侧为洛阳。

use alloc::{format, string::String, vec::Vec};
use serde::{Deserialize, Serialize};

use crate::roster::START;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Camp {
    Wu,
    Wei,
    Shu,
    Han,
}

impl Camp {
    pub const PLAYERS: [Self; 3] = [Self::Wu, Self::Wei, Self::Shu];

    pub fn name(self) -> &'static str {
        match self {
            Self::Wu => "吴",
            Self::Wei => "魏",
            Self::Shu => "蜀",
            Self::Han => "汉",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Wu => "wu",
            Self::Wei => "wei",
            Self::Shu => "shu",
            Self::Han => "han",
        }
    }

    pub fn next(self) -> Self {
        Self::PLAYERS[(self as usize + 1) % 3]
    }

    fn axes(self, p: Point) -> (i8, i8) {
        match self {
            Self::Wu => (p.0, p.1),
            Self::Wei => (16 - p.1, p.0),
            Self::Shu => (p.1, p.0),
            Self::Han => (16 - p.0, p.1),
        }
    }

    pub fn depth(self, p: Point) -> i8 {
        self.axes(p).0
    }

    pub fn homeland(self, p: Point) -> bool {
        let (forward, lateral) = self.axes(p);
        (0..=4).contains(&forward) && (4..=12).contains(&lateral)
    }

    pub fn palace(self, p: Point) -> bool {
        let (forward, lateral) = self.axes(p);
        (0..=2).contains(&forward) && (7..=9).contains(&lateral)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    King,
    Rook,
    Horse,
    Cannon,
    Elephant,
    Guard,
    Pawn,
    Emperor,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::King => "主帅",
            Self::Rook => "车",
            Self::Horse => "马",
            Self::Cannon => "炮",
            Self::Elephant => "相",
            Self::Guard => "士",
            Self::Pawn => "兵",
            Self::Emperor => "汉帝",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::King => "king",
            Self::Rook => "rook",
            Self::Horse => "horse",
            Self::Cannon => "cannon",
            Self::Elephant => "elephant",
            Self::Guard => "guard",
            Self::Pawn => "pawn",
            Self::Emperor => "emperor",
        }
    }

    pub fn value(self) -> i16 {
        match self {
            Self::King => 1000,
            Self::Emperor => 80,
            Self::Rook => 12,
            Self::Horse | Self::Cannon => 7,
            Self::Elephant | Self::Guard => 3,
            Self::Pawn => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Point(pub i8, pub i8);

impl Point {
    /// 四角山地不含交点，十字棋盘共 225 点。
    pub fn valid(self) -> bool {
        (0..=16).contains(&self.0)
            && (0..=16).contains(&self.1)
            && ((4..=12).contains(&self.0) || (4..=12).contains(&self.1))
    }

    fn index(self) -> usize {
        self.1 as usize * 17 + self.0 as usize
    }

    pub fn label(self) -> String {
        format!("{}{}", (b'A' + self.0 as u8) as char, 17 - self.1)
    }

    pub fn parse(s: &str) -> Option<Self> {
        let (&file, rank) = s.as_bytes().split_first()?;
        if !(b'A'..=b'Q').contains(&file)
            || !(1..=2).contains(&rank.len())
            || rank[0] == b'0'
            || !rank.iter().all(u8::is_ascii_digit)
        {
            return None;
        }
        let rank: i8 = core::str::from_utf8(rank).ok()?.parse().ok()?;
        let p = Self((file - b'A') as i8, 17 - rank);
        p.valid().then_some(p)
    }

    /// 三国盟点是洛阳原图刻印的三个交点，汉帝位于 Q9。
    pub fn envoy(self) -> Option<Camp> {
        match (self.0, self.1) {
            (16, 7) => Some(Camp::Wei),
            (15, 8) => Some(Camp::Wu),
            (16, 9) => Some(Camp::Shu),
            _ => None,
        }
    }
}

pub(super) struct Spec {
    pub home: Camp,
    pub kind: Kind,
    pub name: &'static str,
    pub start: Point,
}

impl Spec {
    pub const fn new(home: Camp, kind: Kind, name: &'static str, x: i8, y: i8) -> Self {
        Self {
            home,
            kind,
            name,
            start: Point(x, y),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(super) struct Man {
    pub owner: Camp,
    pub at: Option<Point>,
}

// 名册固定，预求三位主帅的下标，避免为每个候选着法反复扫描全军。
const KINGS: [usize; 3] = {
    let mut kings = [0; 3];
    let mut i = 0;
    while i < START.len() {
        if matches!(START[i].kind, Kind::King) {
            kings[START[i].home as usize] = i;
        }
        i += 1;
    }
    kings
};
const EMPTY: u8 = u8::MAX;
fn empty_grid() -> [u8; 289] {
    [EMPTY; 289]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Position {
    pub men: Vec<Man>,
    /// 同盟解体后仍保留已使用的外交机会。
    pub treaty_used: bool,
    pub alliance: Option<[Camp; 2]>,
    pub moved: [bool; 3],
    #[serde(skip, default = "empty_grid")]
    grid: [u8; 289],
}

impl Position {
    pub fn opening() -> Self {
        let mut p = Self {
            men: START
                .iter()
                .map(|s| Man {
                    owner: s.home,
                    at: Some(s.start),
                })
                .collect(),
            treaty_used: false,
            alliance: None,
            moved: [false; 3],
            grid: empty_grid(),
        };
        assert!(p.reindex());
        p
    }

    pub fn reindex(&mut self) -> bool {
        self.grid = empty_grid();
        if self.men.len() != START.len() {
            return false;
        }
        for (i, m) in self.men.iter().enumerate() {
            if let Some(at) = m.at {
                if !at.valid() || self.grid[at.index()] != EMPTY {
                    return false;
                }
                self.grid[at.index()] = i as u8;
            }
        }
        true
    }

    pub fn occupant(&self, p: Point) -> Option<usize> {
        let id = self.grid[p.index()];
        (id != EMPTY).then_some(id as usize)
    }

    pub fn king(&self, camp: Camp) -> Option<Point> {
        if camp == Camp::Han {
            return None;
        }
        self.men[KINGS[camp as usize]].at
    }

    pub fn allied(&self, a: Camp, b: Camp) -> bool {
        a == b
            || self
                .alliance
                .is_some_and(|pair| pair.contains(&a) && pair.contains(&b))
    }

    pub fn relocate(&mut self, i: usize, to: Option<Point>) {
        if let Some(old) = self.men[i].at {
            self.grid[old.index()] = EMPTY;
        }
        self.men[i].at = to;
        if let Some(p) = to {
            self.grid[p.index()] = i as u8;
        }
    }

    pub fn eliminate(&mut self, lost: Camp, recipient: Option<Camp>) {
        self.alliance = None;
        for (i, spec) in START.iter().enumerate() {
            if self.men[i].at.is_some() && self.men[i].owner == lost {
                if let Some(owner) = recipient.filter(|_| spec.kind != Kind::King) {
                    self.men[i].owner = owner;
                } else {
                    self.relocate(i, None);
                }
            }
        }
    }

    pub fn bind_han(&mut self, patron: Camp) {
        self.treaty_used = true;
        let partners: Vec<_> = Camp::PLAYERS
            .into_iter()
            .filter(|&c| c != patron && self.king(c).is_some())
            .collect();
        self.alliance = match partners.as_slice() {
            [a, b] => Some([*a, *b]),
            _ => None,
        };
        for (m, s) in self.men.iter_mut().zip(START.iter()) {
            if m.owner == Camp::Han && s.kind != Kind::Emperor {
                m.owner = patron;
            }
        }
    }

    pub fn asset(&self, i: usize) -> String {
        format!("{}_{}", self.men[i].owner.key(), START[i].kind.key())
    }
}
