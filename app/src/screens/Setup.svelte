<script lang="ts">
  import { flip } from 'svelte/animate'
  import { DIFFICULTIES, ICONS, explain, playerColor } from '../lib/catalog'
  import { buzz, native } from '../lib/device'
  import { calm } from '../lib/motion'
  import { preferences } from '../lib/preferences.svelte'
  import { isDark } from '../lib/theme'
  import type { Difficulty, Setup } from '../lib/types'
  import Icon from '../ui/Icon.svelte'
  import Sheet from '../ui/Sheet.svelte'

  let {
    last,
    onhome,
    onplay,
    onroom,
    onjoin,
  }: {
    last: Setup | null
    onhome: () => void
    /** Absent in a browser, where every game lives in a room. */
    onplay?: (setup: Setup) => Promise<void>
    onroom: (setup: Setup) => Promise<void>
    onjoin: (code: string) => Promise<void>
  } = $props()

  interface Row {
    key: number
    name: string
    difficulty: Difficulty
  }
  const MAX = 8
  const NEXT: Record<Difficulty, Difficulty> = { easy: 'medium', medium: 'hard', hard: 'easy' }

  let nextKey = 0
  const row = (name = '', difficulty: Difficulty = 'medium'): Row => ({ key: nextKey++, name, difficulty })
  // svelte-ignore state_referenced_locally
  let rows = $state<Row[]>(last ? last.players.map((p) => row(p.name, p.difficulty)) : [row(), row(), row(), row()])
  // svelte-ignore state_referenced_locally
  let jokers = $state(last?.jokers ?? true)
  let selected = $state<number | null>(null)
  let failure = $state('')
  let working = $state(false)
  let sheet = $state<'server' | 'join' | null>(null)
  let code = $state('')
  let list: HTMLElement

  const placeholder = (i: number) => `Jugador ${i + 1}`
  const setup = (): Setup => ({
    players: rows.map(({ name, difficulty }, i) => ({ name: name.trim() || placeholder(i), difficulty })),
    jokers,
  })

  async function run(task: () => Promise<void>) {
    failure = ''
    working = true
    try {
      await task()
    } catch (error) {
      failure = explain(error instanceof Error ? error.message : '')
    } finally {
      working = false
    }
  }
  function room() {
    if (native && !preferences.server.trim()) sheet = 'server'
    else void run(() => onroom(setup()))
  }

  function moveRow(from: number, to: number) {
    const [moved] = rows.splice(from, 1)
    if (moved) rows.splice(Math.max(0, Math.min(rows.length, to)), 0, moved)
  }

  let pointer: number | null = null
  let dragging = $state<number | null>(null)
  let moved = false
  function grab(e: PointerEvent, key: number) {
    if (e.button || pointer !== null) return
    pointer = e.pointerId
    moved = false
    dragging = key
    ;(e.currentTarget as Element).setPointerCapture(pointer)
  }
  function drag(e: PointerEvent) {
    if (e.pointerId !== pointer) return
    const from = rows.findIndex((r) => r.key === dragging)
    const slots = [...list.children].map((c) => (c as HTMLElement).offsetTop + (c as HTMLElement).offsetHeight / 2)
    const y = e.clientY - list.getBoundingClientRect().top
    let to = 0
    for (let i = 1; i < slots.length; i++) if (Math.abs(slots[i]! - y) < Math.abs(slots[to]! - y)) to = i
    if (to === from) return
    moved = true
    moveRow(from, to)
    buzz('tick')
  }
  function letGo(e: PointerEvent, key: number) {
    if (e.pointerId !== pointer) return
    pointer = null
    dragging = null
    if (!moved) selected = selected === key ? null : key
  }

  function onenter(e: KeyboardEvent) {
    if (e.key !== 'Enter') return
    const inputs = [...list.querySelectorAll('input')]
    const next = inputs[inputs.indexOf(e.currentTarget as HTMLInputElement) + 1]
    if (next) next.focus()
    else (e.currentTarget as HTMLElement).blur()
  }
</script>

<section class="screen">
  <header>
    <button class="round" aria-label="Volver a los juegos" onclick={onhome}><Icon path={ICONS.back} /></button>
    <h1>¿Quién juega?</h1>
    <button class="round" aria-label={isDark() ? 'Poner el modo claro' : 'Poner el modo oscuro'} onclick={() => preferences.setTheme(isDark() ? 'light' : 'dark')}>
      <Icon path={isDark() ? ICONS.sun : ICONS.moon} />
    </button>
  </header>

  <div class="scroll">
    <ul bind:this={list}>
      {#each rows as player, i (player.key)}
        <li class={{ dragging: dragging === player.key }} animate:flip={{ duration: calm() ? 0 : 260 }}>
          <button
            class="handle"
            style:--player={playerColor(i)}
            aria-label="Mover o quitar a {player.name || placeholder(i)}"
            aria-expanded={selected === player.key}
            onpointerdown={(e) => grab(e, player.key)}
            onpointermove={drag}
            onpointerup={(e) => letGo(e, player.key)}
            onpointercancel={(e) => letGo(e, player.key)}
            onclick={(e) => e.detail === 0 && (selected = selected === player.key ? null : player.key)}
          ><Icon path={ICONS.handle} /></button>
          {#if selected === player.key}
            <span class="name">{player.name || placeholder(i)}</span>
            <button class="round" aria-label="Subir" disabled={i === 0} onclick={() => moveRow(i, i - 1)}><Icon path={ICONS.up} /></button>
            <button class="round" aria-label="Bajar" disabled={i === rows.length - 1} onclick={() => moveRow(i, i + 1)}><Icon path={ICONS.down} /></button>
            <button class="round" aria-label="Quitar" disabled={rows.length <= 2} onclick={() => rows.splice(i, 1)}><Icon path={ICONS.trash} /></button>
          {:else}
            <input
              bind:value={player.name}
              placeholder={placeholder(i)}
              aria-label="Nombre del jugador {i + 1}"
              maxlength="14"
              autocomplete="off"
              autocapitalize="words"
              enterkeyhint={i === rows.length - 1 ? 'done' : 'next'}
              onkeydown={onenter}
            />
            <button
              class="level {player.difficulty}"
              aria-label="Dificultad de {player.name || placeholder(i)}: {DIFFICULTIES[player.difficulty]}"
              onclick={() => (player.difficulty = NEXT[player.difficulty])}
            >{DIFFICULTIES[player.difficulty]}</button>
          {/if}
        </li>
      {/each}
    </ul>
    {#if rows.length < MAX}
      <button class="add" onclick={() => rows.push(row())}><Icon path={ICONS.plus} />Añadir jugador</button>
    {/if}
    <button class="option" role="switch" aria-checked={jokers} onclick={() => (jokers = !jokers)}>
      <span><b>Comodines</b><small>Cada jugador empieza con dos al azar</small></span>
      <i></i>
    </button>
  </div>

  {#if failure}<p class="failure" role="alert">{failure}</p>{/if}
  {#if onplay}
    <button class="big primary" disabled={working} onclick={() => run(() => onplay(setup()))}>Empezar</button>
    <div class="others">
      <button class="big" disabled={working} onclick={room}>Varios móviles</button>
      <button class="big" disabled={working} onclick={() => (sheet = 'join')}>Unirse</button>
    </div>
  {:else}
    <button class="big primary" disabled={working} onclick={room}>Crear la sala</button>
    <button class="big" disabled={working} onclick={() => (sheet = 'join')}>Unirse a una sala</button>
  {/if}
</section>

{#if sheet}
  <Sheet title={sheet === 'server' ? 'Servidor de salas' : 'Unirse a una sala'} onclose={() => (sheet = null)}>
    <form
      onsubmit={(e) => {
        e.preventDefault()
        const task = sheet === 'server' ? () => onroom(setup()) : () => onjoin(code)
        preferences.save()
        sheet = null
        void run(task)
      }}
    >
      {#if native}
        <label>Dirección del servidor<input bind:value={preferences.server} required inputmode="url" autocapitalize="none" autocomplete="off" placeholder="salas.ejemplo.es" /></label>
      {/if}
      {#if sheet === 'join'}
        <label>Código de la sala<input class="code" bind:value={code} required maxlength="6" autocapitalize="characters" autocomplete="off" /></label>
      {/if}
      <button class="big primary">{sheet === 'join' ? 'Entrar' : 'Crear la sala'}</button>
    </form>
  </Sheet>
{/if}

<style>
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding-top: 8px;
  }
  h1 {
    flex: 1;
    font-size: clamp(30px, 8.6vw, 38px);
    line-height: 1.05;
    letter-spacing: -0.035em;
  }
  .scroll {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-inline: -16px;
    padding-inline: 16px;
  }
  ul {
    position: relative;
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 8px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 60px;
    padding: 0 8px;
    border-radius: 22px;
    background: var(--fill);
  }
  .dragging {
    background: var(--off);
  }
  .handle {
    flex: none;
    width: 44px;
    height: 52px;
    display: grid;
    place-items: center;
    color: #1e1438;
    touch-action: none;
  }
  .handle::before {
    content: '';
    grid-area: 1 / 1;
    width: 40px;
    height: 40px;
    border-radius: 14px;
    background: var(--player);
  }
  .handle :global(svg) {
    grid-area: 1 / 1;
    z-index: 1;
    width: 20px;
  }
  li input,
  .name {
    flex: 1;
    height: 52px;
    font-size: 19px;
    font-weight: 600;
  }
  .name {
    display: grid;
    align-items: center;
    overflow: hidden;
    white-space: nowrap;
  }
  input::placeholder {
    color: var(--soft);
    opacity: 1;
  }
  li input:focus {
    outline: none;
  }
  li:focus-within {
    box-shadow: 0 0 0 2px var(--ink);
  }
  .level {
    flex: none;
    width: 84px;
    height: 44px;
    border-radius: 22px;
    font-size: 15px;
    font-weight: 600;
    background: var(--science);
    color: #1e1438;
  }
  .level.hard {
    background: var(--entertainment);
    color: #fff;
  }
  .level.medium {
    background: var(--history);
  }
  li .round {
    background: var(--bg);
  }
  .add {
    min-height: 48px;
    display: inline-flex;
    align-items: center;
    align-self: flex-start;
    gap: 8px;
    padding: 0 14px;
    font-weight: 600;
  }
  .add :global(svg) {
    width: 20px;
  }
  .option {
    min-height: 60px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 6px 14px;
    text-align: left;
  }
  .option span {
    display: grid;
  }
  small {
    font-size: 14px;
    color: var(--soft);
  }
  .option i {
    flex: none;
    width: 54px;
    height: 32px;
    padding: 3px;
    border-radius: 16px;
    background: var(--off);
    transition: background 0.25s;
  }
  .option i::before {
    content: '';
    display: block;
    width: 26px;
    height: 26px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 4px #0004;
    transition: transform 0.3s var(--glide);
  }
  .option[aria-checked='true'] i {
    background: var(--science);
  }
  .option[aria-checked='true'] i::before {
    transform: translateX(22px);
  }
  .others {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .failure {
    font-weight: 600;
  }
  form {
    display: grid;
    gap: 14px;
  }
  label {
    display: grid;
    gap: 6px;
    font-weight: 600;
  }
  label input {
    height: 56px;
    padding: 0 18px;
    border-radius: 18px;
    background: var(--fill);
    font-size: 19px;
  }
  .code {
    text-transform: uppercase;
    letter-spacing: 0.2em;
  }
</style>
