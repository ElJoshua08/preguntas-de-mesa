use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};

use game_core::{
    Action, Difficulty, Event, MAX_PLAYERS, MIN_PLAYERS, NewPlayer, Phase, PlayerId, QuestionId,
};
use questions::Store;
use session::{Session, SessionError, Setup, Viewer, clean_name};
use tokio::sync::mpsc;

use crate::protocol::{LobbyPlayer, LobbyView, Seat, ServerMessage};

pub const STEAL_WINDOW: Duration = Duration::from_secs(5);
const MAX_DEVICES: usize = 16;

pub type Outbox = mpsc::Sender<ServerMessage>;

struct Device {
    controls: BTreeSet<PlayerId>,
    /// The connection that is open now; an older one of the same device must not close it.
    connection: Option<(u64, Outbox)>,
}

/// One table. The device that created it is the host and speaks for whoever has no phone.
pub struct Room {
    code: String,
    host: String,
    devices: HashMap<String, Device>,
    lobby: Vec<(PlayerId, NewPlayer)>,
    next_player: u32,
    jokers: bool,
    session: Option<Session>,
    store: Store,
    steal_deadline: Option<Instant>,
    pub last_activity: Instant,
}

impl Room {
    pub fn new(
        code: String,
        host: String,
        setup: Setup,
        store: Store,
    ) -> Result<Self, SessionError> {
        let setup = setup.cleaned()?;
        let lobby: Vec<_> = (0..)
            .map(PlayerId)
            .zip(setup.players)
            .take(MAX_PLAYERS)
            .collect();
        Ok(Room {
            code,
            devices: HashMap::from([(
                host.clone(),
                Device {
                    controls: BTreeSet::new(),
                    connection: None,
                },
            )]),
            host,
            next_player: lobby.len() as u32,
            lobby,
            jokers: setup.jokers,
            session: None,
            store,
            steal_deadline: None,
            last_activity: Instant::now(),
        })
    }

    pub fn knows(&self, token: &str) -> bool {
        self.devices.contains_key(token)
    }

    pub fn admit(&mut self, token: String) -> Result<(), &'static str> {
        if self.devices.len() >= MAX_DEVICES {
            // Someone who left without ever claiming a player leaves room for others.
            self.devices
                .retain(|t, d| *t == self.host || d.connection.is_some() || !d.controls.is_empty());
        }
        if self.devices.len() >= MAX_DEVICES {
            return Err("room_full");
        }
        self.devices.insert(
            token,
            Device {
                controls: BTreeSet::new(),
                connection: None,
            },
        );
        Ok(())
    }

    pub fn connect(&mut self, token: &str, connection: u64, outbox: Outbox) {
        let host = token == self.host;
        let welcome = ServerMessage::Welcome {
            code: self.code.clone(),
            token: token.to_owned(),
            host,
        };
        if let Some(device) = self.devices.get_mut(token) {
            let _ = outbox.try_send(welcome);
            device.connection = Some((connection, outbox));
        }
        self.broadcast(&[]);
    }

    pub fn disconnect(&mut self, token: &str, connection: u64) {
        if let Some(device) = self.devices.get_mut(token)
            && device
                .connection
                .as_ref()
                .is_some_and(|(id, _)| *id == connection)
        {
            device.connection = None;
            self.broadcast(&[]);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.devices.values().all(|d| d.connection.is_none())
    }

    pub fn add_player(
        &mut self,
        token: &str,
        name: &str,
        difficulty: Difficulty,
    ) -> Result<(), &'static str> {
        if self.session.is_some() {
            return Err("already_started");
        }
        if self.lobby.len() >= MAX_PLAYERS {
            return Err("player_count");
        }
        let name = clean_name(name).ok_or("names")?;
        if self
            .lobby
            .iter()
            .any(|(_, p)| p.name.to_lowercase() == name.to_lowercase())
        {
            return Err("names");
        }
        let id = PlayerId(self.next_player);
        self.next_player += 1;
        self.lobby.push((id, NewPlayer { name, difficulty }));
        if token != self.host
            && let Some(device) = self.devices.get_mut(token)
        {
            device.controls.insert(id);
        }
        self.broadcast(&[]);
        Ok(())
    }

    pub fn remove_player(&mut self, token: &str, player: PlayerId) -> Result<(), &'static str> {
        if self.session.is_some() {
            return Err("already_started");
        }
        if token != self.host && !self.devices[token].controls.contains(&player) {
            return Err("not_allowed");
        }
        self.lobby.retain(|(id, _)| *id != player);
        for device in self.devices.values_mut() {
            device.controls.remove(&player);
        }
        self.broadcast(&[]);
        Ok(())
    }

    /// A guest takes players nobody else has; the host can take anyone back.
    pub fn claim(&mut self, token: &str, players: Vec<PlayerId>) -> Result<(), &'static str> {
        let wanted: BTreeSet<PlayerId> = players.into_iter().collect();
        let known = self.player_ids();
        if !wanted.iter().all(|p| known.contains(p)) {
            return Err("unknown_player");
        }
        if token == self.host {
            for device in self.devices.values_mut() {
                device.controls.retain(|p| !wanted.contains(p));
            }
        } else {
            let taken = self
                .devices
                .iter()
                .any(|(t, d)| t != token && d.controls.iter().any(|p| wanted.contains(p)));
            if taken {
                return Err("player_taken");
            }
            if let Some(device) = self.devices.get_mut(token) {
                device.controls = wanted;
            }
        }
        self.broadcast(&[]);
        Ok(())
    }

    pub fn start(&mut self, token: &str) -> Result<(), &'static str> {
        if token != self.host {
            return Err("not_allowed");
        }
        // Starting over a finished game is a rematch with the same seats.
        if self
            .session
            .as_ref()
            .is_some_and(|s| !matches!(s.state().phase, Phase::Finished { .. }))
        {
            return Err("already_started");
        }
        if self.lobby.len() < MIN_PLAYERS {
            return Err("player_count");
        }
        // The game numbers players by position, so seats are renumbered to match.
        let order: HashMap<PlayerId, PlayerId> = self
            .lobby
            .iter()
            .map(|(id, _)| *id)
            .zip((0..).map(PlayerId))
            .collect();
        let players = self.lobby.iter().map(|(_, p)| p.clone()).collect();
        self.session = Some(
            Session::new(Setup {
                players,
                jokers: self.jokers,
            })
            .map_err(|e| e.code())?,
        );
        for device in self.devices.values_mut() {
            device.controls = device.controls.iter().map(|p| order[p]).collect();
        }
        for (position, (id, _)) in self.lobby.iter_mut().enumerate() {
            *id = PlayerId(position as u32);
        }
        self.broadcast(&[]);
        Ok(())
    }

    /// Runs an action. The result says whether a steal window has just opened, for its timer.
    pub fn act(&mut self, token: &str, action: &Action) -> Result<bool, &'static str> {
        let viewer = self.viewer(token);
        let session = self.session.as_mut().ok_or("not_now")?;
        if !viewer.may(session.state(), action) {
            return Err("not_allowed");
        }
        // The guests' clock is this one: the host's phone may close it, but not before time.
        if matches!(action, Action::CloseSteal) {
            return Err("not_now");
        }
        self.run(action).map_err(|e| e.code())
    }

    fn run(&mut self, action: &Action) -> Result<bool, SessionError> {
        let Some(session) = self.session.as_mut() else {
            return Ok(false);
        };
        let before = session.open_question().cloned();
        let events = session.act(&self.store, action)?;
        let after = session.open_question().cloned();
        let stealing = matches!(session.state().phase, Phase::StealWindow { .. });
        self.steal_deadline = stealing.then(|| Instant::now() + STEAL_WINDOW);
        if let (Action::DiscardQuestion, Some(id)) = (action, &before) {
            self.tell_host(ServerMessage::QuestionBanned { id: id.clone() });
        }
        let drawn = matches!(
            action,
            Action::PickCategory { .. } | Action::UseJoker { .. } | Action::DiscardQuestion
        );
        if let (true, Some(id)) = (drawn && before != after, after) {
            self.tell_host(ServerMessage::QuestionUsed { id });
        }
        self.broadcast(&events);
        Ok(stealing)
    }

    /// Called by the timer of a steal window. A window reopened by undo has a later deadline.
    pub fn close_expired_steal(&mut self) {
        if self
            .steal_deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            let _ = self.run(&Action::CloseSteal);
        }
    }

    pub fn report(&mut self, token: &str) -> Result<(), &'static str> {
        if token != self.host && self.devices[token].controls.is_empty() {
            return Err("not_allowed");
        }
        let session = self.session.as_ref().ok_or("not_now")?;
        session.report(&self.store).map_err(|e| e.code())?;
        if let Some(id) = session.open_question().cloned() {
            self.tell_host(ServerMessage::QuestionBanned { id });
        }
        Ok(())
    }

    pub fn remember(&self, used: &[QuestionId], banned: &[QuestionId]) -> Result<(), SessionError> {
        for id in used {
            self.store.mark_used(id)?;
        }
        for id in banned {
            self.store.discard(id)?;
        }
        Ok(())
    }

    fn player_ids(&self) -> BTreeSet<PlayerId> {
        self.lobby.iter().map(|(id, _)| *id).collect()
    }

    fn viewer(&self, token: &str) -> Viewer {
        let host = token == self.host;
        let controls = if host {
            let mut free = self.player_ids();
            for (other, device) in &self.devices {
                if *other != self.host {
                    free.retain(|p| !device.controls.contains(p));
                }
            }
            free
        } else {
            self.devices
                .get(token)
                .map(|d| d.controls.clone())
                .unwrap_or_default()
        };
        Viewer { controls, host }
    }

    fn seats(&self) -> Vec<Seat> {
        self.lobby
            .iter()
            .map(|(id, _)| {
                let guest = self
                    .devices
                    .iter()
                    .find(|(t, d)| **t != self.host && d.controls.contains(id));
                let device = guest
                    .map(|(_, d)| d)
                    .or_else(|| self.devices.get(&self.host));
                Seat {
                    player: *id,
                    own_phone: guest.is_some(),
                    connected: device.is_some_and(|d| d.connection.is_some()),
                }
            })
            .collect()
    }

    fn message_for(&self, token: &str, events: &[Event]) -> Option<ServerMessage> {
        let viewer = self.viewer(token);
        let Some(session) = &self.session else {
            return Some(ServerMessage::Lobby {
                lobby: LobbyView {
                    players: self
                        .lobby
                        .iter()
                        .map(|(id, p)| LobbyPlayer {
                            id: *id,
                            name: p.name.clone(),
                            difficulty: p.difficulty,
                        })
                        .collect(),
                    jokers: self.jokers,
                    controls: viewer.controls.into_iter().collect(),
                    host: viewer.host,
                    seats: self.seats(),
                },
            });
        };
        Some(ServerMessage::Game {
            view: Box::new(session.view(&self.store, &viewer).ok()?),
            events: events.to_vec(),
            steal_ms: self
                .steal_deadline
                .map(|d| d.saturating_duration_since(Instant::now()).as_millis() as u64),
            seats: self.seats(),
        })
    }

    /// Every device always gets the whole state, so one that slept or came late needs nothing else.
    fn broadcast(&mut self, events: &[Event]) {
        self.last_activity = Instant::now();
        let mut stuck = Vec::new();
        for (token, device) in &self.devices {
            if let Some((_, outbox)) = &device.connection
                && let Some(message) = self.message_for(token, events)
                && outbox.try_send(message).is_err()
            {
                stuck.push(token.clone());
            }
        }
        // Dropping the outbox closes that socket; the phone reconnects and starts clean.
        for token in stuck {
            if let Some(device) = self.devices.get_mut(&token) {
                device.connection = None;
            }
        }
    }

    fn tell_host(&self, message: ServerMessage) {
        if let Some((_, outbox)) = self
            .devices
            .get(&self.host)
            .and_then(|d| d.connection.as_ref())
        {
            let _ = outbox.try_send(message);
        }
    }
}

#[cfg(test)]
mod tests {
    use game_core::{Category, GameState, Joker, Table};
    use questions::{Pool, bundled};

    use super::*;

    const HOST: &str = "host";
    const GUEST: &str = "guest";

    fn room_with_thief() -> Room {
        let player = |name: &str| NewPlayer {
            name: name.into(),
            difficulty: Difficulty::Easy,
        };
        let setup = Setup {
            players: vec![player("Ana"), player("Leo")],
            jokers: true,
        };
        let store = Store::in_memory(Pool::IncludingDrafts, &bundled()).unwrap();
        let mut room = Room::new("CODE".into(), HOST.into(), setup, store).unwrap();
        room.admit(GUEST.into()).unwrap();
        room.claim(GUEST, vec![PlayerId(1)]).unwrap();
        room.start(HOST).unwrap();
        let mut table = Table::clone(room.session.as_ref().unwrap().state());
        table.players[1].jokers = vec![Joker::Steal];
        room.session = Some(Session::restore(GameState::from_table(table), &room.store).unwrap());
        room.act(
            HOST,
            &Action::PickCategory {
                category: Category::Arts,
                for_wedge: false,
                special: false,
            },
        )
        .unwrap();
        assert!(
            room.act(HOST, &Action::Judge { correct: false }).unwrap(),
            "a steal window opens"
        );
        room
    }

    fn phase(room: &Room) -> &Phase {
        &room.session.as_ref().unwrap().state().phase
    }

    #[test]
    fn a_steal_window_closes_only_when_its_time_is_up() {
        let mut room = room_with_thief();
        assert_eq!(room.act(HOST, &Action::CloseSteal), Err("not_now"));
        room.close_expired_steal();
        assert!(matches!(phase(&room), Phase::StealWindow { .. }));
        room.steal_deadline = Some(Instant::now());
        room.close_expired_steal();
        assert!(matches!(phase(&room), Phase::Missed { .. }));
    }

    #[test]
    fn a_finished_game_can_be_played_again_with_the_same_seats() {
        let mut room = room_with_thief();
        assert_eq!(room.start(HOST), Err("already_started"));
        let mut table = Table::clone(room.session.as_ref().unwrap().state());
        table.phase = Phase::Finished {
            winner: PlayerId(0),
        };
        room.session = Some(Session::restore(GameState::from_table(table), &room.store).unwrap());
        room.start(HOST).unwrap();
        assert!(matches!(phase(&room), Phase::ChoosingCategory { .. }));
        assert!(room.viewer(GUEST).controls.contains(&PlayerId(1)));
    }

    #[test]
    fn a_late_timer_does_not_touch_a_question_already_stolen() {
        let mut room = room_with_thief();
        assert_eq!(
            room.act(
                HOST,
                &Action::Steal {
                    player: PlayerId(1)
                }
            ),
            Err("not_allowed")
        );
        room.act(
            GUEST,
            &Action::Steal {
                player: PlayerId(1),
            },
        )
        .unwrap();
        room.close_expired_steal();
        assert!(matches!(phase(&room), Phase::Asking { .. }));
    }

    #[test]
    fn the_host_can_take_back_a_player_whose_phone_is_gone() {
        let mut room = room_with_thief();
        assert!(!room.viewer(HOST).controls.contains(&PlayerId(1)));
        room.claim(HOST, vec![PlayerId(1)]).unwrap();
        assert!(room.viewer(HOST).controls.contains(&PlayerId(1)));
        assert!(room.viewer(GUEST).controls.is_empty());
    }
}
