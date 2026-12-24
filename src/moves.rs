//! 合法着法与将军检测。枚举共享一张试走棋盘，收编与外交变更按完整局面裁决。

use crate::{
    board::{Camp, Kind, Point, Position},
    roster::START,
};
use alloc::{format, string::String, vec::Vec};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Step {
    pub piece: usize,
    pub to: Point,
}

impl Step {
    /// 按走棋方记谱。直进直退记步数，平移、斜行和跳马记目标路。
    pub fn notation(self, pos: &Position) -> String {
        let man = pos.men[self.piece];
        let side = man.owner;
        let from = man.at.unwrap();
        let kind = START[self.piece].kind;
        let piece = match kind {
            Kind::King => side.name(),
            Kind::Rook => "车",
            Kind::Horse => "马",
            Kind::Cannon => "炮",
            Kind::Elephant => "相",
            Kind::Guard => "士",
            Kind::Pawn => "兵",
            Kind::Emperor => "帝",
        };
        let delta = side.depth(self.to) - side.depth(from);
        let direction = match delta.signum() {
            1 => "进",
            -1 => "退",
            _ => "平",
        };
        let file = side.file(from);
        let target = side.file(self.to);
        let end = if file == target {
            const STEPS: [&str; 17] = [
                "零", "一", "二", "三", "四", "五", "六", "七", "八", "九", "十", "十一", "十二",
                "十三", "十四", "十五", "十六",
            ];
            STEPS[delta.unsigned_abs() as usize]
        } else {
            &target
        };
        let mut title = format!("{piece}{file}{direction}{end}");
        // 收编后同一路可能有多枚同类棋子，附将领名以区分。
        if pos.men.iter().enumerate().any(|(i, other)| {
            i != self.piece
                && other.owner == side
                && START[i].kind == kind
                && other.at.is_some_and(|at| side.file(at) == file)
        }) {
            title.push_str(&format!("（{}）", START[self.piece].name));
        }
        title
    }

    pub fn route(self, pos: &Position) -> String {
        format!(
            "{}-{}",
            pos.men[self.piece].at.unwrap().label(),
            self.to.label()
        )
    }
}

const ORTHO: [(i8, i8); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const DIAG: [(i8, i8); 4] = [(1, 1), (-1, 1), (1, -1), (-1, -1)];
const HORSE: [(i8, i8); 8] = [
    (2, 1),
    (2, -1),
    (-2, 1),
    (-2, -1),
    (1, 2),
    (-1, 2),
    (1, -2),
    (-1, -2),
];
const ELEPHANT: [(i8, i8); 4] = [(2, 2), (-2, 2), (2, -2), (-2, -2)];

impl Position {
    fn screens(&self, from: Point, to: Point) -> u8 {
        let dx = (to.0 - from.0).signum();
        let dy = (to.1 - from.1).signum();
        let mut p = Point(from.0 + dx, from.1 + dy);
        let mut n = 0;
        while p != to {
            if !p.valid() {
                return u8::MAX;
            }
            n += self.occupant(p).is_some() as u8;
            p = Point(p.0 + dx, p.1 + dy);
        }
        n
    }

    /// 兵种几何与炮架；判断将军时也使用这一份攻击定义。
    fn reaches(&self, i: usize, from: Point, to: Point, target: Option<usize>) -> bool {
        let s = &START[i];
        let owner = self.men[i].owner;
        let (dx, dy) = ((from.0 - to.0).abs(), (from.1 - to.1).abs());
        let line = dx == 0 || dy == 0;
        if from == to {
            return false;
        }
        match s.kind {
            Kind::Emperor => false,
            Kind::King => {
                (dx + dy == 1 && s.home.palace(to))
                    || (line
                        && target.is_some_and(|j| START[j].kind == Kind::King)
                        && self.screens(from, to) == 0)
            }
            Kind::Guard => dx == 1 && dy == 1 && s.home.palace(to),
            Kind::Elephant => dx == 2 && dy == 2 && s.home.homeland(to),
            Kind::Horse => {
                matches!((dx, dy), (1, 2) | (2, 1))
                    && Point(from.0, to.1).valid()
                    && Point(to.0, from.1).valid()
            }
            Kind::Rook => line && self.screens(from, to) == 0,
            Kind::Cannon => {
                line && (self.moved[owner as usize] || owner.homeland(to))
                    && self.screens(from, to) == target.is_some() as u8
            }
            Kind::Pawn => {
                dx + dy == 1
                    && if s.home.homeland(from) {
                        s.home.depth(to) >= s.home.depth(from)
                    } else {
                        !s.home.homeland(to) || s.home.depth(to) >= 4
                    }
            }
        }
    }

    pub fn attacks_king(&self, side: Camp, victim: Camp) -> bool {
        if side == Camp::Han || self.allied(side, victim) {
            return false;
        }
        let Some(king) = self.king(victim) else {
            return false;
        };
        let target = self.occupant(king);
        self.men.iter().enumerate().any(|(i, m)| {
            m.owner == side && m.at.is_some_and(|from| self.reaches(i, from, king, target))
        })
    }

    /// 列出能攻击主将的公开棋子格位，沿用将军裁决几何。
    pub fn threats(&self, side: Camp) -> Vec<String> {
        let Some(king) = self.king(side) else { return Vec::new() };
        let target = self.occupant(king);
        self.men.iter().enumerate().filter_map(|(i,m)| {
            let from = m.at?;
            (m.owner != Camp::Han && !self.allied(side, m.owner) && self.reaches(i,from,king,target)).then(||from.label())
        }).collect()
    }

    pub fn checked(&self, side: Camp) -> bool {
        let Some(king) = self.king(side) else {
            return false;
        };
        let target = self.occupant(king);
        self.men.iter().enumerate().any(|(i, m)| {
            m.owner != Camp::Han
                && !self.allied(side, m.owner)
                && m.at.is_some_and(|from| self.reaches(i, from, king, target))
        })
    }

    fn can_take(&self, i: usize, j: usize) -> bool {
        let owner = self.men[i].owner;
        let other = self.men[j].owner;
        if other == Camp::Han {
            return !self.treaty_used
                && START[j].kind == Kind::Emperor
                && START[i].kind == Kind::Horse
                && START[i].home == owner;
        }
        !self.allied(owner, other)
    }

    /// 只在已经通过几何检查的着法上调用；也用于判断应将和外交变更后的自将。
    pub fn advance(&mut self, step: Step) {
        let Step { piece, to } = step;
        let side = self.men[piece].owner;
        let captured = self.occupant(to);
        if let Some(j) = captured {
            self.relocate(j, None);
        }
        self.relocate(piece, Some(to));
        self.moved[side as usize] = true;
        if let Some(j) = captured.filter(|&j| START[j].kind == Kind::King) {
            self.eliminate(self.men[j].owner, Some(side));
        }
        if self.treaty_used || START[piece].kind != Kind::Horse || START[piece].home != side {
            return;
        }
        if captured.is_some_and(|j| START[j].kind == Kind::Emperor) {
            self.bind_han(side);
        } else if let Some(ally) = to.envoy().filter(|&ally| ally != side)
            && Camp::PLAYERS.into_iter().all(|c| self.king(c).is_some())
        {
            let patron = Camp::PLAYERS
                .into_iter()
                .find(|&c| c != side && c != ally)
                .unwrap();
            self.bind_han(patron);
        }
    }

    #[cfg(test)]
    pub fn legal(&self, side: Camp, step: Step) -> bool {
        self.clone().try_step(side, step)
    }

    /// 普通试走只需暂移两枚棋子。可能改变整军归属的着法在独立副本上完整结算。
    fn try_step(&mut self, side: Camp, step: Step) -> bool {
        let Step { piece, to } = step;
        if side == Camp::Han || self.men[piece].owner != side || !to.valid() {
            return false;
        }
        let Some(from) = self.men[piece].at else {
            return false;
        };
        let target = self.occupant(to);
        if target.is_some_and(|j| !self.can_take(piece, j))
            || !self.reaches(piece, from, to, target)
        {
            return false;
        }
        if target.is_some_and(|j| matches!(START[j].kind, Kind::King | Kind::Emperor))
            || (!self.treaty_used && START[piece].kind == Kind::Horse && to.envoy().is_some())
        {
            let mut trial = self.clone();
            trial.advance(step);
            return !trial.checked(side);
        }
        if let Some(j) = target {
            self.relocate(j, None);
        }
        self.relocate(piece, Some(to));
        let safe = !self.checked(side);
        self.relocate(piece, Some(from));
        if let Some(j) = target {
            self.relocate(j, Some(to));
        }
        safe
    }

    fn visit_piece(
        &mut self,
        side: Camp,
        piece: usize,
        visit: &mut impl FnMut(Step) -> bool,
    ) -> bool {
        let Some(from) = self.men[piece].at else {
            return false;
        };
        let kind = START[piece].kind;
        let dirs: &[(i8, i8)] = match kind {
            Kind::Emperor => return false,
            Kind::Guard => &DIAG,
            Kind::Elephant => &ELEPHANT,
            Kind::Horse => &HORSE,
            _ => &ORTHO,
        };
        for &(dx, dy) in dirs {
            let mut to = Point(from.0 + dx, from.1 + dy);
            while to.valid() {
                let step = Step { piece, to };
                if self.try_step(side, step) && visit(step) {
                    return true;
                }
                if !matches!(kind, Kind::Rook | Kind::Cannon) {
                    break;
                }
                to = Point(to.0 + dx, to.1 + dy);
            }
        }
        if kind == Kind::King {
            for target in Camp::PLAYERS.into_iter().filter(|&c| c != side) {
                if let Some(to) = self.king(target) {
                    let step = Step { piece, to };
                    if self.try_step(side, step) && visit(step) {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn visit_moves(&self, side: Camp, mut visit: impl FnMut(Step) -> bool) -> bool {
        let mut trial = self.clone();
        self.men
            .iter()
            .enumerate()
            .any(|(i, m)| m.owner == side && trial.visit_piece(side, i, &mut visit))
    }

    pub fn has_move(&self, side: Camp) -> bool {
        self.visit_moves(side, |_| true)
    }

    /// 只接受当前局面唯一匹配的合法棋谱，防止过期或歧义着法误落子。
    pub fn resolve_notation(&self, side: Camp, notation: &str) -> Option<Step> {
        let mut found = None;
        let ambiguous = self.visit_moves(side, |step| {
            step.notation(self) == notation && found.replace(step).is_some()
        });
        if ambiguous { None } else { found }
    }

    pub fn moves(&self, side: Camp) -> Vec<Step> {
        let mut moves = Vec::new();
        self.visit_moves(side, |s| {
            moves.push(s);
            false
        });
        // 离线席位优先吃子、争夺洛阳，其次以靠近敌帅的着法推进对局。
        let goals: Vec<_> = Camp::PLAYERS
            .into_iter()
            .filter(|&c| !self.allied(side, c))
            .filter_map(|c| self.king(c))
            .collect();
        moves.sort_by_cached_key(|s| {
            let capture = self.occupant(s.to).map_or(0, |i| START[i].kind.value());
            let envoy = !self.treaty_used
                && START[s.piece].kind == Kind::Horse
                && s.to.envoy().is_some_and(|c| c != side)
                && goals.len() == 2;
            let dist = goals
                .iter()
                .map(|p| (p.0 - s.to.0).abs() + (p.1 - s.to.1).abs())
                .min()
                .unwrap_or(0);
            (
                core::cmp::Reverse(capture),
                !envoy,
                dist,
                s.piece,
                s.to.0,
                s.to.1,
            )
        });
        moves
    }
}
