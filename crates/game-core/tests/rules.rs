use game_core::*;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const C: PlayerId = PlayerId(2);
const D: PlayerId = PlayerId(3);

fn hand() -> Vec<Joker> {
    vec![Joker::Swap, Joker::ThreeOptions]
}

struct Game {
    state: GameState,
    drawn: u32,
    joker: Joker,
    luck: u32,
}

impl Game {
    fn new() -> Self {
        Self::with(4, true, |_| {})
    }

    fn with(players: usize, jokers: bool, setup: impl FnOnce(&mut Table)) -> Self {
        let players = ["Ana", "Leo", "Marta", "Nico"][..players]
            .iter()
            .map(|n| NewPlayer {
                name: n.to_string(),
                difficulty: Difficulty::Medium,
            })
            .collect();
        let mut table = Table::clone(&GameState::new(players, jokers, hand).unwrap());
        setup(&mut table);
        Game {
            state: GameState::from_table(table),
            drawn: 0,
            joker: Joker::Swap,
            luck: 0,
        }
    }

    fn try_act(&mut self, action: Action) -> Result<Vec<Event>, GameError> {
        self.drawn += 1;
        let fate = Fate {
            question: needs_question(&self.state, &action)
                .map(|_| QuestionId(format!("q{}", self.drawn))),
            streak_joker: Some(self.joker),
            special_joker: Some(Joker::Shield),
            options_seed: 7,
            luck: self.luck,
        };
        let (state, events) = apply(&self.state, &action, &fate)?;
        self.state = state;
        Ok(events)
    }

    fn act(&mut self, action: Action) -> Vec<Event> {
        self.try_act(action.clone())
            .unwrap_or_else(|e| panic!("{action:?}: {e}"))
    }

    fn pick(&mut self, category: Category, for_wedge: bool) -> Vec<Event> {
        self.act(Action::PickCategory {
            category,
            for_wedge,
            special: false,
        })
    }

    /// A whole question, uncovered and judged.
    fn play(&mut self, correct: bool) -> Vec<Event> {
        self.pick(Category::History, false);
        self.act(Action::Reveal);
        self.act(Action::Judge { correct })
    }

    /// In a game of two, A plays and the turn comes back to A.
    fn round(&mut self, correct: bool) -> Vec<Event> {
        let events = self.play(correct);
        if !correct {
            self.play(false);
        }
        events
    }

    fn player(&self, id: PlayerId) -> &Player {
        self.state.player(id).unwrap()
    }

    fn turn(&self) -> PlayerId {
        self.state.current().id
    }

    fn question(&self) -> &QuestionId {
        &self.state.phase.ask().unwrap().question
    }
}

fn give(table: &mut Table, id: PlayerId, jokers: &[Joker]) {
    table.players[id.0 as usize].jokers = jokers.to_vec();
}

fn fill_wedges(table: &mut Table, id: PlayerId) {
    table.players[id.0 as usize].wedges = Category::ALL.into_iter().collect();
}

fn choosing(state: &GameState) -> bool {
    matches!(
        state.phase,
        Phase::ChoosingCategory {
            final_question: false
        }
    )
}

// Turn

#[test]
fn a_hit_keeps_the_turn_and_a_miss_passes_it() {
    let mut g = Game::new();
    let events = g.play(true);
    assert_eq!(g.turn(), A);
    assert!(events.contains(&Event::TurnKept { player: A }));
    let events = g.play(false);
    assert_eq!(g.turn(), B);
    assert!(events.contains(&Event::TurnChanged { player: B }));
}

#[test]
fn moving_a_player_changes_who_comes_next_but_not_the_turn() {
    let mut g = Game::new();
    g.act(Action::MovePlayer { player: D, to: 1 });
    assert_eq!(g.turn(), A);
    g.play(false);
    assert_eq!(g.turn(), D);
    g.act(Action::MovePlayer { player: D, to: 3 });
    assert_eq!(g.turn(), D);
    g.play(false);
    assert_eq!(g.turn(), A);
    g.act(Action::Undo);
    g.act(Action::Undo);
    assert_eq!(g.state.players[1].id, D);
}

#[test]
fn a_player_cannot_be_moved_out_of_the_table_or_during_a_question() {
    let mut g = Game::new();
    let out = Action::MovePlayer { player: B, to: 4 };
    assert_eq!(g.try_act(out), Err(GameError::UnknownPlayer));
    g.pick(Category::Arts, false);
    let late = Action::MovePlayer { player: B, to: 0 };
    assert_eq!(g.try_act(late), Err(GameError::WrongPhase));
}

#[test]
fn the_turn_wraps_around() {
    let mut g = Game::with(2, true, |_| {});
    g.play(false);
    g.play(false);
    assert_eq!(g.turn(), A);
}

#[test]
fn an_action_out_of_place_is_rejected() {
    let mut g = Game::new();
    for action in [
        Action::Reveal,
        Action::Judge { correct: true },
        Action::ToggleWedge,
        Action::CancelQuestion,
        Action::DiscardQuestion,
        Action::Continue,
        Action::CloseSteal,
        Action::Steal { player: B },
        Action::ChooseOption { index: 0 },
    ] {
        assert_eq!(g.try_act(action), Err(GameError::WrongPhase));
    }
    g.pick(Category::Arts, false);
    let again = Action::PickCategory {
        category: Category::Arts,
        for_wedge: false,
        special: false,
    };
    assert_eq!(g.try_act(again), Err(GameError::WrongPhase));
    assert_eq!(g.try_act(Action::EnterCenter), Err(GameError::WrongPhase));
    assert_eq!(
        g.try_act(Action::GiveTurnTo { player: B }),
        Err(GameError::WrongPhase)
    );
}

#[test]
fn closing_a_question_changes_nothing_else() {
    let mut g = Game::new();
    g.pick(Category::Arts, true);
    g.act(Action::CancelQuestion);
    assert!(choosing(&g.state));
    assert_eq!(g.turn(), A);
}

#[test]
fn the_game_needs_two_to_eight_players() {
    let players = |n| {
        (0..n)
            .map(|_| NewPlayer {
                name: "x".into(),
                difficulty: Difficulty::Easy,
            })
            .collect()
    };
    assert_eq!(
        GameState::new(players(1), true, hand),
        Err(GameError::PlayerCount)
    );
    assert_eq!(
        GameState::new(players(9), true, hand),
        Err(GameError::PlayerCount)
    );
    assert!(GameState::new(players(2), true, hand).is_ok());
    assert!(GameState::new(players(8), true, hand).is_ok());
}

#[test]
fn a_question_is_drawn_for_the_difficulty_of_whoever_answers() {
    let mut g = Game::with(2, true, |t| t.players[0].difficulty = Difficulty::Hard);
    let pick = Action::PickCategory {
        category: Category::Science,
        for_wedge: false,
        special: false,
    };
    assert_eq!(
        needs_question(&g.state, &pick),
        Some((Category::Science, Difficulty::Hard))
    );
    assert_eq!(
        apply(&g.state, &pick, &Fate::default()),
        Err(GameError::MissingQuestion)
    );
    g.act(pick);
    let swap = Action::UseJoker { joker: Joker::Swap };
    assert_eq!(
        needs_question(&g.state, &swap),
        Some((Category::Science, Difficulty::Hard))
    );
}

// Wedges and the centre

#[test]
fn a_wedge_is_won_only_when_playing_for_it() {
    let mut g = Game::with(2, true, |_| {});
    g.round(true);
    assert!(g.player(A).wedges.is_empty());
    g.pick(Category::History, true);
    g.act(Action::Reveal);
    let events = g.act(Action::Judge { correct: true });
    assert!(events.contains(&Event::WedgeWon {
        player: A,
        category: Category::History
    }));
    assert!(g.player(A).wedges.contains(&Category::History));
}

#[test]
fn a_missed_wedge_question_gives_nothing() {
    let mut g = Game::new();
    g.pick(Category::History, true);
    g.act(Action::Reveal);
    g.act(Action::Judge { correct: false });
    assert!(g.player(A).wedges.is_empty());
}

#[test]
fn a_wedge_already_owned_is_not_at_stake() {
    let mut g = Game::with(2, true, |t| {
        t.players[0].wedges.insert(Category::History);
    });
    g.pick(Category::History, true);
    assert!(!g.state.phase.ask().unwrap().for_wedge);
    assert_eq!(g.try_act(Action::ToggleWedge), Err(GameError::WrongPhase));
}

#[test]
fn the_wedge_can_be_toggled_while_asking() {
    let mut g = Game::new();
    g.pick(Category::History, false);
    g.act(Action::ToggleWedge);
    g.act(Action::Reveal);
    g.act(Action::Judge { correct: true });
    assert_eq!(g.player(A).wedges.len(), 1);
}

#[test]
fn the_centre_without_six_wedges_is_a_normal_question() {
    let mut g = Game::new();
    assert_eq!(g.act(Action::EnterCenter), vec![Event::CenterIsFree]);
    assert!(choosing(&g.state));
}

#[test]
fn the_final_question_wins_the_game() {
    let mut g = Game::with(2, true, |t| fill_wedges(t, A));
    assert_eq!(
        g.act(Action::EnterCenter),
        vec![Event::FinalQuestion { active: true }]
    );
    g.pick(Category::Arts, true);
    assert!(!g.state.phase.ask().unwrap().for_wedge);
    g.act(Action::Reveal);
    let events = g.act(Action::Judge { correct: true });
    assert!(events.contains(&Event::GameWon { player: A }));
    assert_eq!(g.state.phase, Phase::Finished { winner: A });
}

#[test]
fn six_wedges_do_not_win_outside_the_centre() {
    let mut g = Game::with(2, true, |t| fill_wedges(t, A));
    g.play(true);
    assert!(choosing(&g.state));
}

#[test]
fn missing_the_final_question_passes_the_turn() {
    let mut g = Game::with(2, true, |t| fill_wedges(t, A));
    g.act(Action::EnterCenter);
    g.play(false);
    assert_eq!(g.turn(), B);
    assert!(choosing(&g.state));
}

#[test]
fn entering_the_centre_can_be_taken_back_and_survives_closing_the_question() {
    let mut g = Game::with(2, true, |t| fill_wedges(t, A));
    g.act(Action::EnterCenter);
    g.pick(Category::Arts, false);
    g.act(Action::CancelQuestion);
    assert_eq!(
        g.state.phase,
        Phase::ChoosingCategory {
            final_question: true
        }
    );
    g.act(Action::EnterCenter);
    assert!(choosing(&g.state));
}

// Jokers

#[test]
fn swap_draws_another_question_of_the_same_colour() {
    let mut g = Game::new();
    g.pick(Category::Arts, true);
    let before = g.question().clone();
    g.act(Action::UseJoker { joker: Joker::Swap });
    let ask = g.state.phase.ask().unwrap();
    assert_ne!(ask.question, before);
    assert_eq!((ask.category, ask.for_wedge), (Category::Arts, true));
    assert!(!g.player(A).has_joker(Joker::Swap));
}

#[test]
fn three_options_lets_the_answer_be_chosen() {
    let mut g = Game::new();
    g.pick(Category::Arts, false);
    assert_eq!(
        g.try_act(Action::ChooseOption { index: 0 }),
        Err(GameError::WrongPhase)
    );
    g.act(Action::UseJoker {
        joker: Joker::ThreeOptions,
    });
    assert_eq!(g.state.phase.ask().unwrap().options_seed, Some(7));
    assert_eq!(
        g.try_act(Action::ChooseOption { index: 3 }),
        Err(GameError::UnknownOption)
    );
    g.act(Action::ChooseOption { index: 2 });
    assert!(matches!(
        g.state.phase,
        Phase::Revealed {
            chosen: Some(2),
            ..
        }
    ));
}

#[test]
fn only_one_joker_per_turn_even_when_the_turn_goes_on() {
    let mut g = Game::new();
    g.pick(Category::Arts, false);
    g.act(Action::UseJoker { joker: Joker::Swap });
    let three = Action::UseJoker {
        joker: Joker::ThreeOptions,
    };
    assert_eq!(g.try_act(three.clone()), Err(GameError::JokerUnavailable));
    g.act(Action::Judge { correct: true });
    g.pick(Category::Arts, false);
    assert_eq!(g.try_act(three.clone()), Err(GameError::JokerUnavailable));
    g.act(Action::Reveal);
    g.act(Action::Judge { correct: false });
    g.pick(Category::Arts, false);
    g.act(three);
}

#[test]
fn closing_the_question_does_not_give_the_joker_back() {
    let mut g = Game::new();
    g.pick(Category::Arts, false);
    g.act(Action::UseJoker { joker: Joker::Swap });
    g.act(Action::CancelQuestion);
    g.pick(Category::Arts, false);
    assert!(!g.state.can_use(Joker::ThreeOptions));
}

#[test]
fn jokers_are_useless_in_the_final_question() {
    let mut g = Game::with(2, true, |t| {
        fill_wedges(t, A);
        give(t, B, &[Joker::Steal]);
    });
    g.act(Action::EnterCenter);
    g.pick(Category::Arts, false);
    for joker in Joker::ALL {
        assert_eq!(
            g.try_act(Action::UseJoker { joker }),
            Err(GameError::JokerUnavailable)
        );
    }
    g.act(Action::Judge { correct: false });
    assert!(
        matches!(g.state.phase, Phase::Missed { .. }),
        "nobody can steal it"
    );
}

#[test]
fn a_game_without_jokers_has_none_and_awards_none() {
    let mut g = Game::with(2, false, |_| {});
    for _ in 0..3 {
        g.round(true);
    }
    assert!(g.player(A).jokers.is_empty());
}

#[test]
fn three_hits_in_a_row_win_a_joker() {
    let mut g = Game::with(2, true, |t| give(t, A, &[]));
    g.round(true);
    g.round(true);
    assert!(g.player(A).jokers.is_empty());
    let events = g.round(true);
    assert!(events.contains(&Event::JokerWon {
        player: A,
        joker: Joker::Swap,
        reason: JokerReason::Streak
    }));
    for _ in 0..3 {
        g.round(true);
    }
    assert_eq!(g.player(A).jokers.len(), 2);
}

#[test]
fn nobody_keeps_more_than_four_jokers() {
    let mut g = Game::with(2, true, |_| {});
    for _ in 0..6 {
        g.round(true);
    }
    assert_eq!(g.player(A).jokers.len(), 4);
    g.round(true);
    g.round(true);
    let events = g.round(true);
    assert!(events.contains(&Event::JokersFull { player: A }));
    assert_eq!(g.player(A).jokers.len(), 4);
}

#[test]
fn three_misses_in_a_row_win_a_joker_as_a_comeback() {
    let mut g = Game::with(2, true, |t| give(t, A, &[]));
    let mut events = Vec::new();
    for _ in 0..3 {
        events = g.play(false);
        g.play(false);
    }
    assert!(events.contains(&Event::JokerWon {
        player: A,
        joker: Joker::Swap,
        reason: JokerReason::Comeback
    }));
}

#[test]
fn a_hit_ends_the_streak_of_misses() {
    let mut g = Game::with(2, true, |t| t.players[0].miss_streak = 2);
    g.play(true);
    assert_eq!((g.player(A).hit_streak, g.player(A).miss_streak), (1, 0));
}

// Steal

fn steal_game() -> Game {
    Game::with(4, true, |t| {
        give(t, B, &[Joker::Steal]);
        give(t, D, &[Joker::Steal]);
    })
}

#[test]
fn a_covered_miss_opens_the_steal_for_everyone_who_has_it() {
    let mut g = steal_game();
    g.pick(Category::Arts, true);
    assert_eq!(g.state.potential_thieves(), vec![B, D]);
    let events = g.act(Action::Judge { correct: false });
    assert!(events.contains(&Event::StealOpened {
        candidates: vec![B, D]
    }));
}

#[test]
fn with_two_thieves_the_first_one_takes_it_and_the_other_keeps_the_joker() {
    let mut g = steal_game();
    g.pick(Category::Arts, true);
    g.act(Action::Judge { correct: false });
    g.act(Action::Steal { player: D });
    assert_eq!(
        g.try_act(Action::Steal { player: B }),
        Err(GameError::JokerUnavailable)
    );
    assert!(g.player(B).has_joker(Joker::Steal));
    assert!(!g.player(D).has_joker(Joker::Steal));
    g.act(Action::Reveal);
    g.act(Action::Judge { correct: true });
    assert!(g.player(D).wedges.contains(&Category::Arts));
    assert!(g.player(A).wedges.is_empty());
    assert_eq!(g.turn(), B, "the turn goes on from whoever missed");
}

#[test]
fn a_thief_who_misses_leaves_the_turn_where_it_would_have_gone() {
    let mut g = steal_game();
    g.pick(Category::Arts, true);
    g.act(Action::Judge { correct: false });
    g.act(Action::Steal { player: D });
    g.act(Action::Judge { correct: false });
    assert!(
        matches!(g.state.phase, Phase::Missed { .. }),
        "a stolen question is not stolen again"
    );
    g.act(Action::Continue);
    assert_eq!(g.turn(), B);
}

#[test]
fn a_question_can_be_stolen_before_it_is_answered() {
    for correct in [true, false] {
        let mut g = steal_game();
        g.pick(Category::Arts, true);
        let asked = Table::clone(&g.state);
        assert_eq!(
            g.try_act(Action::Steal { player: C }),
            Err(GameError::JokerUnavailable)
        );
        g.act(Action::Steal { player: D });
        assert_eq!(
            g.try_act(Action::Steal { player: B }),
            Err(GameError::JokerUnavailable),
            "a stolen question is not stolen again"
        );
        g.act(Action::Reveal);
        g.act(Action::Judge { correct });
        assert_eq!(g.player(D).wedges.contains(&Category::Arts), correct);
        assert!(g.player(A).wedges.is_empty());
        assert_eq!(g.turn(), B, "the turn goes on from whoever was robbed");
        g.act(Action::Undo);
        g.act(Action::Undo);
        assert_eq!(Table::clone(&g.state), asked);
    }
}

#[test]
fn a_thief_wins_the_wedge_even_if_the_robbed_player_already_had_it() {
    let mut g = Game::with(2, true, |t| {
        give(t, B, &[Joker::Steal]);
        t.players[0].wedges.insert(Category::Arts);
    });
    g.pick(Category::Arts, true);
    g.act(Action::Steal { player: B });
    g.act(Action::Judge { correct: true });
    assert!(g.player(B).wedges.contains(&Category::Arts));
}

#[test]
fn an_answer_already_uncovered_or_a_final_question_cannot_be_stolen() {
    let mut g = steal_game();
    g.pick(Category::Arts, true);
    g.act(Action::Reveal);
    assert_eq!(
        g.try_act(Action::Steal { player: B }),
        Err(GameError::WrongPhase)
    );
    let mut g = Game::with(2, true, |t| {
        fill_wedges(t, A);
        give(t, B, &[Joker::Steal]);
    });
    g.act(Action::EnterCenter);
    g.pick(Category::Arts, true);
    assert_eq!(
        g.try_act(Action::Steal { player: B }),
        Err(GameError::JokerUnavailable)
    );
}

#[test]
fn only_candidates_can_steal() {
    let mut g = steal_game();
    g.pick(Category::Arts, false);
    g.act(Action::Judge { correct: false });
    assert_eq!(
        g.try_act(Action::Steal { player: C }),
        Err(GameError::JokerUnavailable)
    );
    assert_eq!(
        g.try_act(Action::Steal { player: A }),
        Err(GameError::JokerUnavailable)
    );
}

#[test]
fn an_uncovered_answer_cannot_be_stolen() {
    let mut g = steal_game();
    g.play(false);
    assert!(choosing(&g.state));
    assert_eq!(g.turn(), B);
}

#[test]
fn if_nobody_steals_the_answer_is_shown_and_the_game_goes_on() {
    let mut g = steal_game();
    g.pick(Category::Arts, false);
    g.act(Action::Judge { correct: false });
    g.act(Action::CloseSteal);
    assert!(matches!(g.state.phase, Phase::Missed { .. }));
    g.act(Action::Continue);
    assert_eq!(g.turn(), B);
    assert!(g.player(B).has_joker(Joker::Steal));
}

#[test]
fn stealing_does_not_touch_the_streaks_of_the_thief() {
    for correct in [true, false] {
        let mut g = Game::with(3, true, |t| {
            give(t, C, &[Joker::Steal]);
            t.players[2].hit_streak = 2;
        });
        g.pick(Category::Arts, true);
        g.act(Action::Judge { correct: false });
        g.act(Action::Steal { player: C });
        let events = g.act(Action::Judge { correct });
        assert!(!events.iter().any(|e| matches!(e, Event::JokerWon { .. })));
        assert_eq!((g.player(C).hit_streak, g.player(C).miss_streak), (2, 0));
    }
}

#[test]
fn a_thief_does_not_win_a_wedge_twice() {
    let mut g = Game::with(2, true, |t| {
        give(t, B, &[Joker::Steal]);
        t.players[1].wedges.insert(Category::Arts);
    });
    g.pick(Category::Arts, true);
    g.act(Action::Judge { correct: false });
    g.act(Action::Steal { player: B });
    let events = g.act(Action::Judge { correct: true });
    assert!(!events.iter().any(|e| matches!(e, Event::WedgeWon { .. })));
    assert_eq!(g.turn(), B);
}

// Pass

fn pass_game() -> Game {
    Game::with(3, true, |t| give(t, A, &[Joker::Pass]))
}

#[test]
fn whoever_gets_a_passed_question_right_takes_the_prize() {
    let mut g = pass_game();
    g.pick(Category::Arts, true);
    let events = g.act(Action::UseJokerOn {
        joker: Joker::Pass,
        player: C,
    });
    assert!(events.contains(&Event::QuestionPassed { from: A, to: C }));
    g.act(Action::Reveal);
    g.act(Action::Judge { correct: true });
    assert!(g.player(C).wedges.contains(&Category::Arts));
    assert_eq!(g.turn(), C);
}

#[test]
fn a_passed_wedge_already_owned_is_no_prize() {
    let mut g = Game::with(2, true, |t| {
        give(t, A, &[Joker::Pass]);
        t.players[1].wedges.insert(Category::Arts);
    });
    g.pick(Category::Arts, true);
    g.act(Action::UseJokerOn {
        joker: Joker::Pass,
        player: B,
    });
    let events = g.act(Action::Judge { correct: true });
    assert!(!events.iter().any(|e| matches!(e, Event::WedgeWon { .. })));
}

#[test]
fn whoever_misses_a_passed_question_loses_the_next_turn() {
    let mut g = pass_game();
    g.pick(Category::Arts, false);
    g.act(Action::UseJokerOn {
        joker: Joker::Pass,
        player: B,
    });
    g.act(Action::Reveal);
    let events = g.act(Action::Judge { correct: false });
    assert!(events.contains(&Event::WillSkipTurn { player: B }));
    assert!(events.contains(&Event::TurnSkipped { player: B }));
    assert_eq!(g.turn(), C);
    assert!(!g.player(B).skips_next_turn);
}

#[test]
fn passing_to_someone_who_already_loses_a_turn_does_not_add_another() {
    let mut g = Game::with(3, true, |t| {
        give(t, A, &[Joker::Pass]);
        t.players[2].skips_next_turn = true;
    });
    g.pick(Category::Arts, false);
    g.act(Action::UseJokerOn {
        joker: Joker::Pass,
        player: C,
    });
    g.act(Action::Reveal);
    g.act(Action::Judge { correct: false });
    assert_eq!(g.turn(), B);
    g.play(false);
    assert_eq!(g.turn(), A, "C is skipped once");
    g.play(false);
    g.play(false);
    assert_eq!(g.turn(), C, "and plays the time after");
}

#[test]
fn the_turn_goes_round_even_if_everyone_loses_theirs() {
    let mut g = Game::with(2, true, |t| {
        t.players.iter_mut().for_each(|p| p.skips_next_turn = true)
    });
    g.play(false);
    assert_eq!(g.turn(), B);
}

#[test]
fn a_question_cannot_be_passed_to_oneself_or_without_the_joker() {
    let mut g = pass_game();
    g.pick(Category::Arts, false);
    assert_eq!(
        g.try_act(Action::UseJokerOn {
            joker: Joker::Pass,
            player: A
        }),
        Err(GameError::UnknownPlayer)
    );
    assert_eq!(
        g.try_act(Action::UseJokerOn {
            joker: Joker::Pass,
            player: PlayerId(9)
        }),
        Err(GameError::UnknownPlayer)
    );
    g.act(Action::UseJokerOn {
        joker: Joker::Pass,
        player: B,
    });
    assert_eq!(
        g.try_act(Action::UseJokerOn {
            joker: Joker::Pass,
            player: C
        }),
        Err(GameError::JokerUnavailable)
    );
    assert_eq!(
        g.try_act(Action::CancelQuestion),
        Err(GameError::WrongPhase)
    );
}

#[test]
fn a_passed_question_cannot_be_stolen() {
    let mut g = Game::with(3, true, |t| {
        give(t, A, &[Joker::Pass]);
        give(t, C, &[Joker::Steal]);
    });
    g.pick(Category::Arts, false);
    g.act(Action::UseJokerOn {
        joker: Joker::Pass,
        player: B,
    });
    g.act(Action::Judge { correct: false });
    assert!(matches!(g.state.phase, Phase::Missed { .. }));
}

// Special squares

fn pick_special(g: &mut Game, category: Category) {
    g.act(Action::PickCategory {
        category,
        for_wedge: true,
        special: true,
    });
}

fn won_by_special(events: &[Event], player: PlayerId) -> bool {
    events.contains(&Event::JokerWon {
        player,
        joker: Joker::Shield,
        reason: JokerReason::Special,
    })
}

#[test]
fn a_special_square_gives_the_wedge_and_a_joker() {
    let mut g = Game::new();
    pick_special(&mut g, Category::Arts);
    let events = g.act(Action::Judge { correct: true });
    assert!(won_by_special(&events, A));
    assert!(g.player(A).wedges.contains(&Category::Arts));
    assert_eq!(g.player(A).jokers.len(), 3);
}

#[test]
fn a_special_square_still_gives_a_joker_when_the_wedge_is_owned() {
    let mut g = Game::with(2, true, |t| fill_wedges(t, A));
    pick_special(&mut g, Category::Arts);
    assert!(won_by_special(&g.act(Action::Judge { correct: true }), A));
}

#[test]
fn a_special_square_gives_nothing_on_a_miss_or_without_jokers_or_in_the_final() {
    let mut g = Game::new();
    pick_special(&mut g, Category::Arts);
    g.act(Action::Judge { correct: false });
    assert_eq!(g.player(A).jokers.len(), 2);

    let mut g = Game::with(2, false, |_| {});
    pick_special(&mut g, Category::Arts);
    g.act(Action::Judge { correct: true });
    assert!(g.player(A).jokers.is_empty());

    let mut g = Game::with(2, true, |t| fill_wedges(t, A));
    g.act(Action::EnterCenter);
    pick_special(&mut g, Category::Arts);
    assert!(!g.state.phase.ask().unwrap().special);
}

#[test]
fn turning_the_wedge_off_turns_the_special_square_off() {
    let mut g = Game::new();
    pick_special(&mut g, Category::Arts);
    g.act(Action::ToggleWedge);
    g.act(Action::ToggleWedge);
    let ask = g.state.phase.ask().unwrap();
    assert!(ask.for_wedge && !ask.special);
}

#[test]
fn a_thief_gets_the_wedge_of_a_special_square_but_no_joker() {
    let mut g = steal_game();
    pick_special(&mut g, Category::Arts);
    g.act(Action::Judge { correct: false });
    g.act(Action::Steal { player: B });
    g.act(Action::Judge { correct: true });
    assert_eq!((g.player(B).wedges.len(), g.player(B).jokers.len()), (1, 0));
}

// The other jokers

fn holding(joker: Joker) -> Game {
    Game::with(3, true, |t| give(t, A, &[joker]))
}

fn on(joker: Joker, player: PlayerId) -> Action {
    Action::UseJokerOn { joker, player }
}

#[test]
fn easier_draws_an_easy_question_of_the_same_colour() {
    let mut g = holding(Joker::Easier);
    g.pick(Category::Arts, true);
    let before = g.question().clone();
    let easier = Action::UseJoker {
        joker: Joker::Easier,
    };
    assert_eq!(
        needs_question(&g.state, &easier),
        Some((Category::Arts, Difficulty::Easy))
    );
    g.act(easier);
    assert_ne!(g.question(), &before);
}

#[test]
fn double_or_nothing_wins_two_wedges_or_loses_one() {
    let double = Action::UseJoker {
        joker: Joker::DoubleOrNothing,
    };
    let mut g = holding(Joker::DoubleOrNothing);
    g.pick(Category::Arts, true);
    g.act(double.clone());
    g.act(Action::Judge { correct: true });
    assert_eq!(g.player(A).wedges.len(), 2);

    g.act(Action::Undo);
    g.act(Action::Judge { correct: false });
    assert!(g.player(A).wedges.is_empty(), "there was nothing to lose");

    let mut g = Game::with(2, true, |t| {
        give(t, A, &[Joker::DoubleOrNothing]);
        t.players[0].wedges.insert(Category::History);
    });
    g.pick(Category::Arts, true);
    g.act(double.clone());
    let events = g.act(Action::Judge { correct: false });
    assert!(events.contains(&Event::WedgeLost {
        player: A,
        category: Category::History
    }));

    let mut g = Game::with(2, true, |t| {
        fill_wedges(t, A);
        give(t, A, &[Joker::DoubleOrNothing]);
    });
    g.pick(Category::Arts, true);
    assert_eq!(g.try_act(double), Err(GameError::JokerUnavailable));
}

#[test]
fn an_extra_turn_survives_a_miss_and_a_steal() {
    let extra = Action::UseJoker {
        joker: Joker::ExtraTurn,
    };
    let mut g = holding(Joker::ExtraTurn);
    g.pick(Category::Arts, true);
    g.act(extra.clone());
    g.act(Action::Reveal);
    let events = g.act(Action::Judge { correct: false });
    assert!(events.contains(&Event::ExtraTurn { player: A }));
    assert!(choosing(&g.state));
    assert_eq!(g.turn(), A);
    g.play(false);
    assert_eq!(g.turn(), B, "only once");

    let mut g = Game::with(3, true, |t| {
        give(t, A, &[Joker::ExtraTurn]);
        give(t, B, &[Joker::Steal]);
    });
    g.pick(Category::Arts, true);
    g.act(extra);
    g.act(Action::Judge { correct: false });
    g.act(Action::Steal { player: B });
    g.act(Action::Judge { correct: true });
    assert_eq!(g.turn(), A);
}

#[test]
fn skip_turn_costs_a_rival_their_next_turn() {
    let mut g = holding(Joker::SkipTurn);
    g.pick(Category::Arts, true);
    g.act(on(Joker::SkipTurn, B));
    assert!(matches!(g.state.phase, Phase::Asking { .. }));
    g.act(Action::Reveal);
    g.act(Action::Judge { correct: false });
    assert_eq!(g.turn(), C);
}

#[test]
fn pickpocket_takes_a_joker_from_a_rival_who_has_one() {
    let mut g = Game::with(3, true, |t| {
        give(t, A, &[Joker::Pickpocket]);
        give(t, B, &[]);
    });
    g.luck = 3;
    g.pick(Category::Arts, true);
    assert_eq!(
        g.try_act(on(Joker::Pickpocket, B)),
        Err(GameError::UnknownPlayer)
    );
    g.act(on(Joker::Pickpocket, C));
    assert_eq!(g.player(A).jokers, [Joker::ThreeOptions]);
    assert_eq!(g.player(C).jokers, [Joker::Swap]);
}

#[test]
fn a_shield_stops_every_joker_played_against_its_owner() {
    for joker in [Joker::Pass, Joker::SkipTurn, Joker::Pickpocket] {
        let mut g = Game::with(3, true, |t| {
            give(t, A, &[joker]);
            give(t, B, &[Joker::Swap, Joker::Shield]);
        });
        g.pick(Category::Arts, true);
        let events = g.act(on(joker, B));
        assert!(events.contains(&Event::JokerBlocked { player: B, joker }));
        assert!(g.player(A).jokers.is_empty());
        assert_eq!(g.player(B).jokers, [Joker::Swap]);
        assert!(!g.player(B).skips_next_turn);
        assert_eq!(g.state.phase.ask().unwrap().answerer, A);
    }
}

#[test]
fn a_question_saved_before_special_squares_existed_still_loads() {
    let mut g = Game::new();
    g.pick(Category::Arts, true);
    let mut json = serde_json::to_value(&g.state).unwrap();
    let ask = json["table"]["phase"]["ask"].as_object_mut().unwrap();
    ask.remove("special").unwrap();
    ask.remove("boost").unwrap();
    assert_eq!(serde_json::from_value::<GameState>(json).unwrap(), g.state);
}

// Other actions

#[test]
fn giving_the_turn_away_resets_the_streak() {
    let mut g = Game::new();
    g.play(true);
    assert_eq!(g.player(A).hit_streak, 1);
    g.act(Action::GiveTurnTo { player: C });
    assert_eq!(g.turn(), C);
    assert_eq!(g.player(A).hit_streak, 0);
    assert_eq!(
        g.try_act(Action::GiveTurnTo { player: C }),
        Err(GameError::UnknownPlayer)
    );
}

#[test]
fn giving_the_turn_to_someone_forgives_their_skip() {
    let mut g = Game::with(3, true, |t| t.players[2].skips_next_turn = true);
    g.act(Action::GiveTurnTo { player: C });
    assert_eq!(g.turn(), C);
    assert!(!g.player(C).skips_next_turn);
}

#[test]
fn discarding_replaces_the_question_for_free() {
    let mut g = Game::new();
    g.pick(Category::Arts, true);
    let before = g.question().clone();
    g.act(Action::Reveal);
    g.act(Action::DiscardQuestion);
    assert!(matches!(g.state.phase, Phase::Asking { .. }));
    assert_ne!(g.question(), &before);
    assert!(g.state.phase.ask().unwrap().for_wedge);
    assert_eq!(g.player(A).jokers.len(), 2);
}

#[test]
fn discarding_keeps_three_options_paid_for() {
    let mut g = Game::new();
    g.pick(Category::Arts, true);
    g.act(Action::UseJoker {
        joker: Joker::ThreeOptions,
    });
    g.act(Action::DiscardQuestion);
    assert!(g.state.phase.ask().unwrap().options_seed.is_some());
}

// Undo

#[test]
fn undo_without_plays_is_an_error() {
    let mut g = Game::new();
    assert!(!g.state.can_undo());
    assert_eq!(g.try_act(Action::Undo), Err(GameError::NothingToUndo));
}

#[test]
fn undo_goes_back_to_the_moment_of_judging() {
    let mut g = Game::new();
    g.pick(Category::Arts, true);
    g.act(Action::Reveal);
    let before = Table::clone(&g.state);
    g.act(Action::Judge { correct: true });
    assert_eq!(g.act(Action::Undo), vec![Event::Undone]);
    assert_eq!(Table::clone(&g.state), before);
    g.act(Action::Judge { correct: false });
    assert_eq!(g.turn(), B);
}

#[test]
fn undo_reverts_jokers_turns_and_victories() {
    let mut g = Game::with(2, true, |t| fill_wedges(t, A));
    g.pick(Category::Arts, false);
    g.act(Action::UseJoker { joker: Joker::Swap });
    g.act(Action::Undo);
    assert!(g.state.can_use(Joker::Swap));
    g.act(Action::CancelQuestion);

    g.act(Action::GiveTurnTo { player: B });
    g.act(Action::Undo);
    assert_eq!(g.turn(), A);

    g.act(Action::EnterCenter);
    g.play(true);
    g.act(Action::Undo);
    assert!(matches!(g.state.phase, Phase::Revealed { .. }));
}

#[test]
fn undoing_a_steal_gives_everything_back() {
    let mut g = steal_game();
    g.pick(Category::Arts, true);
    let asked = Table::clone(&g.state);
    g.act(Action::Judge { correct: false });
    g.act(Action::Steal { player: B });
    g.act(Action::Reveal);
    g.act(Action::Judge { correct: true });
    assert_eq!(g.turn(), B);

    g.act(Action::Undo);
    assert!(g.player(B).wedges.is_empty());
    assert_eq!(g.turn(), A);
    g.act(Action::Undo);
    assert!(matches!(g.state.phase, Phase::StealWindow { .. }));
    assert!(g.player(B).has_joker(Joker::Steal));
    g.act(Action::Undo);
    assert_eq!(Table::clone(&g.state), asked);
}

#[test]
fn several_plays_can_be_undone_in_a_row() {
    let mut g = Game::new();
    let start = Table::clone(&g.state);
    for _ in 0..3 {
        g.play(false);
    }
    for _ in 0..3 {
        g.act(Action::Undo);
        g.act(Action::CancelQuestion);
    }
    assert_eq!(Table::clone(&g.state), start);
}

#[test]
fn the_state_survives_a_round_trip_through_json() {
    let mut g = steal_game();
    g.pick(Category::Arts, true);
    g.act(Action::Judge { correct: false });
    let json = serde_json::to_string(&g.state).unwrap();
    assert_eq!(serde_json::from_str::<GameState>(&json).unwrap(), g.state);
}
