use crate::model::*;

type Outcome = Result<Vec<Event>, GameError>;

/// The category and difficulty of the question an action needs, if it needs one.
pub fn needs_question(state: &GameState, action: &Action) -> Option<(Category, Difficulty)> {
    let replacement = || {
        let ask = state.phase.ask()?;
        Some((ask.category, state.player(ask.answerer)?.difficulty))
    };
    match action {
        Action::PickCategory { category, .. } => Some((*category, state.current().difficulty)),
        Action::UseJoker { joker: Joker::Swap } | Action::DiscardQuestion => replacement(),
        _ => None,
    }
}

pub fn apply(
    state: &GameState,
    action: &Action,
    fate: &Fate,
) -> Result<(GameState, Vec<Event>), GameError> {
    let mut next = state.clone();
    let events = match action {
        Action::PickCategory {
            category,
            for_wedge,
        } => pick_category(&mut next, *category, *for_wedge, fate),
        Action::ToggleWedge => toggle_wedge(&mut next),
        Action::EnterCenter => enter_center(&mut next),
        Action::CancelQuestion => cancel_question(&mut next),
        Action::UseJoker { joker } => use_joker(&mut next, *joker, fate),
        Action::PassTo { player } => pass_to(&mut next, *player),
        Action::ChooseOption { index } => choose_option(&mut next, *index),
        Action::Reveal => reveal(&mut next, None),
        Action::Judge { correct } => judge(&mut next, *correct, fate),
        Action::Steal { player } => steal(&mut next, *player),
        Action::CloseSteal => close_steal(&mut next),
        Action::Continue => continue_after_miss(&mut next),
        Action::GiveTurnTo { player } => give_turn_to(&mut next, *player),
        Action::MovePlayer { player, to } => move_player(&mut next, *player, *to),
        Action::DiscardQuestion => discard_question(&mut next, fate),
        Action::Undo => next.undo().map(|()| vec![Event::Undone]),
    }?;
    Ok((next, events))
}

fn pick_category(
    state: &mut GameState,
    category: Category,
    for_wedge: bool,
    fate: &Fate,
) -> Outcome {
    let Phase::ChoosingCategory { final_question } = state.phase else {
        return Err(GameError::WrongPhase);
    };
    let question = fate.question.clone().ok_or(GameError::MissingQuestion)?;
    let player = state.current();
    let ask = Ask {
        question,
        category,
        for_wedge: for_wedge && !final_question && !player.wedges.contains(&category),
        final_question,
        answerer: player.id,
        role: Role::Turn,
        options_seed: None,
    };
    state.table_mut().phase = Phase::Asking { ask };
    Ok(vec![Event::QuestionOpened { category }])
}

fn toggle_wedge(state: &mut GameState) -> Outcome {
    let table = state.table_mut();
    let already_has = |ask: &Ask| table.players[table.turn].wedges.contains(&ask.category);
    match &table.phase {
        Phase::Asking { ask }
            if ask.role == Role::Turn && !ask.final_question && !already_has(ask) => {}
        _ => return Err(GameError::WrongPhase),
    }
    if let Phase::Asking { ask } = &mut table.phase {
        ask.for_wedge = !ask.for_wedge;
    }
    Ok(Vec::new())
}

fn enter_center(state: &mut GameState) -> Outcome {
    let Phase::ChoosingCategory { final_question } = state.phase else {
        return Err(GameError::WrongPhase);
    };
    if !state.current().has_all_wedges() {
        return Ok(vec![Event::CenterIsFree]);
    }
    let active = !final_question;
    state.table_mut().phase = Phase::ChoosingCategory {
        final_question: active,
    };
    Ok(vec![Event::FinalQuestion { active }])
}

fn cancel_question(state: &mut GameState) -> Outcome {
    let final_question = match &state.phase {
        Phase::Asking { ask } | Phase::Revealed { ask, .. } if ask.role == Role::Turn => {
            ask.final_question
        }
        _ => return Err(GameError::WrongPhase),
    };
    state.table_mut().phase = Phase::ChoosingCategory { final_question };
    Ok(vec![Event::QuestionClosed])
}

fn use_joker(state: &mut GameState, joker: Joker, fate: &Fate) -> Outcome {
    // Pass needs to know whom to pass to, and Steal belongs to the rivals.
    if !matches!(joker, Joker::Swap | Joker::ThreeOptions) || !state.can_use(joker) {
        return Err(GameError::JokerUnavailable);
    }
    let replacement = match joker {
        Joker::Swap => Some(fate.question.clone().ok_or(GameError::MissingQuestion)?),
        _ => None,
    };
    state.remember();
    let player = spend_own_joker(state, joker);
    let Phase::Asking { ask } = &mut state.table_mut().phase else {
        return Err(GameError::WrongPhase);
    };
    let used = Event::JokerUsed { player, joker };
    match replacement {
        Some(question) => {
            ask.question = question;
            ask.options_seed = None;
            Ok(vec![used, Event::QuestionReplaced])
        }
        None => {
            ask.options_seed = Some(fate.options_seed);
            Ok(vec![used, Event::OptionsShown])
        }
    }
}

fn pass_to(state: &mut GameState, to: PlayerId) -> Outcome {
    if !state.can_use(Joker::Pass) {
        return Err(GameError::JokerUnavailable);
    }
    if to == state.current().id || state.player(to).is_none() {
        return Err(GameError::UnknownPlayer);
    }
    state.remember();
    let from = spend_own_joker(state, Joker::Pass);
    if let Phase::Asking { ask } = &mut state.table_mut().phase {
        ask.answerer = to;
        ask.role = Role::Passed;
    }
    Ok(vec![
        Event::JokerUsed {
            player: from,
            joker: Joker::Pass,
        },
        Event::QuestionPassed { from, to },
    ])
}

fn choose_option(state: &mut GameState, index: u8) -> Outcome {
    match &state.phase {
        Phase::Asking { ask } if ask.options_seed.is_some() => {}
        _ => return Err(GameError::WrongPhase),
    }
    if index >= OPTION_COUNT {
        return Err(GameError::UnknownOption);
    }
    reveal(state, Some(index))
}

fn reveal(state: &mut GameState, chosen: Option<u8>) -> Outcome {
    let Phase::Asking { ask } = &state.phase else {
        return Err(GameError::WrongPhase);
    };
    let ask = ask.clone();
    state.table_mut().phase = Phase::Revealed { ask, chosen };
    Ok(vec![Event::AnswerRevealed])
}

fn judge(state: &mut GameState, correct: bool, fate: &Fate) -> Outcome {
    let (ask, covered) = match &state.phase {
        Phase::Asking { ask } => (ask.clone(), true),
        Phase::Revealed { ask, .. } => (ask.clone(), false),
        _ => return Err(GameError::WrongPhase),
    };
    // Only a miss that nobody has uncovered can be stolen, so this is read before the phase moves on.
    let thieves = state.potential_thieves();
    state.remember();

    let mut events = vec![Event::Judged {
        player: ask.answerer,
        correct,
    }];
    if correct && ask.final_question {
        state.table_mut().phase = Phase::Finished {
            winner: ask.answerer,
        };
        events.push(Event::GameWon {
            player: ask.answerer,
        });
        return Ok(events);
    }
    // A stolen question is worth its wedge and nothing else.
    if ask.role != Role::Thief {
        update_streaks(state, ask.answerer, correct, fate, &mut events);
    }

    if correct {
        if ask.for_wedge && player_mut(state, ask.answerer).wedges.insert(ask.category) {
            events.push(Event::WedgeWon {
                player: ask.answerer,
                category: ask.category,
            });
        }
        // Right or wrong, a question ends the turn. A passed one takes the turn with it.
        if ask.role == Role::Passed {
            set_turn(state, ask.answerer, &mut events);
        } else {
            next_turn(state, &mut events);
        }
        return Ok(events);
    }

    if ask.role == Role::Passed {
        player_mut(state, ask.answerer).skips_next_turn = true;
        events.push(Event::WillSkipTurn {
            player: ask.answerer,
        });
    }
    if !thieves.is_empty() {
        events.push(Event::StealOpened {
            candidates: thieves.clone(),
        });
        state.table_mut().phase = Phase::StealWindow {
            ask,
            candidates: thieves,
        };
    } else if covered {
        state.table_mut().phase = Phase::Missed { ask };
    } else {
        next_turn(state, &mut events);
    }
    Ok(events)
}

fn steal(state: &mut GameState, thief: PlayerId) -> Outcome {
    let ask = match &state.phase {
        Phase::StealWindow { ask, candidates } if candidates.contains(&thief) => ask.clone(),
        Phase::StealWindow { .. } => return Err(GameError::JokerUnavailable),
        _ => return Err(GameError::WrongPhase),
    };
    state.remember();
    let player = player_mut(state, thief);
    spend(player, Joker::Steal);
    // A wedge the thief already owns is no prize.
    let for_wedge = ask.for_wedge && !player.wedges.contains(&ask.category);
    let ask = Ask {
        answerer: thief,
        role: Role::Thief,
        for_wedge,
        ..ask
    };
    state.table_mut().phase = Phase::Asking { ask };
    Ok(vec![
        Event::JokerUsed {
            player: thief,
            joker: Joker::Steal,
        },
        Event::QuestionStolen { by: thief },
    ])
}

fn close_steal(state: &mut GameState) -> Outcome {
    let Phase::StealWindow { ask, .. } = &state.phase else {
        return Err(GameError::WrongPhase);
    };
    let ask = ask.clone();
    state.table_mut().phase = Phase::Missed { ask };
    Ok(vec![Event::StealClosed])
}

fn continue_after_miss(state: &mut GameState) -> Outcome {
    if !matches!(state.phase, Phase::Missed { .. }) {
        return Err(GameError::WrongPhase);
    }
    let mut events = Vec::new();
    next_turn(state, &mut events);
    Ok(events)
}

fn give_turn_to(state: &mut GameState, to: PlayerId) -> Outcome {
    if !matches!(state.phase, Phase::ChoosingCategory { .. }) {
        return Err(GameError::WrongPhase);
    }
    if state.player(to).is_none() || state.current().id == to {
        return Err(GameError::UnknownPlayer);
    }
    state.remember();
    let current = state.current().id;
    player_mut(state, current).hit_streak = 0;
    // The table's decision outranks a pending penalty.
    player_mut(state, to).skips_next_turn = false;
    let mut events = Vec::new();
    set_turn(state, to, &mut events);
    Ok(events)
}

fn move_player(state: &mut GameState, id: PlayerId, to: usize) -> Outcome {
    if !matches!(state.phase, Phase::ChoosingCategory { .. }) {
        return Err(GameError::WrongPhase);
    }
    let from = state.players.iter().position(|p| p.id == id);
    let Some(from) = from.filter(|_| to < state.players.len()) else {
        return Err(GameError::UnknownPlayer);
    };
    state.remember();
    let current = state.current().id;
    let table = state.table_mut();
    let player = table.players.remove(from);
    table.players.insert(to, player);
    if let Some(turn) = table.players.iter().position(|p| p.id == current) {
        table.turn = turn;
    }
    Ok(Vec::new())
}

fn discard_question(state: &mut GameState, fate: &Fate) -> Outcome {
    let ask = match &state.phase {
        Phase::Asking { ask } | Phase::Revealed { ask, .. } => ask.clone(),
        _ => return Err(GameError::WrongPhase),
    };
    let question = fate.question.clone().ok_or(GameError::MissingQuestion)?;
    // A paid Three options still applies to the question that replaces this one.
    let options_seed = ask.options_seed.map(|_| fate.options_seed);
    state.table_mut().phase = Phase::Asking {
        ask: Ask {
            question,
            options_seed,
            ..ask
        },
    };
    Ok(vec![Event::QuestionReplaced])
}

fn update_streaks(
    state: &mut GameState,
    id: PlayerId,
    correct: bool,
    fate: &Fate,
    events: &mut Vec<Event>,
) {
    let jokers_enabled = state.jokers_enabled;
    let player = player_mut(state, id);
    let streak = if correct {
        player.miss_streak = 0;
        player.hit_streak = player.hit_streak.saturating_add(1);
        player.hit_streak
    } else {
        player.hit_streak = 0;
        player.miss_streak = player.miss_streak.saturating_add(1);
        player.miss_streak
    };
    let earned = jokers_enabled
        && streak.is_multiple_of(STREAK_FOR_JOKER)
        && player.jokers.len() < MAX_JOKERS;
    if let (true, Some(joker)) = (earned, fate.joker) {
        player.jokers.push(joker);
        events.push(Event::JokerWon {
            player: id,
            joker,
            comeback: !correct,
        });
    }
}

fn next_turn(state: &mut GameState, events: &mut Vec<Event>) {
    let count = state.players.len();
    let mut turn = (state.turn + 1) % count;
    // Every skip is spent as it is applied, so this ends even if everybody has one.
    while state.players[turn].skips_next_turn {
        let player = &mut state.table_mut().players[turn];
        player.skips_next_turn = false;
        events.push(Event::TurnSkipped { player: player.id });
        turn = (turn + 1) % count;
    }
    let next = state.players[turn].id;
    set_turn(state, next, events);
}

fn set_turn(state: &mut GameState, id: PlayerId, events: &mut Vec<Event>) {
    let table = state.table_mut();
    if let Some(turn) = table.players.iter().position(|p| p.id == id) {
        table.turn = turn;
        table.joker_used_this_turn = false;
        events.push(Event::TurnChanged { player: id });
    }
    choose_next(state);
}

fn choose_next(state: &mut GameState) {
    state.table_mut().phase = Phase::ChoosingCategory {
        final_question: false,
    };
}

fn spend_own_joker(state: &mut GameState, joker: Joker) -> PlayerId {
    let table = state.table_mut();
    table.joker_used_this_turn = true;
    let player = &mut table.players[table.turn];
    spend(player, joker);
    player.id
}

fn spend(player: &mut Player, joker: Joker) {
    if let Some(held) = player.jokers.iter().position(|j| *j == joker) {
        player.jokers.remove(held);
    }
}

/// Only called with ids already checked against the table or taken from it.
fn player_mut(state: &mut GameState, id: PlayerId) -> &mut Player {
    state
        .table_mut()
        .players
        .iter_mut()
        .find(|p| p.id == id)
        .expect("player ids in the table are valid")
}
