//! 席位投影。异构沙盒棋盘与 AI 使用同一套经裁决的落点，非行动视角只读。

use crate::{board::Camp, game::Game, roster::START};
use alloc::{string::ToString, vec, vec::Vec};
use plugin_sdk::abi::*;
use serde_json::{Value, json};

fn bare(kind: &str, label: &str) -> AllowedAction {
    AllowedAction {
        action_type: kind.into(),
        label: label.into(),
        payload_schema: json!({"type":"object","additionalProperties":false}),
    }
}

impl Game {
    fn my_turn(&self, viewer: &ViewerContext) -> Option<Camp> {
        self.acting().filter(|&c| {
            viewer.access == ViewerAccess::Player && self.seat(c).actor_id == viewer.viewer_id
        })
    }

    fn actions(&self, viewer: &ViewerContext) -> Vec<AllowedAction> {
        let Some(side) = self.my_turn(viewer) else {
            return vec![];
        };
        if self.voting() {
            return vec![
                bare("accept_draw", "同意和棋"),
                bare("decline_draw", "继续对弈"),
            ];
        }
        // 宿主直接展示棋谱字符串。坐标只供面板定位，不参与提交。
        let options: Vec<_> = self
            .pos
            .moves(side)
            .iter()
            .map(|s| json!({"const":s.notation(&self.pos),"x-route":s.route(&self.pos)}))
            .collect();
        let mut actions = vec![AllowedAction {
            action_type: "move_piece".into(),
            label: "走棋".into(),
            payload_schema: json!({"type":"string","oneOf":options}),
        }];
        if self.can_offer() {
            let offer = bare("offer_draw", "提议和棋");
            if self.prefers_draw() {
                actions.insert(0, offer);
            } else {
                actions.push(offer);
            }
        }
        actions
    }

    fn countries(&self) -> Vec<Value> {
        Camp::PLAYERS
            .into_iter()
            .map(|c| {
                let seat = self.seat(c);
                json!({"camp":c,"actor":seat.actor_id,"name":seat.display_name,
                "live":self.pos.king(c).is_some(),"checked":self.pos.checked(c),"attackers":self.pos.threats(c),
                "strength":self.pos.men.iter().filter(|m|m.owner==c && m.at.is_some()).count()})
            })
            .collect()
    }

    fn public(&self) -> Value {
        let men: Vec<_> = self
            .pos
            .men
            .iter()
            .enumerate()
            .filter_map(|(i, m)| {
                let at = m.at?;
                Some(json!({"id":i,"at":at.label(),"name":START[i].name,"owner":m.owner,"home":START[i].home,
                    "kind":START[i].kind.key()}))
            })
            .collect();
        let last = self
            .last
            .map(|l| json!({"from":l.from.label(),"to":l.to.label(),"name":START[l.piece].name}));
        let mut data = json!({"summary":self.summary,"ply":self.ply,"turn":self.acting(),"countries":self.countries(),
            "alive_ids":Camp::PLAYERS.into_iter().filter(|&c|self.pos.king(c).is_some()).map(|c|&self.seat(c).actor_id).collect::<Vec<_>>(),
            "pieces":men,"record":self.record,"alliance":self.pos.alliance,"treaty_used":self.pos.treaty_used,
            "last":last,"result":self.result,"draw_proposer":self.voting().then_some(self.turn)});
        data.as_object_mut().unwrap().retain(|key, value| {
            !value.is_null() && !(matches!(key.as_str(), "treaty_used") && value == false)
        });
        data
    }

    pub fn project(&self, viewer: ViewerContext) -> ProjectedView {
        let phase = self.phase();
        let actions = self.actions(&viewer);
        ProjectedView {
            room_id: self.room.clone(),
            viewer_id: viewer.viewer_id,
            phase: phase.name,
            phase_seq: 0,
            round_num: phase.round_num,
            floor_mode: phase.floor_mode,
            active_speaker_id: phase.active_speaker_id,
            players: self.seats.clone(),
            public_state: self.public(),
            private_state: json!({}),
            allowed_actions: actions,
            ui_directives: vec![layout(row([
                item(StageComponent::NamedSandboxPanel { panel_id: "board".into() }).key("board").height(auto()).min_width(760).width(fr(3)),
                row([
                    item(StageComponent::NamedSandboxPanel { panel_id: "campaign".into() }).key("campaign").height(auto()).width(fr(1)).min_width(252),
                    item(StageComponent::NamedSandboxPanel { panel_id: "moves".into() }).key("moves").height(auto()).width(fr(1)).min_width(252),
                ]).collapse(Collapse::Wrap).gap(GapToken::Md)
                    .key("strategy").width(fr(1)).min_width(252).max_width(340),
            ]))],
        }
    }

    pub fn fallback(&self, actor: &str) -> Option<GameAction> {
        let side = self.acting()?;
        if self.seat(side).actor_id != actor {
            return None;
        }
        let (kind, payload) = if self.voting() {
            ("accept_draw", json!({}))
        } else if self.prefers_draw() {
            ("offer_draw", json!({}))
        } else {
            (
                "move_piece",
                Value::String(self.pos.moves(side).first()?.notation(&self.pos)),
            )
        };
        Some(GameAction {
            action_type: kind.to_string(),
            payload,
            client_req_id: None,
            expected_phase_seq: None,
        })
    }
}
