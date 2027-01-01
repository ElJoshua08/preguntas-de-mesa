# Sobremesa

Companion app for games played around a table. Two so far:

- **Trivial:** for a trivia board game. It reads the questions, keeps score and handles the jokers.
- **Stop:** draws the letter, keeps the time and suggests categories. It lives in `app/src/stop`.

The name is provisional. The interface is in Spanish.

| Path | What it is |
| --- | --- |
| `crates/game-core` | Rules as a pure state machine; chance comes from outside |
| `crates/questions` | Question format, validator and SQLite store |
| `crates/session` | A game with its questions; who may see what |
| `crates/voice` | The voice: a small AI model that runs on the device |
| `crates/server` | Rooms over WebSocket, in memory; also serves the web |
| `app` | Svelte interface, shared by the web and the Tauri app |
| `plugins/tauri-plugin-table` | Android: system voice as a fallback, screen always on |
| `content/questions` | The questions |

## Commands

```sh
scripts/voice-model.sh           # once: the voice of the app, 129 MB
cargo test                       # rules, content validator, rooms
pnpm install && scripts/e2e.sh   # interface, in a browser against the real server
scripts/android.sh debug         # APK; also release, and targets such as x86_64
QUESTIONS=drafts cargo run -p server   # http://127.0.0.1:8787 (needs pnpm --dir app build)
```

On Linux the app builds with `pnpm --dir app tauri build --no-bundle`. It needs WebKitGTK and glibc
2.38 or newer; `scripts/linux.Dockerfile` has everything. `cargo test` skips the app by default.
`cargo test -p voice -- --include-ignored` also tries the real voice.

## Questions

All of them are `draft` with no source: nobody has checked them yet. The server only uses reviewed
questions unless `QUESTIONS=drafts`. The app includes drafts through its default `drafts` feature,
which has to be turned off before publishing.

## Rooms

The server keeps rooms in memory: restarting it ends the games. The release APK only connects over
HTTPS; the debug APK also accepts `http://`, for trying it at home.

On Android 17 an app needs the "local network" permission to reach a server at a home address. The
app does not ask for it yet, so for a test at home use a cable and `adb reverse tcp:8787 tcp:8787`,
with `http://localhost:8787` as the server. A public HTTPS server is not affected.

## Licence

The code and the questions are under the [MIT licence](LICENSE). The voice is Supertonic 3, by
Supertone Inc.: it is not in this repository, and it has its own licence, OpenRAIL-M, which has to go
with any app that carries the model. See [docs/voice.md](docs/voice.md).

The big letters are [Fredoka](https://github.com/hafontia/Fredoka-One), cut down to the alphabet, under the
[SIL Open Font License](app/public/fonts/Fredoka-OFL.txt).
