<script lang="ts">
  import { onBackButtonPress } from '@tauri-apps/api/app'
  import { invoke } from '@tauri-apps/api/core'
  import { onMount, tick } from 'svelte'
  import { explain } from './lib/catalog'
  import { hush, keepScreenOn, native, voiceStatus } from './lib/device'
  import { FULL_CLIP, OUT, animate, clipAround } from './lib/motion'
  import { LocalGame, RoomGame, pageServer, type Game } from './lib/game.svelte'
  import { preferences } from './lib/preferences.svelte'
  import { isDark, paintTheme } from './lib/theme'
  import type { Setup } from './lib/types'
  import Board from './screens/Board.svelte'
  import Home, { type Place } from './screens/Home.svelte'
  import Lobby from './screens/Lobby.svelte'
  import SetupScreen from './screens/Setup.svelte'
  import Stop from './stop/Stop.svelte'

  const SETUP_KEY = 'last_setup'

  let game = $state.raw<Game | null>(null)
  let last = $state.raw<Setup | null>(null)
  let ready = $state(false)
  let failure = $state('')
  let board = $state<Board>()
  let stop = $state<Stop>()
  let place = $state<Place | 'home'>('home')

  const invited = /^\/j\/([A-Za-z]+)\/?$/.exec(location.pathname)?.[1]
  const server = () => (native ? preferences.server.trim() : pageServer())

  async function loadSetup(): Promise<Setup | null> {
    try {
      if (native) return await invoke<Setup | null>('last_setup')
      return JSON.parse(localStorage.getItem(SETUP_KEY) ?? 'null') as Setup | null
    } catch {
      return null
    }
  }
  function saveSetup(setup: Setup) {
    last = setup
    try {
      if (native) void invoke('save_setup', { setup }).catch(() => {})
      else localStorage.setItem(SETUP_KEY, JSON.stringify(setup))
    } catch {
      // Private browsing.
    }
  }

  function enter(next: Game) {
    failure = ''
    next.onfailure = (code) => (failure = explain(code))
    game = next
    place = 'questions'
  }
  /** The screen of the game grows out of its card. */
  async function open(next: Place, card: HTMLElement) {
    const from = card.getBoundingClientRect()
    failure = ''
    place = next
    await tick()
    const screen = document.querySelector('#app > .screen')
    if (screen) void animate(screen, [{ clipPath: clipAround(from), opacity: 0.4 }, { clipPath: FULL_CLIP, opacity: 1 }], { duration: 420, easing: OUT })
  }
  function goHome() {
    hush()
    place = 'home'
  }
  async function leave() {
    hush()
    await game?.leave()
    game = null
    if (!native) history.replaceState(null, '', '/')
  }
  async function createRoom(setup: Setup) {
    saveSetup(setup)
    preferences.save()
    enter(await RoomGame.create(server(), setup))
  }

  onMount(() => {
    void (async () => {
      await preferences.load()
      last = await loadSetup()
      if (native) void voiceStatus()
      try {
        const room = invited ? await RoomGame.join(pageServer(), invited) : await RoomGame.resume()
        const local = room ? null : await LocalGame.resume()
        if (room) enter(room)
        // Nobody is waiting on the other side, so the list of games comes first.
        if (local) {
          enter(local)
          place = 'home'
        }
      } catch (error) {
        failure = explain(error instanceof Error ? error.message : '')
      }
      ready = true
    })()
  })

  $effect.pre(() => paintTheme(isDark()))

  // Inside a game, Android's back button belongs to it. From the list of games it leaves the app as usual.
  $effect(() => {
    if (!native || place === 'home') return
    const listener = onBackButtonPress(() => (place === 'stop' ? stop?.back() : board ? board.back() : goHome()))
    return () => void listener.then((l) => l.unregister())
  })
  $effect(() => {
    void keepScreenOn(place === 'stop' || (place === 'questions' && game !== null))
  })

  const room = $derived(game instanceof RoomGame ? game : null)
  const playing = $derived.by(() => {
    if (!game || room?.gone) return null
    const view = game.view
    if (!view) return 'Hay una sala abierta'
    return view.phase === 'finished' ? 'Partida terminada' : `Partida a medias: le toca a ${view.players.find((p) => p.id === view.turn)?.name}`
  })
</script>

{#if place === 'stop'}
  <Stop bind:this={stop} onhome={goHome} />
{:else if ready && place === 'home'}
  {#if failure && invited}
    <p class="failure" role="alert">{failure}</p>
  {/if}
  <Home {playing} onopen={open} />
{:else if game && room?.gone}
  <section class="screen over">
    <h1>La sala se ha cerrado</h1>
    <button class="big primary" onclick={leave}>Volver al inicio</button>
  </section>
{:else if game && room?.lobby}
  <Lobby game={room} lobby={room.lobby} {failure} onleave={leave} />
{:else if game?.view}
  {#key game}<Board bind:this={board} {game} first={game.view} onhome={goHome} onleave={leave} onchange={leave} />{/key}
{:else if ready}
  <SetupScreen
    {last}
    onhome={goHome}
    onplay={native ? async (setup) => enter(await LocalGame.start(setup)) : undefined}
    onroom={createRoom}
    onjoin={async (code) => enter(await RoomGame.join(server(), code))}
  />
{/if}

<style>
  .over {
    justify-content: center;
  }
  h1 {
    font-size: 40px;
    line-height: 1.05;
    letter-spacing: -0.035em;
  }
  .failure {
    position: absolute;
    z-index: 1;
    inset: auto 16px 24px;
    padding: 12px 18px;
    border-radius: 22px;
    background: var(--ink);
    color: var(--bg);
    font-weight: 600;
  }
</style>
