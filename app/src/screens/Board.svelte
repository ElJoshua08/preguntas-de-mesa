<script lang="ts">
  import { onMount, tick, untrack } from 'svelte'
  import { CATEGORIES, COLORS, ICONS, JOKERS, explain, look, playerColor } from '../lib/catalog'
  import { buzz, hush, voiceStatus } from '../lib/device'
  import { RoomGame, type Game } from '../lib/game.svelte'
  import { centerOf, confetti, flyWedge, letters, tileOf } from '../lib/motion'
  import { preferences } from '../lib/preferences.svelte'
  import type { Category, GameEvent, GameView, Joker, PlayerId } from '../lib/types'
  import Icon from '../ui/Icon.svelte'
  import Invite from '../ui/Invite.svelte'
  import PlayerRail from '../ui/PlayerRail.svelte'
  import QuestionCard from '../ui/QuestionCard.svelte'
  import SeatPicker from '../ui/SeatPicker.svelte'
  import Sheet from '../ui/Sheet.svelte'
  import ThemePicker from '../ui/ThemePicker.svelte'
  import TileGrid from '../ui/TileGrid.svelte'
  import Victory from '../ui/Victory.svelte'

  let {
    game,
    first,
    onhome,
    onleave,
    onchange,
  }: { game: Game; first: GameView; /** Leaves the game waiting. */ onhome: () => void; onleave: () => void; onchange: () => void } = $props()

  const NOTICE_MS = 4500
  /** Long enough to see the wedge land before the board moves on to the next player. */
  const PRIZE_MS = 1700
  const HOLD_TIP = 'Toca el color. Si es una casilla especial, mantenlo pulsado: acertar da un comodín.'
  const WON = { streak: 'Racha', comeback: 'Remontada', special: 'Casilla especial' }
  const NOTHING_NEW = 'Toca el color de la pregunta. Para cambiar el orden, mantén pulsado un nombre y arrástralo.'

  /** What is on screen. It trails the game while a card is still on its way back. */
  // svelte-ignore state_referenced_locally
  let view = $state.raw(first)
  let card = $state<QuestionCard>()
  let grid: TileGrid
  let title: HTMLElement
  let notice = $state('')
  let noticeTimer: ReturnType<typeof setTimeout> | undefined
  let sheet = $state<'menu' | 'jokers' | 'invite' | 'seats' | null>(null)
  let confirming = $state(false)
  let picking = $state(false)
  let showingPrize = $state(false)
  let watching = $state(false)
  let queue = Promise.resolve()

  const room = $derived(game instanceof RoomGame ? game : null)
  const current = $derived(view.players.find((p) => p.id === view.turn)!)
  const nameOf = (id: PlayerId) => view.players.find((p) => p.id === id)?.name ?? ''
  const ownTurn = $derived(view.host || view.controls.includes(view.turn))
  const mayPick = $derived(
    view.phase === 'choosing' &&
      !picking &&
      !showingPrize &&
      (view.finalQuestion ? view.host || view.controls.some((id) => id !== view.turn) : ownTurn),
  )
  const lead = $derived.by(() => {
    if (view.finalQuestion) return 'Los demás eligen color para'
    const hits = current.hitStreak
    if (hits > 1) return `Lleva ${hits} aciertos seguidos`
    return 'Le toca a'
  })
  const tip = $derived.by(() => {
    if (view.finalQuestion) return 'Pregunta final: si acierta, gana.'
    if (!ownTurn) return `Elige ${current.name}, en su móvil.`
    if (current.wedges.length === 6) return 'Ya tiene los seis. Le falta llegar al centro.'
    return view.jokersEnabled ? HOLD_TIP : NOTHING_NEW
  })
  const chooseSeat = $derived(room !== null && !view.host && view.controls.length === 0 && !watching)

  function say(text: string) {
    clearTimeout(noticeTimer)
    notice = text
    noticeTimer = setTimeout(() => (notice = ''), NOTICE_MS)
  }

  function describe(events: GameEvent[]): string {
    const parts: string[] = []
    const wedge = events.some((e) => e.type === 'wedge_won')
    const skipped = events.some((e) => e.type === 'turn_skipped')
    for (const e of events) {
      if (e.type === 'wedge_won') parts.push(`Quesito de ${look(e.category).name.toLowerCase()} para ${nameOf(e.player)}.`)
      if (e.type === 'judged' && e.correct && !wedge) parts.push(`${nameOf(e.player)} acierta.`)
      if (e.type === 'joker_won') parts.push(`${WON[e.reason]}: ${nameOf(e.player)} gana ${JOKERS[e.joker].name}.`)
      if (e.type === 'jokers_full') parts.push(`${nameOf(e.player)} ya no puede guardar más comodines.`)
      if (e.type === 'joker_blocked') parts.push(`El Escudo de ${nameOf(e.player)} para ${JOKERS[e.joker].name}.`)
      if (e.type === 'joker_taken') parts.push(`${nameOf(e.to)} le quita ${JOKERS[e.joker].name} a ${nameOf(e.from)}.`)
      if (e.type === 'wedge_lost') parts.push(`${nameOf(e.player)} pierde el quesito de ${look(e.category).name.toLowerCase()}.`)
      if (e.type === 'will_skip_turn' && !skipped) parts.push(`${nameOf(e.player)} perderá su próximo turno.`)
      if (e.type === 'turn_kept') parts.push(`${nameOf(e.player)} sigue jugando.`)
      if (e.type === 'extra_turn') parts.push(`${nameOf(e.player)} repite turno.`)
      if (e.type === 'turn_skipped') parts.push(`${nameOf(e.player)} pierde el turno.`)
      if (e.type === 'turn_changed') parts.push(`Turno para ${nameOf(e.player)}.`)
      if (e.type === 'center_is_free') parts.push('Sin los seis quesitos, en el centro eliges tú el color.')
      if (e.type === 'undone') parts.push('Jugada deshecha.')
    }
    return parts.join(' ')
  }

  function celebrate(events: GameEvent[], from: Category | null) {
    if (events.some((e) => ['turn_changed', 'turn_kept', 'extra_turn'].includes(e.type))) grid.deal(60)
    const hit = events.some((e) => e.type === 'judged' && e.correct)
    const tile = from && tileOf(from)
    if (!hit || !tile) return
    const wedges = events.flatMap((e) => (e.type === 'wedge_won' ? [e.category] : []))
    confetti(...centerOf(tile), wedges.length ? 34 : 14, wedges.length ? COLORS : [look(from).color])
    for (const won of wedges) void flyWedge(won, look(won).color).then(() => buzz('tap'))
  }

  async function present(next: GameView, events: GameEvent[]) {
    const before = view.question
    const after = next.question
    if (before && !after) {
      await card?.leave()
      const text = describe(events)
      if (text) say(text)
      const winner = events.flatMap((e) => (e.type === 'wedge_won' || (e.type === 'joker_won' && e.reason === 'special') ? [e.player] : []))[0]
      if (winner !== undefined && winner !== next.turn) {
        showingPrize = true
        picking = false
        view = { ...next, turn: winner }
        await tick()
        celebrate(events.filter((e) => e.type !== 'turn_changed'), before.category)
        await new Promise((done) => setTimeout(done, PRIZE_MS))
        showingPrize = false
        view = next
        await tick()
        grid.deal(60)
        return
      }
      view = next
      await tick()
      if (next.phase !== 'finished') celebrate(events, before.category)
      if (next.phase === 'choosing') picking = false
      return
    } else if (before && after && before.id !== after.id) {
      await card?.swapOut()
      view = next
      await tick()
      card?.swapIn()
    } else {
      view = next
      await tick()
      if (!after) celebrate(events, null)
    }
    if (next.phase === 'choosing') picking = false
    const text = describe(events)
    if (text) say(text)
  }

  function pick(category: Category, special: boolean) {
    picking = true
    notice = ''
    void game.act({ type: 'pick_category', category, for_wedge: true, special })
  }

  /** The Android back button. Says whether there was something to close. */
  export function back(): void {
    if (sheet) sheet = null
    else if (view.question && ownTurn && view.question.role === 'turn' && ['asking', 'revealed'].includes(view.phase))
      void game.act({ type: 'cancel_question' })
    else if (view.question && ownTurn && view.phase !== 'missed') void game.act({ type: 'undo' })
    else if (!view.question && view.phase !== 'finished') openMenu()
  }
  function openMenu() {
    confirming = false
    sheet = 'menu'
  }
  function toggleVoice() {
    preferences.muted = !preferences.muted
    preferences.save()
    hush()
    say(preferences.muted ? 'Lectura en alto apagada.' : 'Lectura en alto encendida.')
  }

  $effect(() => {
    const { name } = current
    untrack(() => letters(title, name))
  })
  $effect(() => {
    // A rejected pick must not leave the colours asleep.
    if (!picking) return
    const timer = setTimeout(() => (picking = false), 1500)
    return () => clearTimeout(timer)
  })

  onMount(() => {
    game.onupdate = (next, events) => {
      queue = queue.then(() => present(next, events)).catch((error: unknown) => console.error(error))
    }
    game.onfailure = (code) => {
      picking = false
      card?.settle()
      say(explain(code))
    }
    if (game.view && game.view !== view) game.onupdate(game.view, [])
    grid.deal(120)
    if (view.host)
      void voiceStatus().then((status) => {
        if (status === 'no_spanish') say('Este móvil no tiene voz en español. Instálala en los ajustes de texto a voz.')
        if (status === 'unavailable') say('Este móvil no puede leer en alto.')
      })
    return () => {
      clearTimeout(noticeTimer)
      game.onupdate = () => {}
      game.onfailure = () => {}
    }
  })
</script>

{#snippet explained(joker: Joker)}
  <div class="joker"><span style:background={JOKERS[joker].color}><Icon path={JOKERS[joker].icon} /></span><p><b>{JOKERS[joker].name}.</b> {JOKERS[joker].does}</p></div>
{/snippet}

<section class="screen" style:--player={playerColor(current.id)} inert={view.question !== null || view.phase === 'finished'}>
  <header>
    <p>{lead}</p>
    <div class="buttons">
      <button class="round" aria-label="Deshacer la última jugada" disabled={!view.canUndo || (!view.host && !view.controls.length)} onclick={() => game.act({ type: 'undo' })}>
        <Icon path={ICONS.undo} />
      </button>
      {#if view.host}
        <button class="round" aria-label="Lectura en alto" aria-pressed={!preferences.muted} onclick={toggleVoice}>
          <Icon path={preferences.muted ? ICONS.muted : ICONS.sound} />
        </button>
      {/if}
      <button class="round" aria-label="Menú de la partida" onclick={openMenu}><Icon path={ICONS.menu} /></button>
    </div>
    <h1 class={{ long: current.name.length > 9 }} bind:this={title}>{current.name}</h1>
  </header>

  <div class="status">
    <div class="pips" role="img" aria-label="{current.wedges.length} de 6 quesitos">
      {#each CATEGORIES as { id, color } (id)}
        <i class={{ on: current.wedges.includes(id) }} data-pip={id} style:background={color}></i>
      {/each}
    </div>
    <div class="jokers">
      {#each current.jokers as joker, i (i)}
        <span role="img" aria-label={JOKERS[joker].name} style:background={JOKERS[joker].color}><Icon path={JOKERS[joker].icon} /></span>
      {/each}
    </div>
  </div>

  <TileGrid bind:this={grid} enabled={mayPick} resting={!view.question && !sheet} holdable={view.jokersEnabled && !view.finalQuestion} onpick={pick} />

  <div class="hint">
    <p class={{ news: notice || (room && !room.online) }} role="status">
      {room && !room.online ? 'Sin conexión. Reconectando…' : notice || tip}
    </p>
    <button class={['center', { on: view.finalQuestion }]} aria-pressed={view.finalQuestion} disabled={!ownTurn} onclick={() => game.act({ type: 'enter_center' })}>
      Centro
    </button>
  </div>

  <PlayerRail players={view.players} turn={view.turn} seats={game.seats} enabled={ownTurn && view.phase === 'choosing' && !showingPrize} ongive={(player) => game.act({ type: 'give_turn_to', player })} onmove={(player, to) => game.act({ type: 'move_player', player, to })} />
</section>

{#if view.question}
  <QuestionCard bind:this={card} {view} question={view.question} {game} onnotice={say} />
  {#if notice || (room && !room.online)}
    <p class="over" role="status">{room && !room.online ? 'Sin conexión. Reconectando…' : notice}</p>
  {/if}
{/if}

{#if view.phase === 'finished' && view.winner !== null}
  <Victory name={nameOf(view.winner)} host={view.host} onagain={() => game.rematch()} {onchange} onundo={() => game.act({ type: 'undo' })} />
{/if}

{#if chooseSeat && room}
  <Sheet title="¿Quién eres?" onclose={() => (watching = true)}>
    <p>Si compartís móvil, marcad a todos desde el menú. Cierra para mirar sin jugar.</p>
    <SeatPicker players={view.players} controls={view.controls} seats={game.seats} onclaim={(p) => room.claim(p)} />
  </Sheet>
{:else if sheet}
  <Sheet title={sheet === 'menu' ? 'Partida' : sheet === 'jokers' ? 'Comodines' : sheet === 'invite' ? 'Entrar en la sala' : '¿Quién usa este móvil?'} onclose={() => (sheet = null)}>
    {#if sheet === 'menu'}
      {#if view.jokersEnabled && current.jokers.length}
        <p class="heading">Comodines de {current.name}</p>
        {#each current.jokers as joker, i (i)}
          {@render explained(joker)}
        {/each}
      {/if}
      {#if view.jokersEnabled}
        <button class="big" onclick={() => (sheet = 'jokers')}>Ver todos los comodines</button>
      {/if}
      {#if room}
        <button class="big" onclick={() => (sheet = 'invite')}>Entrar con otro móvil</button>
        <button class="big" onclick={() => (sheet = 'seats')}>Quién usa este móvil</button>
      {/if}
      <p class="heading">Aspecto</p>
      <ThemePicker />
      <button class="big" onclick={onhome}>Volver a los juegos</button>
      {#if confirming}
        <p>{room && !view.host ? 'Podrás volver con el mismo código.' : 'Se perderá la partida en curso.'}</p>
        <button class="big primary" onclick={onleave}>Sí, salir</button>
      {:else}
        <button class="big danger" onclick={() => (confirming = true)}>Salir de la partida</button>
      {/if}
    {:else if sheet === 'jokers'}
      <p>Se ganan en las casillas especiales y con tres aciertos o tres fallos seguidos. Uno por turno y cuatro guardados como mucho.</p>
      {#each Object.keys(JOKERS) as joker (joker)}
        {@render explained(joker as Joker)}
      {/each}
    {:else if room && sheet === 'invite'}
      <Invite link={room.link} code={room.code} />
    {:else if room && sheet === 'seats'}
      {#if view.host}
        <p>Este móvil lleva a todos los que no tienen el suyo. Toca a alguien para recuperarlo.</p>
        <div class="takeback">
          {#each game.seats.filter((s) => s.own_phone) as seat (seat.player)}
            <button class="big" onclick={() => room.claim([seat.player])}>{nameOf(seat.player)}{seat.connected ? '' : ' (sin conexión)'}</button>
          {:else}
            <p>Nadie está jugando con otro móvil.</p>
          {/each}
        </div>
      {:else}
        <SeatPicker players={view.players} controls={view.controls} seats={game.seats} onclaim={(p) => room.claim(p)} />
      {/if}
    {/if}
  </Sheet>
{/if}

<style>
  .screen {
    background: radial-gradient(50% 38% at 50% 0, color-mix(in srgb, var(--player) 42%, transparent), transparent);
  }
  header {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    column-gap: 12px;
  }
  header p {
    color: var(--soft);
    font-weight: 500;
    line-height: 1.2;
  }
  .buttons {
    display: flex;
    gap: 8px;
  }
  h1 {
    grid-column: 1 / -1;
    font-size: clamp(44px, 14vw, 60px);
    line-height: 1.08;
    font-weight: 700;
    letter-spacing: -0.035em;
    white-space: nowrap;
  }
  .long {
    font-size: clamp(34px, 10.6vw, 46px);
  }
  .status {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 24px;
  }
  .pips {
    display: flex;
    gap: 6px;
  }
  .pips i {
    width: 26px;
    height: 10px;
    border-radius: 5px;
    opacity: 0.3;
    transition: opacity 0.3s, transform 0.6s var(--spring);
  }
  .pips .on {
    opacity: 1;
    transform: scaleY(1.35);
  }
  .jokers {
    display: flex;
    gap: 6px;
  }
  .jokers span,
  .joker span {
    flex: none;
    width: 32px;
    height: 32px;
    border-radius: 11px;
    display: grid;
    place-items: center;
    color: #1e1438;
  }
  .jokers span {
    animation: arrive 0.6s var(--spring) backwards;
  }
  @keyframes arrive {
    from { transform: scale(0); }
  }
  .jokers :global(svg) {
    width: 21px;
  }
  .hint {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-height: 54px;
  }
  .hint p {
    font-size: 14px;
    line-height: 1.28;
    color: var(--soft);
  }
  .hint .news {
    color: var(--ink);
    font-weight: 600;
  }
  .center {
    flex: none;
    height: 44px;
    padding: 0 18px;
    border-radius: 22px;
    background: var(--fill);
    font-weight: 600;
    font-size: 15px;
  }
  .center:disabled {
    opacity: 0.4;
  }
  .center.on {
    background: var(--accent);
    color: var(--on-accent);
  }
  .over {
    position: absolute;
    z-index: 3;
    top: calc(var(--pad-top) + 54px);
    left: 16px;
    right: 16px;
    padding: 12px 18px;
    border-radius: 22px;
    background: var(--ink);
    color: var(--bg);
    font-size: 15px;
    font-weight: 600;
    pointer-events: none;
  }
  .heading {
    font-weight: 650;
    padding-left: 4px;
  }
  .joker {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 0 4px 6px;
    font-size: 15px;
  }
  .joker span {
    width: 44px;
    height: 44px;
    border-radius: 15px;
  }
  .joker :global(svg) {
    width: 26px;
  }
  .takeback {
    display: grid;
    gap: 8px;
  }
</style>
