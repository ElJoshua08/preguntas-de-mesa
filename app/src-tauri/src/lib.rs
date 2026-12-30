//! The app shell: it keeps the database and the game in progress, and hands the interface views of it.

mod speech;

use std::sync::{Mutex, MutexGuard, PoisonError};

use game_core::{Action, Event, GameState, QuestionId};
use questions::{Pool, Store, StoreError, bundled};
use serde::Serialize;
use serde_json::Value;
use session::{GameView, Session, SessionError, Setup, Viewer};
use tauri::{Manager, State};

const GAME: &str = "game";
const LAST_SETUP: &str = "last_setup";
const PREFERENCES: &str = "preferences";

struct Phone {
    store: Store,
    session: Option<Session>,
}

struct Shared(Mutex<Phone>);

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Phone> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What the interface gets when a command fails: a code it knows how to explain.
#[derive(Debug, Serialize)]
struct Failure(&'static str);

impl From<SessionError> for Failure {
    fn from(error: SessionError) -> Self {
        Failure(error.code())
    }
}

impl From<StoreError> for Failure {
    fn from(error: StoreError) -> Self {
        SessionError::from(error).into()
    }
}

type Answer<T> = Result<T, Failure>;

#[derive(Serialize)]
struct Update {
    view: GameView,
    events: Vec<Event>,
}

#[derive(Serialize)]
struct Memory {
    used: Vec<QuestionId>,
    banned: Vec<QuestionId>,
}

impl Phone {
    fn update(&self, events: Vec<Event>) -> Answer<Update> {
        let session = self.session.as_ref().ok_or(Failure("not_now"))?;
        self.store.save(GAME, session.state())?;
        let view = session.view(&self.store, &Viewer::single_phone(session.state()))?;
        Ok(Update { view, events })
    }
}

#[tauri::command]
fn resume_game(phone: State<Shared>) -> Answer<Option<GameView>> {
    let mut phone = phone.lock();
    if phone.session.is_none() {
        // A game saved by an incompatible version is not worth failing to start over.
        let saved: Option<GameState> = phone.store.load(GAME).unwrap_or(None);
        let Some(saved) = saved else { return Ok(None) };
        phone.session = Some(Session::restore(saved, &phone.store)?);
    }
    Ok(Some(phone.update(Vec::new())?.view))
}

#[tauri::command]
fn new_game(phone: State<Shared>, setup: Setup) -> Answer<GameView> {
    let mut phone = phone.lock();
    let session = Session::new(setup.clone())?;
    phone.store.save(LAST_SETUP, &setup)?;
    phone.session = Some(session);
    Ok(phone.update(Vec::new())?.view)
}

#[tauri::command]
fn act(phone: State<Shared>, action: Action) -> Answer<Update> {
    let mut phone = phone.lock();
    let Phone { store, session } = &mut *phone;
    let events = session
        .as_mut()
        .ok_or(Failure("not_now"))?
        .act(store, &action)?;
    phone.update(events)
}

#[tauri::command]
fn report_question(phone: State<Shared>) -> Answer<()> {
    let phone = phone.lock();
    Ok(phone
        .session
        .as_ref()
        .ok_or(Failure("not_now"))?
        .report(&phone.store)?)
}

#[tauri::command]
fn leave_game(phone: State<Shared>) -> Answer<()> {
    let mut phone = phone.lock();
    phone.session = None;
    Ok(phone.store.forget(GAME)?)
}

#[tauri::command]
fn last_setup(phone: State<Shared>) -> Answer<Option<Setup>> {
    Ok(phone.lock().store.load(LAST_SETUP).unwrap_or(None))
}

#[tauri::command]
fn save_setup(phone: State<Shared>, setup: Setup) -> Answer<()> {
    Ok(phone.lock().store.save(LAST_SETUP, &setup)?)
}

/// The questions this phone has seen or banned, for a room on the server to avoid them too.
#[tauri::command]
fn question_memory(phone: State<Shared>) -> Answer<Memory> {
    let store = &phone.lock().store;
    let mut banned = store.discarded()?;
    banned.extend(store.reported()?);
    Ok(Memory {
        used: store.used()?,
        banned,
    })
}

#[tauri::command]
fn remember_used(phone: State<Shared>, id: QuestionId) -> Answer<()> {
    Ok(phone.lock().store.mark_used(&id)?)
}

#[tauri::command]
fn remember_banned(phone: State<Shared>, id: QuestionId) -> Answer<()> {
    Ok(phone.lock().store.discard(&id)?)
}

#[tauri::command]
fn load_preferences(phone: State<Shared>) -> Answer<Option<Value>> {
    Ok(phone.lock().store.load(PREFERENCES).unwrap_or(None))
}

#[tauri::command]
fn save_preferences(phone: State<Shared>, preferences: Value) -> Answer<()> {
    Ok(phone.lock().store.save(PREFERENCES, &preferences)?)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_haptics::init())
        .plugin(tauri_plugin_table::init())
        .setup(|app| {
            app.manage(speech::start());
            let folder = app.path().app_data_dir()?;
            std::fs::create_dir_all(&folder)?;
            let pool = if cfg!(feature = "drafts") {
                Pool::IncludingDrafts
            } else {
                Pool::ReviewedOnly
            };
            let store = Store::open(&folder.join("game.db"), pool, &bundled())?;
            app.manage(Shared(Mutex::new(Phone {
                store,
                session: None,
            })));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            resume_game,
            new_game,
            act,
            report_question,
            leave_game,
            last_setup,
            save_setup,
            question_memory,
            remember_used,
            remember_banned,
            load_preferences,
            save_preferences,
            speech::voice_ready,
            speech::say,
            speech::hush,
        ])
        .run(tauri::generate_context!())
        .expect("the app can start");
}
