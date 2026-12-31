<script lang="ts">
  import { onBackButtonPress } from '@tauri-apps/api/app'
  import { invoke } from '@tauri-apps/api/core'
  import { onMount } from 'svelte'
  import { explain } from './lib/catalog'
  import { hush, keepScreenOn, native, voiceStatus } from './lib/device'
  import { LocalGame, RoomGame, pageServer, type Game } from './lib/game.svelte'
  import { preferences } from './lib/preferences.svelte'
  import { isDark, paintTheme } from './lib/theme'
  import type { Setup } from './lib/types'
  import Board from './screens/Board.svelte'
  import Lobby from './screens/Lobby.svelte'
  import SetupScreen from './screens/Setup.svelte'

  const SETUP_KEY = 'last_setup'

  let game = $state.raw<Game | null>(null)
  let last = $state.raw<Setup | null>(null)
  let ready = $state(false)
  let failure = $state('')
  let board = $state<Board>()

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
        const found = invited ? await RoomGame.join(pageServer(), invited) : ((await RoomGame.resume()) ?? (await LocalGame.resume()))
        if (found) enter(found)
      } catch (error) {
        failure = explain(error instanceof Error ? error.message : '')
      }
      ready = true
    })()
  })

  $effect.pre(() => paintTheme(isDark()))

  // With a game open, Android's back button belongs to the game. Otherwise it leaves the app as usual.
  $effect(() => {
    if (!native || !board) return
    const listener = onBackButtonPress(() => board?.back())
    return () => void listener.then((l) => l.unregister())
  })
  $effect(() => {
    void keepScreenOn(game !== null)
  })

  const room = $derived(game instanceof RoomGame ? game : null)
</script>

{#if game && room?.gone}
  <section class="screen over">
    <h1>La sala se ha cerrado</h1>
    <button class="big primary" onclick={leave}>Volver al inicio</button>
  </section>
{:else if game && room?.lobby}
  <Lobby game={room} lobby={room.lobby} {failure} onleave={leave} />
{:else if game?.view}
  {#key game}<Board bind:this={board} {game} first={game.view} onleave={leave} onchange={leave} />{/key}
{:else if ready}
  {#if failure && invited}
    <p class="failure" role="alert">{failure}</p>
  {/if}
  <SetupScreen
    {last}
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
    inset: auto 16px 170px;
    padding: 12px 18px;
    border-radius: 22px;
    background: var(--ink);
    color: var(--bg);
    font-weight: 600;
  }
</style>
