//! 三国棋回归测试。按规则书和 TTS 初盘构造普通行棋、外交、残局及各视角的可提交动作。

use super::*;
use crate::{
    board::{Camp::*, Point},
    game::Command,
    moves::Step,
    roster::START,
};
use serde_json::json;

struct Seed(u64);
impl PluginRng for Seed {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        self.0
    }
}
fn players() -> Vec<RoomPlayer> {
    (1..=3)
        .map(|i| RoomPlayer {
            id: format!("p{i}"),
            display_name: format!("棋手{i}"),
            seat_no: i,
            player_type: PlayerType::LocalHuman,
        })
        .collect()
}
fn input(players: Vec<RoomPlayer>) -> InitGameInput {
    InitGameInput {
        room_id: "test".into(),
        config: json!({}),
        players,
        rng_seed: 4,
    }
}
fn game() -> Game {
    let seats = players()
        .into_iter()
        .map(|p| PlayerSeatView {
            actor_id: p.id,
            seat_no: p.seat_no,
            display_name: p.display_name,
        })
        .collect();
    Game::new("test".into(), seats, Camp::PLAYERS)
}
fn pt(s: &str) -> Point {
    Point::parse(s).unwrap()
}
fn id(name: &str) -> usize {
    START.iter().position(|s| s.name == name).unwrap()
}
fn put(g: &mut Game, name: &str, at: &str) {
    assert!(g.pos.occupant(pt(at)).is_none());
    g.pos.relocate(id(name), Some(pt(at)));
}
fn sparse() -> Game {
    let mut g = game();
    for i in 0..START.len() {
        g.pos.relocate(i, None);
    }
    put(&mut g, "孙权", "A9");
    put(&mut g, "曹操", "I1");
    put(&mut g, "刘备", "H17");
    g
}
fn stone(g: &Game, from: &str, to: &str) -> Step {
    Step {
        piece: g.pos.occupant(pt(from)).unwrap(),
        to: pt(to),
    }
}
fn legal(g: &Game, side: Camp, from: &str, to: &str) -> bool {
    g.pos.legal(side, stone(g, from, to))
}
fn play(g: &mut Game, from: &str, to: &str) -> Vec<NewEvent> {
    let step = stone(g, from, to);
    assert!(g.pos.legal(g.turn, step), "{from} → {to}");
    g.apply(Command::Move(step))
}
fn viewer(actor: &str, access: ViewerAccess) -> ViewerContext {
    ViewerContext {
        viewer_id: actor.into(),
        role_id: None,
        team_id: None,
        access,
    }
}
fn action(kind: &str, payload: Value) -> GameAction {
    GameAction {
        action_type: kind.into(),
        payload,
        expected_phase_seq: None,
        client_req_id: None,
    }
}

#[test]
fn opening_matches_the_tabletop_save_and_validates_seats() {
    let mut roster = players();
    roster.reverse();
    roster.push(RoomPlayer {
        id: "".into(),
        seat_no: 0,
        display_name: "".into(),
        player_type: PlayerType::Gm,
    });
    let a = Sanguo.init_game(input(roster), &mut Seed(7)).unwrap();
    let b = Sanguo.init_game(input(players()), &mut Seed(7)).unwrap();
    assert_eq!(a, b);
    let g = decode(a.state.data).unwrap();
    assert_eq!(g.acting(), Some(Wu));
    assert_eq!(g.pos.men.len(), 53);
    for (camp, n) in [(Wu, 16), (Wei, 16), (Shu, 16), (Han, 5)] {
        assert_eq!(
            g.pos
                .men
                .iter()
                .filter(|m| m.at.is_some() && m.owner == camp)
                .count(),
            n
        );
    }
    for (name, at) in [
        ("孙权", "A9"),
        ("曹操", "I1"),
        ("刘备", "I17"),
        ("刘协", "Q9"),
        ("吕布", "N9"),
        ("华雄", "N11"),
        ("董卓", "N7"),
        ("皇甫嵩", "O9"),
    ] {
        assert_eq!(g.pos.occupant(pt(at)), Some(id(name)));
    }
    let p = players();
    let mut invalid = vec![p[..2].to_vec()];
    for modifier in 0..6 {
        let mut bad = p.clone();
        match modifier {
            0 => bad[0].seat_no = 0,
            1 => bad[0].id = "p2".into(),
            2 => bad[0].seat_no = 2,
            3 => bad[0].display_name = " ".into(),
            4 => bad[0].player_type = PlayerType::Npc,
            _ => bad[0].id.clear(),
        }
        invalid.push(bad);
    }
    let mut four = p;
    four.push(RoomPlayer {
        id: "p4".into(),
        seat_no: 4,
        display_name: "第四席".into(),
        player_type: PlayerType::Ai,
    });
    invalid.push(four);
    for bad in invalid {
        assert!(Sanguo.init_game(input(bad), &mut Seed(7)).is_err());
    }
}
#[test]
fn cross_board_has_225_points_and_excludes_incomplete_horse_rectangles() {
    let mut count = 0;
    for x in 0..17 {
        for y in 0..17 {
            let p = Point(x, y);
            if p.valid() {
                count += 1;
                assert_eq!(Point::parse(&p.label()), Some(p));
            }
        }
    }
    assert_eq!(count, 225);
    for s in ["A1", "Q17", "A0", "R9", "E01", "E99", "A0009", "九9"] {
        assert_eq!(Point::parse(s), None);
    }
    let mut g = sparse();
    put(&mut g, "太史慈", "D13");
    assert!(!legal(&g, Wu, "D13", "E15"));
    put(&mut g, "丁奉", "E13");
    assert!(legal(&g, Wu, "D13", "F12"));
}
#[test]
fn rook_cannon_and_neutral_army_use_exactly_the_required_screens() {
    let mut g = sparse();
    put(&mut g, "黄盖", "C12");
    assert!(legal(&g, Wu, "C12", "E12"));
    assert!(!legal(&g, Wu, "C12", "F12"));
    g.pos.moved[Wu as usize] = true;
    assert!(legal(&g, Wu, "C12", "F12"));
    put(&mut g, "曹仁", "G12");
    assert!(!legal(&g, Wu, "C12", "G12"));
    put(&mut g, "丁奉", "E12");
    assert!(legal(&g, Wu, "C12", "G12"));
    assert!(!legal(&g, Wu, "C12", "F12"));
    put(&mut g, "李典", "F12");
    assert!(!legal(&g, Wu, "C12", "G12"));
    put(&mut g, "周瑜", "K9");
    put(&mut g, "刘协", "Q9");
    assert!(!legal(&g, Wu, "K9", "Q9"));
    put(&mut g, "吕布", "M9");
    assert!(!legal(&g, Wu, "K9", "M9"));
    assert!(!legal(&g, Wu, "K9", "P9"));
    assert!(!legal(&g, Han, "M9", "M8"));
}
#[test]
fn elephant_guard_and_pawn_obey_their_original_borders() {
    let mut g = sparse();
    put(&mut g, "鲁肃", "A11");
    put(&mut g, "丁奉", "B10");
    assert!(legal(&g, Wu, "A11", "C9"));
    g.pos.relocate(id("鲁肃"), Some(pt("E9")));
    assert!(!legal(&g, Wu, "E9", "G7"));
    put(&mut g, "周泰", "A8");
    assert!(legal(&g, Wu, "A8", "B9"));
    assert!(!legal(&g, Wu, "A8", "B7"));
    put(&mut g, "蒋钦", "D9");
    assert!(legal(&g, Wu, "D9", "D10"));
    assert!(!legal(&g, Wu, "D9", "C9"));
    g.pos.relocate(id("鲁肃"), None);
    g.pos.relocate(id("蒋钦"), Some(pt("F9")));
    assert!(legal(&g, Wu, "F9", "E9"));
    g.pos.relocate(id("蒋钦"), Some(pt("E9")));
    assert!(!legal(&g, Wu, "E9", "D9"));
    g.pos.men[id("蒋钦")].owner = Wei;
    assert!(!legal(&g, Wei, "E9", "D9"));
}
#[test]
fn self_check_and_exposed_facing_generals_are_forbidden() {
    let mut g = sparse();
    put(&mut g, "夏侯惇", "H9");
    put(&mut g, "周瑜", "C9");
    assert!(!legal(&g, Wu, "C9", "C10"));
    assert!(legal(&g, Wu, "C9", "H9"));
    g.pos.relocate(id("夏侯惇"), None);
    g.pos.relocate(id("刘备"), Some(pt("I17")));
    put(&mut g, "曹仁", "I6");
    assert!(!legal(&g, Wei, "I6", "H6"));
    assert!(!legal(&g, Wu, "A9", "A7"));
}
#[test]
fn a_single_check_interrupts_and_a_double_check_preserves_normal_order() {
    let mut single = sparse();
    single.pos.relocate(id("曹操"), Some(pt("J1")));
    put(&mut single, "周瑜", "E8");
    play(&mut single, "E8", "H8");
    assert!(single.pos.checked(Shu));
    assert_eq!(single.turn, Shu);
    let mut double = sparse();
    put(&mut double, "周瑜", "H8");
    put(&mut double, "吕蒙", "H6");
    play(&mut double, "H8", "I8");
    assert!(double.pos.checked(Shu));
    assert!(double.pos.checked(Wei));
    assert_eq!(double.turn, Wei);
}
fn luoyang() -> Game {
    let mut g = sparse();
    g.pos.relocate(id("孙权"), Some(pt("B8")));
    for (i, s) in START.iter().enumerate().filter(|(_, s)| s.home == Han) {
        g.pos.relocate(i, Some(s.start));
    }
    g
}
#[test]
fn envoy_grants_four_han_units_to_the_third_side_only_once() {
    let mut g = luoyang();
    put(&mut g, "太史慈", "O11");
    let events = play(&mut g, "O11", "Q10");
    assert!(events.iter().any(|e| e.event_type == "han_mobilized"));
    assert!(g.pos.allied(Wu, Wei));
    assert!(!g.pos.allied(Wu, Shu));
    for n in ["吕布", "董卓", "华雄", "皇甫嵩"] {
        assert_eq!(g.pos.men[id(n)].owner, Shu);
    }
    assert_eq!(g.pos.men[id("刘协")].owner, Han);
    put(&mut g, "甘宁", "O10");
    assert!(!legal(&g, Wu, "O10", "Q9"));
    put(&mut g, "周瑜", "J4");
    put(&mut g, "曹仁", "J5");
    assert!(!legal(&g, Wu, "J4", "J5"));
    g.pos.eliminate(Shu, Some(Wei));
    assert!(g.pos.alliance.is_none());
    assert!(g.pos.treaty_used);
    assert_eq!(g.pos.men[id("吕布")].owner, Wei);
    assert!(legal(&g, Wu, "J4", "J5"));
}
#[test]
fn a_horse_can_depose_the_emperor_but_must_survive_diplomatic_self_check() {
    let mut g = luoyang();
    put(&mut g, "太史慈", "O10");
    play(&mut g, "O10", "Q9");
    assert!(g.pos.men[id("刘协")].at.is_none());
    assert!(g.pos.allied(Wei, Shu));
    assert_eq!(g.pos.men[id("吕布")].owner, Wu);
    let mut pinned = luoyang();
    pinned.pos.relocate(id("孙权"), Some(pt("A9")));
    put(&mut pinned, "太史慈", "O11");
    assert!(!legal(&pinned, Wu, "O11", "Q10"));
}
fn wei_corner() -> Game {
    let mut g = sparse();
    g.pos.relocate(id("曹操"), Some(pt("H1")));
    g.pos.relocate(id("刘备"), Some(pt("J17")));
    g
}
#[test]
fn checkmate_recruits_instead_of_removing_and_ends_a_duel() {
    let mut g = wei_corner();
    put(&mut g, "周瑜", "G5");
    put(&mut g, "吕蒙", "I5");
    put(&mut g, "曹仁", "L7");
    let mut duel = g.clone();
    duel.pos.eliminate(Shu, None);
    play(&mut g, "G5", "H5");
    assert!(g.pos.king(Wei).is_none());
    assert_eq!(g.pos.men[id("曹仁")].owner, Wu);
    assert!(g.result.is_none());
    assert!(g.pos.king(Shu).is_some());
    play(&mut duel, "G5", "H5");
    let result = duel.result.unwrap();
    assert_eq!(result.winner_ids, vec!["p1"]);
    assert_eq!(result.reason, "last_king");
}
#[test]
fn discovered_third_party_mate_awards_the_side_that_can_take_the_king() {
    let mut g = wei_corner();
    put(&mut g, "张飞", "H8");
    put(&mut g, "周瑜", "H5");
    put(&mut g, "曹仁", "L7");
    play(&mut g, "H5", "I5");
    assert!(g.pos.king(Wei).is_none());
    assert_eq!(g.pos.men[id("曹仁")].owner, Shu);
}
#[test]
fn stalemate_removes_the_army_without_recruitment() {
    let mut g = wei_corner();
    put(&mut g, "吕蒙", "I5");
    put(&mut g, "周瑜", "G3");
    let events = play(&mut g, "G3", "G2");
    let e = events
        .iter()
        .find(|e| e.event_type == "army_eliminated")
        .unwrap();
    assert!(e.payload["recipient"].is_null());
    assert!(g.pos.king(Wei).is_none());
    assert!(g.result.is_none());
}
#[test]
fn draw_needs_every_survivor_and_rejection_restores_the_original_move() {
    let mut g = game();
    g.apply(Command::OfferDraw);
    assert_eq!(g.phase().name, "draw_vote");
    assert_eq!(g.acting(), Some(Wei));
    g.apply(Command::AcceptDraw);
    assert_eq!(g.acting(), Some(Shu));
    g.apply(Command::DeclineDraw);
    assert_eq!(g.acting(), Some(Wu));
    assert!(!g.can_offer());
    assert_eq!(g.ply, 0);
    play(&mut g, "A12", "C11");
    assert!(g.can_offer());
    g.apply(Command::OfferDraw);
    g.apply(Command::AcceptDraw);
    assert!(g.result.is_none());
    g.apply(Command::AcceptDraw);
    assert!(g.result.as_ref().unwrap().winner_ids.is_empty());
    assert!(g.acting().is_none());
    let mut two = game();
    two.pos.eliminate(Wei, None);
    two.apply(Command::OfferDraw);
    assert_eq!(two.acting(), Some(Shu));
    two.apply(Command::AcceptDraw);
    assert_eq!(two.result.unwrap().reason, "agreed_draw");
}
fn control_row(view: &ProjectedView) -> &[UiDirective] {
    let [
        UiDirective::NamedSandboxPanel { panel_id },
        UiDirective::Row { children },
    ] = view.ui_directives.as_slice()
    else {
        panic!("棋盘应独占首行，军情和标准控件在下一行");
    };
    assert_eq!(panel_id, "board");
    children
}

#[test]
fn named_panels_and_standard_controls_follow_the_projected_seat_and_phase() {
    let mut g = game();
    let assert_layout = |g: &Game, actor, access, council, actions| {
        let view = g.project(viewer(actor, access));
        let children = control_row(&view);
        let mut iter = children.iter();
        if council {
            assert_eq!(
                serde_json::to_value(iter.next().unwrap()).unwrap(),
                json!({"component":"sandbox_panel","panel_id":"council"})
            );
        }
        assert!(matches!(iter.next(), Some(UiDirective::TableScene { .. })));
        assert_eq!(!view.allowed_actions.is_empty(), actions);
        if actions {
            assert!(matches!(iter.next(), Some(UiDirective::ActionBar)));
        }
        assert!(iter.next().is_none());
    };
    assert_layout(&g, "p1", ViewerAccess::Player, true, true);
    assert_layout(&g, "p2", ViewerAccess::Player, true, false);
    assert_layout(&g, "p1", ViewerAccess::AuthorizedReplay, true, false);
    g.apply(Command::OfferDraw);
    assert_layout(&g, "p1", ViewerAccess::Player, false, false);
    assert_layout(&g, "p1", ViewerAccess::AuthorizedReplay, true, false);
    assert_layout(&g, "p1", ViewerAccess::Spectator, true, false);
    assert_layout(&g, "p2", ViewerAccess::Player, true, true);
    assert_layout(&g, "p3", ViewerAccess::Player, true, false);
    g.apply(Command::AcceptDraw);
    assert_layout(&g, "p2", ViewerAccess::Player, false, false);
    assert_layout(&g, "p3", ViewerAccess::Player, true, true);
    let mut declined = g.clone();
    declined.apply(Command::DeclineDraw);
    assert_layout(&declined, "p1", ViewerAccess::Player, true, true);
    assert_layout(&declined, "p2", ViewerAccess::Player, true, false);
    g.apply(Command::AcceptDraw);
    assert_layout(&g, "p1", ViewerAccess::Player, false, false);
    assert_layout(&g, "p1", ViewerAccess::AuthorizedReplay, false, false);
}

#[test]
fn only_the_acting_seat_gets_routes_and_movement_is_event_scoped() {
    let mut g = game();
    let own = g.project(viewer("p1", ViewerAccess::Player));
    assert_eq!(own.public_state["alive_ids"].as_array().unwrap().len(), 3);
    assert!(own.public_state["pieces"][0].get("asset").is_none());
    assert!(own.public_state.get("draw_proposer").is_none());
    let offered = &own.allowed_actions[0].payload_schema["properties"]["route"]["enum"];
    assert!(offered.as_array().unwrap().contains(&json!("A12-C11")));
    let initial = encode(&g).unwrap();
    let spectator = viewer("watch", ViewerAccess::Spectator);
    let spectator_before = g.project(spectator.clone());
    let p2_before = g.project(viewer("p2", ViewerAccess::Player));
    let select = action("select_piece", json!({"from":"A12"}));
    assert!(g.parse("p2", &select).is_err());
    assert!(
        g.parse("p1", &action("select_piece", json!({"from":"I1"})))
            .is_err()
    );
    assert!(
        g.parse("p1", &action("select_piece", json!({"from":"C11"})))
            .is_err()
    );
    let sources = own
        .allowed_actions
        .iter()
        .find(|a| a.action_type == "select_piece")
        .unwrap();
    let sources = sources.payload_schema["properties"]["from"]["enum"]
        .as_array()
        .unwrap();
    let mut all_picks = Vec::new();
    for source in sources {
        let select = action("select_piece", json!({"from":source}));
        let cmd = g.parse("p1", &select).unwrap();
        assert!(g.apply(cmd).is_empty());
        let focus = g.project(viewer("p1", ViewerAccess::Player));
        assert_eq!(focus.public_state, own.public_state);
        assert_eq!(g.project(spectator.clone()), spectator_before);
        assert_eq!(g.project(viewer("p2", ViewerAccess::Player)), p2_before);
        let cards = control_row(&focus)
            .iter()
            .find_map(|u| match u {
                UiDirective::TableScene { zones, .. } => zones.iter().find(|z| z.id == "moves"),
                _ => None,
            })
            .unwrap();
        for pick in cards.cards.iter().map(|c| c.pick.as_ref().unwrap()) {
            assert_eq!(pick.action_type, "move_piece");
            assert!(
                pick.value
                    .as_str()
                    .unwrap()
                    .starts_with(&format!("{}-", source.as_str().unwrap()))
            );
            all_picks.push(pick.value.as_str().unwrap().to_string());
        }
    }
    let mut expected: Vec<_> = offered
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    expected.sort();
    all_picks.sort();
    assert_eq!(all_picks, expected);
    assert_eq!(g.phase(), decode(initial).unwrap().phase());
    for (actor, access) in [
        ("p2", ViewerAccess::Player),
        ("p1", ViewerAccess::Spectator),
        ("p1", ViewerAccess::AuthorizedReplay),
        ("p1", ViewerAccess::GameMaster),
        ("p1", ViewerAccess::AuthorizedSpectator),
    ] {
        let v = g.project(viewer(actor, access));
        assert_eq!(v.public_state, own.public_state);
        assert_eq!(v.private_state, json!({}));
        assert!(v.allowed_actions.is_empty());
        assert!(
            control_row(&v)
                .iter()
                .all(|u| !matches!(u, UiDirective::ActionBar | UiDirective::SecretDrawer { .. }))
        );
    }
    assert!(
        g.parse("p2", &action("move_piece", json!({"route":"A12-C11"})))
            .is_err()
    );
    for payload in [
        json!({"route":"A12-A10"}),
        json!({"route":"A12-C11","extra":1}),
        json!({"route":17}),
    ] {
        assert!(g.parse("p1", &action("move_piece", payload)).is_err());
    }
    let e = play(&mut g, "A12", "C11").remove(0);
    let step = GameEvent {
        seq: 17,
        created_at_ms: 0,
        event_type: e.event_type,
        actor_id: e.actor_id,
        visibility: e.visibility,
        payload: e.payload,
    };
    let p = motion(&[step]).unwrap();
    assert_eq!(p.cues.len(), 1);
    assert_eq!(p.cues[0].from, Some(BoardAnchor::instance("point_A12")));
    assert_eq!(p.cues[0].to, Some(BoardAnchor::instance("point_C11")));
    assert!(motion(&[]).is_none());
    assert_eq!(g.pos.occupant(pt("C11")), Some(id("太史慈")));
    assert!(g.pos.occupant(pt("A12")).is_none());
}
#[test]
fn fallback_sequence_replays_to_the_same_terminal_state() {
    let mut left = game();
    let mut right = game();
    for _ in 0..300 {
        if left.result.is_some() {
            break;
        }
        let actor = left.phase().active_speaker_id.unwrap();
        let a = left.fallback(&actor).unwrap();
        assert_eq!(Some(a.clone()), right.fallback(&actor));
        let l = left.parse(&actor, &a).unwrap();
        let r = right.parse(&actor, &a).unwrap();
        assert_eq!(left.apply(l), right.apply(r));
        right = decode(encode(&right).unwrap()).unwrap();
    }
    assert!(left.result.is_some());
    assert_eq!(encode(&left).unwrap(), encode(&right).unwrap());
}
