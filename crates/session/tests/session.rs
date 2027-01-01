use std::collections::BTreeSet;

use game_core::*;
use questions::{Pool, Store, bundled};
use session::*;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const C: PlayerId = PlayerId(2);

fn setup(names: &[&str]) -> Setup {
    Setup {
        players: names
            .iter()
            .map(|n| NewPlayer {
                name: n.to_string(),
                difficulty: Difficulty::Easy,
            })
            .collect(),
        jokers: true,
    }
}

fn start() -> (Session, Store) {
    let store = Store::in_memory(Pool::IncludingDrafts, &bundled()).unwrap();
    let dealt = Session::new(setup(&["Ana", "Leo", "Marta"])).unwrap();
    // Who may know an answer depends on who could steal it, so the hands are fixed.
    let mut table = Table::clone(dealt.state());
    for player in &mut table.players {
        player.jokers = vec![Joker::Swap, Joker::ThreeOptions];
    }
    let session = Session::restore(GameState::from_table(table), &store).unwrap();
    (session, store)
}

fn viewer(controls: &[PlayerId], host: bool) -> Viewer {
    Viewer {
        controls: controls.iter().copied().collect::<BTreeSet<_>>(),
        host,
    }
}

fn pick(category: Category) -> Action {
    Action::PickCategory {
        category,
        for_wedge: true,
        special: false,
    }
}

fn answer(session: &Session, store: &Store, controls: &[PlayerId]) -> Option<AnswerView> {
    session
        .view(store, &viewer(controls, false))
        .unwrap()
        .question
        .unwrap()
        .answer
}

fn with_joker(session: &Session, store: &Store, player: PlayerId, joker: Joker) -> Session {
    let mut table = Table::clone(session.state());
    table.players[player.0 as usize].jokers = vec![joker];
    Session::restore(GameState::from_table(table), store).unwrap()
}

#[test]
fn everybody_starts_with_two_different_jokers_drawn_at_random() {
    let mut hands = BTreeSet::new();
    for _ in 0..40 {
        for player in &Session::new(setup(&["Ana", "Leo"]))
            .unwrap()
            .state()
            .players
        {
            assert_eq!(player.jokers.len(), 2);
            assert_ne!(player.jokers[0], player.jokers[1]);
            hands.extend(player.jokers.iter().copied());
        }
    }
    assert_eq!(hands.len(), Joker::ALL.len());
}

#[test]
fn a_whole_game_can_be_played_to_the_end() {
    let (mut session, store) = start();
    for category in Category::ALL {
        for action in [
            pick(category),
            Action::Reveal,
            Action::Judge { correct: true },
            Action::GiveTurnTo { player: A },
        ] {
            session.act(&store, &action).unwrap();
        }
    }
    for action in [
        Action::EnterCenter,
        pick(Category::Arts),
        Action::Reveal,
        Action::Judge { correct: true },
    ] {
        session.act(&store, &action).unwrap();
    }
    let view = session
        .view(&store, &Viewer::single_phone(session.state()))
        .unwrap();
    assert_eq!((view.phase, view.winner), (PhaseView::Finished, Some(A)));
    assert_eq!(store.used().unwrap().len(), 7);
}

#[test]
fn a_single_phone_does_not_show_the_answer_early() {
    let (mut session, store) = start();
    session.act(&store, &pick(Category::Arts)).unwrap();
    let phone = Viewer::single_phone(session.state());
    assert!(
        session
            .view(&store, &phone)
            .unwrap()
            .question
            .unwrap()
            .answer
            .is_none()
    );
    session.act(&store, &Action::Reveal).unwrap();
    assert!(
        session
            .view(&store, &phone)
            .unwrap()
            .question
            .unwrap()
            .answer
            .is_some()
    );
}

#[test]
fn rivals_see_the_answer_from_the_start_but_the_answering_device_does_not_get_it() {
    let (mut session, store) = start();
    session.act(&store, &pick(Category::Arts)).unwrap();
    assert!(answer(&session, &store, &[B]).is_some());
    assert!(answer(&session, &store, &[A]).is_none());
    assert!(
        answer(&session, &store, &[A, B]).is_none(),
        "a shared phone would show it to the one answering"
    );
    assert!(
        answer(&session, &store, &[]).is_none(),
        "nobody has said who uses that phone yet"
    );
}

#[test]
fn someone_who_could_steal_does_not_get_the_answer() {
    let (session, store) = start();
    let mut session = with_joker(&session, &store, B, Joker::Steal);
    session.act(&store, &pick(Category::Arts)).unwrap();
    assert!(answer(&session, &store, &[B]).is_none());
    assert!(answer(&session, &store, &[C]).is_some());
    session
        .act(&store, &Action::Judge { correct: false })
        .unwrap();
    assert!(answer(&session, &store, &[B]).is_none());
    session.act(&store, &Action::Steal { player: B }).unwrap();
    assert!(answer(&session, &store, &[B]).is_none());
    assert!(answer(&session, &store, &[A]).is_some());
}

#[test]
fn a_passed_question_hides_the_answer_from_the_new_answerer() {
    let (session, store) = start();
    let mut session = with_joker(&session, &store, A, Joker::Pass);
    session.act(&store, &pick(Category::Arts)).unwrap();
    session
        .act(
            &store,
            &Action::UseJokerOn {
                joker: Joker::Pass,
                player: C,
            },
        )
        .unwrap();
    assert!(answer(&session, &store, &[C]).is_none());
    assert!(answer(&session, &store, &[A]).is_some());
}

#[test]
fn options_include_the_answer_only_marked_for_those_who_may_know() {
    let (session, store) = start();
    let mut session = with_joker(&session, &store, A, Joker::ThreeOptions);
    session.act(&store, &pick(Category::Arts)).unwrap();
    session
        .act(
            &store,
            &Action::UseJoker {
                joker: Joker::ThreeOptions,
            },
        )
        .unwrap();
    let own = session
        .view(&store, &viewer(&[A], false))
        .unwrap()
        .question
        .unwrap();
    assert_eq!(own.options.as_ref().unwrap().len(), 3);
    assert!(own.answer.is_none());
    let rival = session
        .view(&store, &viewer(&[B], false))
        .unwrap()
        .question
        .unwrap();
    let answer = rival.answer.unwrap();
    assert_eq!(
        rival.options.unwrap()[answer.correct_option.unwrap()],
        answer.text
    );
}

#[test]
fn each_device_can_only_do_its_part() {
    let (mut session, store) = start();
    let may = |s: &Session, who: &Viewer, action: Action| who.may(s.state(), &action);
    let (own, rival, host) = (viewer(&[A], false), viewer(&[B], false), viewer(&[A], true));

    assert!(may(&session, &own, pick(Category::Arts)));
    assert!(!may(&session, &rival, pick(Category::Arts)));
    assert!(!may(&session, &rival, Action::GiveTurnTo { player: B }));
    session.act(&store, &pick(Category::Arts)).unwrap();
    assert!(
        !may(&session, &own, Action::Judge { correct: true }),
        "nobody judges themselves"
    );
    assert!(may(&session, &rival, Action::Judge { correct: true }));
    assert!(may(&session, &host, Action::Judge { correct: true }));
    assert!(!may(&session, &rival, Action::Steal { player: C }));
    assert!(!may(&session, &rival, Action::CloseSteal));
    assert!(!may(&session, &viewer(&[], false), Action::Undo));
}

#[test]
fn rivals_choose_the_colour_of_the_final_question() {
    let (session, store) = start();
    let mut table = Table::clone(session.state());
    table.players[0].wedges = Category::ALL.into_iter().collect();
    let mut session = Session::restore(GameState::from_table(table), &store).unwrap();
    session.act(&store, &Action::EnterCenter).unwrap();
    assert!(!viewer(&[A], false).may(session.state(), &pick(Category::Arts)));
    assert!(viewer(&[B], false).may(session.state(), &pick(Category::Arts)));
}

#[test]
fn discarding_a_question_bans_it_and_reporting_flags_it() {
    let (mut session, store) = start();
    session.act(&store, &pick(Category::Arts)).unwrap();
    let first = session.open_question().unwrap().clone();
    session.act(&store, &Action::DiscardQuestion).unwrap();
    assert_eq!(store.discarded().unwrap(), vec![first.clone()]);
    let second = session.open_question().unwrap().clone();
    assert_ne!(first, second);
    session.report(&store).unwrap();
    assert_eq!(store.reported().unwrap(), vec![second]);
}

#[test]
fn a_saved_game_resumes_where_it_was() {
    let (mut session, store) = start();
    session.act(&store, &pick(Category::Arts)).unwrap();
    store.save("game", session.state()).unwrap();
    let saved: GameState = store.load("game").unwrap().unwrap();
    let resumed = Session::restore(saved, &store).unwrap();
    assert_eq!(resumed.state(), session.state());
}

#[test]
fn a_saved_game_whose_question_is_gone_goes_back_to_the_colours() {
    let (mut session, store) = start();
    session.act(&store, &pick(Category::Arts)).unwrap();
    let other = Store::in_memory(Pool::IncludingDrafts, &[]).unwrap();
    let resumed = Session::restore(session.state().clone(), &other).unwrap();
    assert!(resumed.open_question().is_none());
}

#[test]
fn an_empty_deck_is_reported_without_touching_the_game() {
    let (mut session, _) = start();
    let empty = Store::in_memory(Pool::ReviewedOnly, &bundled()).unwrap();
    let before = session.state().clone();
    let error = session.act(&empty, &pick(Category::Arts)).unwrap_err();
    assert_eq!(error.code(), "no_questions");
    assert_eq!(session.state(), &before);
}

#[test]
fn names_are_cleaned_and_must_be_different() {
    assert_eq!(clean_name("  Ana   María "), Some("Ana María".into()));
    assert_eq!(clean_name(" \n "), None);
    assert_eq!(
        clean_name("Maximiliano José Luis").unwrap().chars().count(),
        14
    );
    assert_eq!(
        Session::new(setup(&["Ana", "ana "])).unwrap_err().code(),
        "names"
    );
    assert_eq!(
        Session::new(setup(&["Ana"])).unwrap_err().code(),
        "player_count"
    );
}
