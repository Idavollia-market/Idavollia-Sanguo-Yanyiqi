//! 回合、应将、收编与议和。权威状态仅在一次提交中推进，观众和复盘不参与裁决。

use crate::{
    board::{Camp, Kind, Point, Position},
    moves::Step,
    roster::START,
};
use alloc::{
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use plugin_sdk::abi::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct LastMove {
    pub piece: usize,
    pub from: Point,
    pub to: Point,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Offer {
    voter: Camp,
    agreed: [bool; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Game {
    pub room: String,
    pub seats: Vec<PlayerSeatView>,
    pub colors: [Camp; 3],
    pub pos: Position,
    pub turn: Camp,
    pub ply: u32,
    last_turn: [u32; 3],
    quiet: u32,
    offer: Option<Offer>,
    declined: bool,
    // 标准牌桌按所选棋子列出落点；只有当前行动席的交互投影读取此值。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected: Option<usize>,
    pub last: Option<LastMove>,
    pub summary: String,
    pub result: Option<VictoryResult>,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Command {
    Move(Step),
    Select(usize),
    OfferDraw,
    AcceptDraw,
    DeclineDraw,
}

pub(super) fn event(kind: &str, actor: Option<&str>, payload: Value) -> NewEvent {
    NewEvent {
        event_type: kind.into(),
        actor_id: actor.map(ToString::to_string),
        payload,
        visibility: VisibilityScope::Public,
    }
}

impl Game {
    pub fn new(room: String, seats: Vec<PlayerSeatView>, colors: [Camp; 3]) -> Self {
        Self {
            room,
            seats,
            colors,
            pos: Position::opening(),
            turn: Camp::Wu,
            ply: 0,
            last_turn: [0; 3],
            quiet: 0,
            offer: None,
            declined: false,
            selected: None,
            last: None,
            summary: "吴国执绿先行。".into(),
            result: None,
        }
    }

    pub fn seat(&self, c: Camp) -> &PlayerSeatView {
        &self.seats[self.colors.iter().position(|&color| color == c).unwrap()]
    }

    pub fn acting(&self) -> Option<Camp> {
        self.result
            .is_none()
            .then(|| self.offer.as_ref().map_or(self.turn, |o| o.voter))
    }

    pub fn phase(&self) -> Phase {
        let name = if self.result.is_some() {
            "over"
        } else if self.voting() {
            "draw_vote"
        } else {
            "play"
        };
        Phase {
            name: name.into(),
            round_num: 1 + self.ply / 3,
            floor_mode: FloorMode::Sequential,
            active_speaker_id: self.acting().map(|c| self.seat(c).actor_id.clone()),
        }
    }

    pub fn voting(&self) -> bool {
        self.offer.is_some()
    }
    /// 提议者和已经同意议和的席位等待其余方表态。
    pub(super) fn agreed_to_draw(&self, actor_id: &str) -> bool {
        self.offer.as_ref().is_some_and(|offer| {
            Camp::PLAYERS
                .into_iter()
                .any(|camp| offer.agreed[camp as usize] && self.seat(camp).actor_id == actor_id)
        })
    }

    pub fn can_offer(&self) -> bool {
        self.result.is_none() && !self.voting() && !self.declined
    }
    /// 连续无吃子只影响离线席位的提和偏好，任一玩家均可拒绝并继续。
    pub fn prefers_draw(&self) -> bool {
        self.can_offer() && self.quiet >= 24
    }

    pub fn parse(&self, actor: &str, a: &GameAction) -> Result<Command, &'static str> {
        let side = self.acting().ok_or("棋局已结束")?;
        if self.seat(side).actor_id != actor {
            return Err("当前不由该席位行动");
        }
        let fields = a.payload.as_object().ok_or("动作载荷应为对象")?;
        match a.action_type.as_str() {
            "accept_draw" if self.voting() && fields.is_empty() => Ok(Command::AcceptDraw),
            "decline_draw" if self.voting() && fields.is_empty() => Ok(Command::DeclineDraw),
            "offer_draw" if self.can_offer() && fields.is_empty() => Ok(Command::OfferDraw),
            "select_piece" if !self.voting() && fields.len() == 1 => {
                let piece = fields
                    .get("from")
                    .and_then(Value::as_str)
                    .and_then(Point::parse)
                    .and_then(|p| self.pos.occupant(p))
                    .ok_or("请选择有合法着法的己方棋子")?;
                if self.pos.men[piece].owner == side && self.pos.can_move_piece(side, piece) {
                    Ok(Command::Select(piece))
                } else {
                    Err("请选择有合法着法的己方棋子")
                }
            }
            "move_piece" if !self.voting() && fields.len() == 1 => {
                let step = fields
                    .get("route")
                    .and_then(Value::as_str)
                    .and_then(|s| Step::parse(s, &self.pos))
                    .ok_or("请选择棋盘上的起点和落点，例如 A12-C11")?;
                self.pos
                    .legal(side, step)
                    .then_some(Command::Move(step))
                    .ok_or("这步棋违反兵种走法、吃子限制或将帅安全规则")
            }
            _ => Err("当前阶段没有此动作，或载荷包含多余字段"),
        }
    }

    fn next_after(&self, after: Camp) -> Camp {
        let mut next = after.next();
        while self.pos.king(next).is_none() {
            next = next.next();
        }
        next
    }

    fn finish_if_won(&mut self) -> bool {
        let mut live = Camp::PLAYERS
            .into_iter()
            .filter(|&c| self.pos.king(c).is_some());
        let Some(winner) = live.next() else {
            return false;
        };
        if live.next().is_some() {
            return false;
        }
        let summary = format!(
            "{}国一统三国，{}获胜。",
            winner.name(),
            self.seat(winner).display_name
        );
        self.result = Some(VictoryResult {
            winning_teams: vec![winner.key().into()],
            winner_ids: vec![self.seat(winner).actor_id.clone()],
            reason: "last_king".into(),
            summary,
        });
        true
    }

    /// 先确定轮到谁，再裁决其是否有应手。将死时只有能直接吃帅的阵营有资格收编。
    fn settle(&mut self, mut after: Camp, events: &mut Vec<NewEvent>) {
        loop {
            if self.finish_if_won() {
                break;
            }
            let checked: Vec<_> = Camp::PLAYERS
                .into_iter()
                .filter(|&c| c != after && self.pos.checked(c))
                .collect();
            self.turn = match checked.as_slice() {
                [only] => *only,
                _ => self.next_after(after),
            };
            if self.pos.has_move(self.turn) {
                break;
            }
            let lost = self.turn;
            let recipient = Camp::PLAYERS
                .into_iter()
                .filter(|&side| self.pos.attacks_king(side, lost))
                .max_by_key(|&c| self.last_turn[c as usize]);
            let reason = if let Some(c) = recipient {
                format!("{}国被将死，{}国收编其余部。", lost.name(), c.name())
            } else {
                format!("{}国困毙，全部棋子撤离。", lost.name())
            };
            self.pos.eliminate(lost, recipient);
            self.summary.push_str(&reason);
            events.push(event(
                "army_eliminated",
                None,
                json!({"summary":reason,"lost":lost,"recipient":recipient}),
            ));
            after = lost;
        }
        if let Some(result) = &self.result {
            self.summary.push_str(&result.summary);
        }
    }

    fn play(&mut self, step: Step, events: &mut Vec<NewEvent>) {
        let side = self.turn;
        let i = step.piece;
        let from = self.pos.men[i].at.unwrap();
        let captured = self.pos.occupant(step.to);
        let used = self.pos.treaty_used;
        let old_pair = self.pos.alliance;
        let actor = self.seat(side).actor_id.clone();
        self.ply += 1;
        self.last_turn[side as usize] = self.ply;
        self.quiet = if captured.is_some() {
            0
        } else {
            self.quiet + 1
        };
        self.last = Some(LastMove {
            piece: i,
            from,
            to: step.to,
        });
        let take = captured
            .map(|j| format!("，吃{}", START[j].name))
            .unwrap_or_default();
        self.summary = format!(
            "{}·{} {} → {}{}。",
            side.name(),
            START[i].name,
            from.label(),
            step.to.label(),
            take
        );
        events.push(event("piece_moved",Some(&actor),json!({"piece":i,"name":START[i].name,"asset":self.pos.asset(i),
            "from":from.label(),"to":step.to.label(),"captured":captured.map(|j|START[j].name),"summary":self.summary})));
        self.pos.advance(step);
        self.declined = false;
        if !used && self.pos.treaty_used {
            let patron = self
                .pos
                .men
                .iter()
                .zip(START.iter())
                .find(|(_, s)| s.home == Camp::Han && s.kind == Kind::Rook)
                .unwrap()
                .0
                .owner;
            let pact = self
                .pos
                .alliance
                .map(|[a, b]| format!("{}{}结盟，", a.name(), b.name()))
                .unwrap_or_default();
            let text = format!("{}{}国掌汉军三车一炮。", pact, patron.name());
            self.summary.push_str(&text);
            events.push(event(
                "han_mobilized",
                Some(&actor),
                json!({"summary":text,"patron":patron,"alliance":self.pos.alliance}),
            ));
        }
        if let Some(j) = captured.filter(|&j| START[j].kind == Kind::King) {
            let lost = START[j].home;
            let text = format!("{}国出局，余部归{}。", lost.name(), side.name());
            self.summary.push_str(&text);
            events.push(event(
                "army_eliminated",
                Some(&actor),
                json!({"summary":text,"lost":lost,"recipient":side}),
            ));
        }
        self.settle(side, events);
        if old_pair.is_some() && self.pos.alliance.is_none() {
            self.summary.push_str("同盟解体。");
            events.push(event("alliance_ended", None, json!({"summary":"同盟解体"})));
        }
    }

    fn draw(&mut self) {
        self.summary = "存活各方同意议和，本局和棋。".into();
        self.result = Some(VictoryResult {
            winning_teams: vec![],
            winner_ids: vec![],
            reason: "agreed_draw".into(),
            summary: self.summary.clone(),
        });
        self.offer = None;
    }

    pub fn apply(&mut self, cmd: Command) -> Vec<NewEvent> {
        let side = self.acting().unwrap();
        let actor = self.seat(side).actor_id.clone();
        let mut events = Vec::new();
        self.selected = None;
        match cmd {
            Command::Select(piece) => {
                self.selected = Some(piece);
                // 空事件提交由引擎生成私有回执，选子意图不进入公共棋谱。
                return events;
            }
            Command::Move(step) => self.play(step, &mut events),
            Command::OfferDraw => {
                let mut agreed = [false; 3];
                agreed[side as usize] = true;
                self.offer = Some(Offer {
                    voter: self.next_after(side),
                    agreed,
                });
                self.summary = format!("{}国提议和棋，等待其余存活方表态。", side.name());
            }
            Command::AcceptDraw => {
                let mut offer = self.offer.take().unwrap();
                offer.agreed[side as usize] = true;
                let next = self.next_after(side);
                if offer.agreed[next as usize] {
                    self.draw();
                } else {
                    offer.voter = next;
                    self.offer = Some(offer);
                    self.summary =
                        format!("{}国同意议和，等待{}国表态。", side.name(), next.name());
                }
            }
            Command::DeclineDraw => {
                self.offer = None;
                self.declined = true;
                self.quiet = 0;
                self.summary = format!(
                    "{}国拒绝议和，{}国继续走棋。",
                    side.name(),
                    self.turn.name()
                );
            }
        }
        if !matches!(cmd, Command::Move(_)) {
            events.push(event(
                "draw_response",
                Some(&actor),
                json!({"summary":self.summary}),
            ));
        }
        if let Some(v) = &self.result {
            events.push(event("game_finished", None, json!({"summary":v.summary})));
        }
        events
    }
}
