//! 席位投影。异构棋盘、免装牌桌和 AI 使用同一套经裁决的落点，非行动视角只读。

use crate::{board::Camp, game::Game, moves::Step, roster::START};
use alloc::{
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use plugin_sdk::abi::*;
use serde_json::{Value, json};

fn action(kind: &str, label: &str, fields: Value, required: &[&str]) -> AllowedAction {
    AllowedAction {
        action_type: kind.into(),
        label: label.into(),
        payload_schema: json!({
            "type":"object","properties":fields,"required":required,"additionalProperties":false
        }),
    }
}

fn bare(kind: &str, label: &str) -> AllowedAction {
    action(kind, label, json!({}), &[])
}

fn choice(
    asset: String,
    caption: String,
    action: &str,
    field: &str,
    value: &str,
    confirm: bool,
) -> TableCard {
    TableCard {
        instance_id: None,
        asset_id: asset,
        alt: caption.clone(),
        caption: Some(caption),
        detail: None,
        detail_placement: None,
        face_down: false,
        pick: Some(TablePick {
            action_type: action.into(),
            field: field.into(),
            value: json!(value),
            requires: vec![],
            target_ids: vec![],
            primary: true,
            await_drop: None,
            hint: None,
            confirm: Some(confirm),
        }),
    }
}

fn choice_zone(id: &str, label: &str, cards: Vec<TableCard>) -> TableZone {
    TableZone {
        id: id.into(),
        slot: TableSlot::Choices,
        label: label.into(),
        when_field: None,
        count: None,
        order_field: None,
        cards,
        drops: None,
        tokens: None,
    }
}

impl Game {
    fn my_turn(&self, viewer: &ViewerContext) -> Option<Camp> {
        self.acting().filter(|&c| {
            viewer.access == ViewerAccess::Player && self.seat(c).actor_id == viewer.viewer_id
        })
    }

    fn actions(&self, viewer: &ViewerContext) -> (Vec<AllowedAction>, Vec<Step>) {
        let Some(side) = self.my_turn(viewer) else {
            return (vec![], vec![]);
        };
        if self.voting() {
            return (
                vec![
                    bare("accept_draw", "同意和棋"),
                    bare("decline_draw", "继续对弈"),
                ],
                vec![],
            );
        }
        let moves = self.pos.moves(side);
        let routes: Vec<_> = moves.iter().map(|s| s.route(&self.pos)).collect();
        let mut actions = vec![action(
            "move_piece",
            "走棋",
            json!({"route":{"type":"string","title":"起点－落点","enum":routes}}),
            &["route"],
        )];
        if self.can_offer() {
            let offer = bare("offer_draw", "提议和棋");
            if self.prefers_draw() {
                actions.insert(0, offer);
            } else {
                actions.push(offer);
            }
        }
        (actions, moves)
    }

    fn countries(&self) -> Vec<Value> {
        Camp::PLAYERS
            .into_iter()
            .map(|c| {
                let seat = self.seat(c);
                json!({"camp":c,"actor":seat.actor_id,"name":seat.display_name,
                "live":self.pos.king(c).is_some(),"checked":self.pos.checked(c),
                "strength":self.pos.men.iter().filter(|m|m.owner==c && m.at.is_some()).count()})
            })
            .collect()
    }

    fn public(&self) -> Value {
        let men:Vec<_>=self.pos.men.iter().enumerate().filter_map(|(i,m)|{
            let at=m.at?;
            Some(json!({"id":i,"at":at.label(),"name":START[i].name,"owner":m.owner,"home":START[i].home,
                "kind":START[i].kind.key(),"asset":self.pos.asset(i)}))
        }).collect();
        let last = self
            .last
            .map(|l| json!({"from":l.from.label(),"to":l.to.label(),"name":START[l.piece].name}));
        json!({"summary":self.summary,"ply":self.ply,"turn":self.acting(),"countries":self.countries(),
            "pieces":men,"alliance":self.pos.alliance,"treaty_used":self.pos.treaty_used,
            "last":last,"result":self.result,"draw_proposer":self.voting().then_some(self.turn)})
    }

    /// 传给模型的领域上下文省去贴图和牌桌排版；所有着法均为当前席位可提交的完整载荷。
    pub fn context(&self, viewer: &ViewerContext) -> Value {
        let armies: Vec<_> = self
            .pos
            .men
            .iter()
            .enumerate()
            .filter_map(|(i, m)| {
                Some(format!(
                    "{}{}({}) {}",
                    m.owner.name(),
                    START[i].name,
                    START[i].kind.name(),
                    m.at?.label()
                ))
            })
            .collect();
        let (actions, _) = self.actions(viewer);
        json!({"summary":self.summary,"countries":self.countries(),"turn":self.acting(),"alliance":self.pos.alliance,
            "pieces":armies,"allowed_actions":actions})
    }

    fn table(&self, moves: &[Step], actions: &mut Vec<AllowedAction>) -> UiDirective {
        let mut seats = vec![];
        let mut forces = vec![];
        for c in [Camp::Wu, Camp::Wei, Camp::Shu, Camp::Han] {
            let mut positions = Vec::new();
            let mut tokens = Vec::new();
            for (i, m) in self
                .pos
                .men
                .iter()
                .enumerate()
                .filter(|(_, m)| m.owner == c)
            {
                let Some(at) = m.at else {
                    continue;
                };
                let square = at.label();
                let label = format!("{}·{} {}", START[i].name, START[i].kind.name(), square);
                positions.push(label.clone());
                tokens.push(TableToken {
                    instance_id: Some(format!("point_{square}")),
                    asset_id: self.pos.asset(i),
                    label,
                    count: None,
                });
            }
            let asset = format!(
                "{}_{}",
                c.key(),
                if c == Camp::Han { "emperor" } else { "king" }
            );
            let caption = format!("{}军 · {} 枚", c.name(), positions.len());
            if !positions.is_empty() {
                forces.push(TableCard {
                    instance_id: None,
                    asset_id: asset.clone(),
                    alt: caption.clone(),
                    caption: Some(caption.clone()),
                    detail: Some(positions.join("　")),
                    detail_placement: None,
                    face_down: false,
                    pick: None,
                });
            }
            if c != Camp::Han {
                seats.push(TableSeat {
                    actor_id: self.seat(c).actor_id.clone(),
                    status: caption,
                    badges: if self.pos.checked(c) {
                        vec![TableBadge {
                            label: "被将".into(),
                            tone: BadgeTone::Danger,
                        }]
                    } else {
                        vec![]
                    },
                    dimmed: self.pos.king(c).is_none(),
                    concealed: 0,
                    back_asset: None,
                    token_asset: Some(asset),
                    shown: vec![],
                    tokens: Some(tokens),
                });
            }
        }
        let mut zones = vec![TableZone {
            id: "forces".into(),
            slot: TableSlot::Center,
            label: "各军棋位 · 查看坐标".into(),
            when_field: None,
            count: None,
            order_field: None,
            cards: forces,
            drops: None,
            tokens: None,
        }];
        if let Some(first) = moves.first() {
            let mut origins = alloc::collections::BTreeSet::new();
            for step in moves {
                origins.insert(step.piece);
            }
            let selected = self
                .selected
                .filter(|i| origins.contains(i))
                .unwrap_or(first.piece);
            if origins.len() > 1 {
                let mut squares = Vec::with_capacity(origins.len());
                let mut cards = Vec::with_capacity(origins.len());
                for piece in origins {
                    let from = self.pos.men[piece].at.unwrap().label();
                    let spec = &START[piece];
                    let caption = format!("{}·{} {}", spec.name, spec.kind.name(), from);
                    cards.push(choice(
                        self.pos.asset(piece),
                        caption,
                        "select_piece",
                        "from",
                        &from,
                        false,
                    ));
                    squares.push(from);
                }
                actions.push(action(
                    "select_piece",
                    "查看落点",
                    json!({
                        "from":{"type":"string","title":"起点","enum":squares}
                    }),
                    &["from"],
                ));
                zones.push(choice_zone("pieces", "选择棋子", cards));
            }
            let cards = moves
                .iter()
                .filter(|s| s.piece == selected)
                .map(|s| {
                    let route = s.route(&self.pos);
                    let label = match self.pos.occupant(s.to) {
                        Some(j) => format!("{route} · 吃{}", START[j].name),
                        None => route.clone(),
                    };
                    choice(
                        self.pos.asset(s.piece),
                        label,
                        "move_piece",
                        "route",
                        &route,
                        true,
                    )
                })
                .collect();
            let label = format!(
                "{} {} · 选择落点",
                START[selected].name,
                self.pos.men[selected].at.unwrap().label()
            );
            zones.push(choice_zone("moves", &label, cards));
        }
        UiDirective::TableScene {
            center_note: None,
            seats,
            zones,
        }
    }

    pub fn project(&self, viewer: ViewerContext) -> ProjectedView {
        let phase = self.phase();
        let (mut actions, moves) = self.actions(&viewer);
        let mut controls = Vec::new();
        let waiting_for_votes =
            viewer.access == ViewerAccess::Player && self.agreed_to_draw(&viewer.viewer_id);
        if self.result.is_none() && !waiting_for_votes {
            controls.push(UiDirective::NamedSandboxPanel {
                panel_id: "council".into(),
            });
        }
        controls.push(self.table(&moves, &mut actions));
        if !actions.is_empty() {
            controls.push(UiDirective::ActionBar);
        }
        let ui = vec![
            UiDirective::NamedSandboxPanel {
                panel_id: "board".into(),
            },
            UiDirective::Row { children: controls },
        ];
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
            ui_directives: ui,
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
                json!({"route":self.pos.moves(side).first()?.route(&self.pos)}),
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
