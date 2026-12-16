//! 三国演弈棋插件入口。接入无 WASI 规则 ABI、确定性分国和全公开棋面投影。

#![cfg_attr(not(test), no_std)]
extern crate alloc;
#[cfg(not(test))]
extern crate std;

mod board;
mod game;
mod moves;
mod roster;
#[cfg(test)]
mod tests;
mod view;

use crate::{
    board::Camp,
    game::{Game, event},
};
use alloc::{collections::BTreeSet, format, string::ToString, vec};
use plugin_sdk::{AtpPlugin, CueBuilder, PluginRng, PresentationBuilder, abi::*, export_plugin};
use serde_json::{Value, json};

/// 三国棋无状态规则入口。
#[derive(Default)]
pub struct Sanguo;

fn decode(v: Value) -> Result<Game, AbiError> {
    let mut game: Game =
        serde_json::from_value(v).map_err(|e| AbiError::new("invalid_state", e.to_string()))?;
    if !game.pos.reindex() {
        return Err(AbiError::new(
            "invalid_state",
            "棋盘坐标重复或棋子名册不完整",
        ));
    }
    Ok(game)
}

fn encode(game: &Game) -> Result<Value, AbiError> {
    serde_json::to_value(game).map_err(|e| AbiError::new("state_encode", e.to_string()))
}

impl AtpPlugin for Sanguo {
    fn init_game(
        &self,
        mut input: InitGameInput,
        rng: &mut impl PluginRng,
    ) -> Result<InitGameOutput, AbiError> {
        input.players.retain(|p| p.player_type != PlayerType::Gm);
        input.players.sort_by_key(|p| p.seat_no);
        let mut ids = BTreeSet::new();
        if input.players.len() != 3
            || input
                .players
                .windows(2)
                .any(|p| p[0].seat_no == p[1].seat_no)
            || input.players.iter().any(|p| {
                p.seat_no == 0
                    || p.id.trim().is_empty()
                    || p.display_name.trim().is_empty()
                    || p.player_type == PlayerType::Npc
                    || !ids.insert(&p.id)
            })
        {
            return Err(AbiError::new(
                "invalid_players",
                "需要三名身份、座次互异且有昵称的玩家，座次从一开始",
            ));
        }
        let mut colors = Camp::PLAYERS;
        rng.shuffle(&mut colors);
        let seats = input
            .players
            .into_iter()
            .map(|p| PlayerSeatView {
                actor_id: p.id,
                seat_no: p.seat_no,
                display_name: p.display_name,
            })
            .collect();
        let g = Game::new(input.room_id, seats, colors);
        let identities = colors
            .iter()
            .map(|&c| {
                (
                    g.seat(c).actor_id.clone(),
                    PlayerIdentity {
                        role_id: Some(c.key().into()),
                        team_id: Some(c.key().into()),
                    },
                )
            })
            .collect();
        Ok(InitGameOutput {
            state: PluginState {
                phase: g.phase(),
                data: encode(&g)?,
                identities,
            },
            events: vec![event(
                "game_created",
                None,
                json!({"summary":g.summary,"countries":g.colors}),
            )],
        })
    }

    fn project_view(&self, i: ProjectViewInput) -> Result<ProjectedView, AbiError> {
        Ok(decode(i.state.data)?.project(i.viewer))
    }

    fn validate_action(&self, i: ValidateActionInput) -> Result<ValidationResult, AbiError> {
        Ok(match decode(i.state)?.parse(&i.actor_id, &i.action) {
            Ok(_) => ValidationResult::Valid,
            Err(msg) => ValidationResult::Invalid {
                code: "illegal_action".into(),
                message: msg.into(),
                hint: Some("请从当前视图的合法着法或议和选项中选择。".into()),
            },
        })
    }

    fn apply_action(
        &self,
        i: ApplyActionInput,
        _: &mut impl PluginRng,
    ) -> Result<ApplyActionOutput, AbiError> {
        let mut state = i.state;
        let mut game = decode(state.data)?;
        let cmd = game
            .parse(&i.actor_id, &i.action)
            .map_err(|msg| AbiError::new("illegal_action", msg))?;
        let events = game.apply(cmd);
        let phase = game.phase();
        let reenter_phase = phase.name == state.phase.name
            && phase.round_num == state.phase.round_num
            && phase.active_speaker_id != state.phase.active_speaker_id;
        state.phase = phase;
        state.data = encode(&game)?;
        Ok(ApplyActionOutput {
            state,
            events,
            reenter_phase,
        })
    }

    fn check_victory(&self, i: CheckVictoryInput) -> Result<Option<VictoryResult>, AbiError> {
        Ok(decode(i.state)?.result)
    }
    fn get_fallback_action(&self, i: FallbackActionInput) -> Result<Option<GameAction>, AbiError> {
        Ok(decode(i.state.data)?.fallback(&i.actor_id))
    }
    fn extract_agent_context(&self, i: ExtractAgentContextInput) -> Result<Value, AbiError> {
        Ok(decode(i.state.data)?.context(&i.viewer))
    }

    fn project_presentation(
        &self,
        i: ProjectPresentationInput,
    ) -> Result<Option<Presentation>, AbiError> {
        Ok(motion(&i.step_events))
    }
}

/// 棋子走格只消费本次提交的可见事件，整帧同步不补播历史着法。
fn motion(events: &[GameEvent]) -> Option<Presentation> {
    let e = events.iter().find(|e| e.event_type == "piece_moved")?;
    let p = &e.payload;
    let mut batch = PresentationBuilder::new(format!("move-{}", e.seq));
    batch.push(
        CueBuilder::new(MotionKind::Move)
            .from(BoardAnchor::instance(format!(
                "point_{}",
                p["from"].as_str()?
            )))
            .to(BoardAnchor::instance(format!(
                "point_{}",
                p["to"].as_str()?
            )))
            .subject(MotionSubject::asset(
                p["asset"].as_str()?,
                Some(p["name"].as_str()?.into()),
            ))
            .title(p["summary"].as_str()?),
    );
    batch.build()
}

export_plugin!(Sanguo);
