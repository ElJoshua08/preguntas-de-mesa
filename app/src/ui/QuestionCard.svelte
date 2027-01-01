<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { ICONS, JOKERS, look } from '../lib/catalog'
  import { buzz, hush, speak } from '../lib/device'
  import type { Game } from '../lib/game.svelte'
  import { FULL_CLIP, OUT, SPRING, animate, calm, centerOf, clipOf, confetti, letters, tileOf } from '../lib/motion'
  import { preferences } from '../lib/preferences.svelte'
  import type { Action, GameView, Joker, PlayerId, QuestionView } from '../lib/types'
  import HoldButton from './HoldButton.svelte'
  import Icon from './Icon.svelte'

  let {
    view,
    question: q,
    game,
    onnotice,
  }: { view: GameView; question: QuestionView; game: Game; onnotice: (text: string) => void } = $props()

  /** These two wait for their moment; the rest are played from the card. */
  const WAITING: Joker[] = ['steal', 'shield']
  const TARGETED: Partial<Record<Joker, string>> = {
    pass: '¿A quién se la pasas?',
    skip_turn: '¿Quién pierde el turno?',
    pickpocket: '¿A quién le quitas un comodín?',
  }
  const STEPS = { voice: 250, silent: 55 }
  const JUDGE_DISTANCE = 100
  const FLICK = 0.6

  let card: HTMLElement
  let middle: HTMLElement
  let lit = $state(0)
  let talking = $state(false)
  let aiming = $state<Joker | null>(null)
  let more = $state(false)
  let moving = $state(false)
  let pulling = $state(false)
  let lean = $state(0)
  let sent = false
  let reading = 0
  let now = $state(performance.now())

  const theme = $derived(look(q.category))
  const words = $derived(q.text.split(' '))
  const name = (id: PlayerId) => view.players.find((p) => p.id === id)?.name ?? ''
  const current = $derived(view.players.find((p) => p.id === view.turn))
  const uncovered = $derived(view.phase === 'revealed' || view.phase === 'missed')
  const right = (option: number) => uncovered && q.answer?.correctOption === option
  const ownTurn = $derived(view.host || view.controls.includes(view.turn))
  const answering = $derived(view.host || view.controls.includes(q.answerer))
  const mayJudge = $derived(view.host || view.controls.some((id) => id !== q.answerer))
  /** Rivals on their own phones hold the answer from the start, so they can judge straight away. */
  const judging = $derived(mayJudge && (view.phase === 'revealed' || (view.phase === 'asking' && q.answer !== null)))
  const mayClose = $derived(ownTurn && q.role === 'turn' && (view.phase === 'asking' || view.phase === 'revealed'))
  const jokers = $derived(
    view.phase === 'asking' && q.role === 'turn' && ownTurn && view.jokersEnabled && !view.finalQuestion
      ? [...new Set(current?.jokers)].filter((j) => !WAITING.includes(j))
      : [],
  )
  const targets = $derived(
    view.players.filter(
      (p) =>
        p.id !== view.turn &&
        (aiming !== 'skip_turn' || !p.skipsNextTurn) &&
        (aiming !== 'pickpocket' || p.jokers.length > 0),
    ),
  )
  /** Only the phones of whoever holds a Robo offer to play it. */
  const robbers = $derived(view.phase === 'asking' ? q.thieves.filter((id) => view.controls.includes(id)) : [])
  const secondsLeft = $derived(Math.max(0, Math.ceil((game.stealUntil - now) / 1000)))
  const heading = $derived.by(() => {
    if (view.phase === 'steal_window') return '¿Quién la roba?'
    if (q.role === 'thief') return `${name(q.answerer)} la roba`
    if (q.role === 'passed') return `Marrón para ${name(q.answerer)}`
    if (view.finalQuestion) return 'Pregunta final'
    return theme.name
  })

  async function act(action: Action) {
    if (sent) return
    sent = true
    await game.act(action)
    // In a room the answer arrives later; a second tap meanwhile would act on what comes next.
    setTimeout(() => (sent = false), 250)
  }

  /** Lights the words up with the voice if it reports its progress, or at a steady pace if not. */
  function read() {
    const run = ++reading
    const aloud = view.host && !preferences.muted
    const starts: number[] = []
    let position = 0
    for (const word of words) {
      starts.push(position)
      position += word.length + 1
    }
    let followsVoice = false
    lit = 0
    const step = () => {
      if (run !== reading || followsVoice) return
      lit += 1
      if (lit < words.length) setTimeout(step, aloud && !calm() ? STEPS.voice : STEPS.silent)
    }
    if (!aloud) {
      setTimeout(step, 200)
      return
    }
    talking = true
    void speak(q.text, {
      untimed: () => setTimeout(step, 420),
      word: (at) => {
        if (run !== reading) return
        followsVoice = true
        lit = starts.filter((s) => s <= at).length
      },
      end: () => {
        if (run !== reading) return
        talking = false
        if (followsVoice) lit = words.length
      },
    })
  }
  function stopReading() {
    reading++
    talking = false
    lit = words.length
    hush()
  }

  $effect(() => {
    if (view.phase !== 'steal_window') return
    now = performance.now()
    const clock = setInterval(() => (now = performance.now()), 200)
    return () => clearInterval(clock)
  })

  let spokenOptions = false
  let wasUncovered = false
  // Reacts to what the game says happened, whichever phone did it.
  $effect(() => {
    if (uncovered && !wasUncovered) {
      stopReading()
      buzz('tap')
      requestAnimationFrame(() => card?.scrollTo({ top: card.scrollHeight, behavior: calm() ? 'auto' : 'smooth' }))
    }
    wasUncovered = uncovered
  })
  $effect(() => {
    if (view.phase !== 'asking') stopReading()
  })
  $effect(() => {
    const options = q.options
    if (options && !spokenOptions && view.phase === 'asking' && view.host && !preferences.muted) {
      stopReading()
      void speak(options.join(', o '))
    }
    spokenOptions = options !== null
  })
  $effect(() => {
    if (preferences.muted) {
      hush()
      talking = false
    }
  })

  const popOption = (i: number) => (node: HTMLElement) => {
    void animate(node, [{ opacity: 0, transform: 'translateY(16px)' }, { opacity: 1, transform: 'none' }], {
      duration: 620,
      delay: i * 80,
      easing: SPRING,
    })
  }
  // A room repeats the whole state whenever anything changes; each option celebrates only once.
  const marked = new WeakSet<HTMLElement>()
  const markChosen = (chosen: boolean, right: boolean) => (node: HTMLElement) => {
    if (!chosen || marked.has(node)) return
    marked.add(node)
    if (right) confetti(...centerOf(node), 16, [theme.ink])
    void animate(
      node,
      right
        ? [{ transform: 'scale(1)' }, { transform: 'scale(1.06)' }, { transform: 'none' }]
        : [0, -12, 11, -8, 6, -3, 0].map((x) => ({ transform: `translateX(${x}px)` })),
      { duration: right ? 420 : 460 },
    )
  }
  function rise(node: HTMLElement) {
    void animate(node, [{ opacity: 0, transform: 'translateY(24px)' }, { opacity: 1, transform: 'none' }], { duration: 420, easing: OUT })
  }
  function spell(node: HTMLElement) {
    letters(node, node.textContent ?? '')
  }

  onMount(() => {
    moving = true
    void animate(card, [{ clipPath: clipOf(q.category) }, { clipPath: FULL_CLIP }], {
      duration: 480,
      easing: 'cubic-bezier(.25,1,.3,1)',
    }).then(() => (moving = false))
    ;[...card.children].forEach((child, i) => {
      if (child.classList.contains('mark')) return
      void animate(child, [{ opacity: 0, transform: 'translateY(26px)' }, { opacity: 1, transform: 'none' }], {
        duration: 640,
        delay: 90 + i * 45,
        easing: SPRING,
      })
    })
    if (view.phase === 'asking') read()
    else lit = words.length
    return () => {
      reading++
      hush()
    }
  })

  /** The card shrinks back into its tile. The board removes it afterwards. */
  export async function leave() {
    moving = true
    reading++
    hush()
    const from = card.style.transform
    card.style.transform = ''
    if (from) void animate(card, [{ transform: from }, { transform: 'none' }], { duration: 380, easing: OUT })
    for (const child of card.children) void animate(child, [{ opacity: 1 }, { opacity: 0 }], { duration: 140, keep: true })
    await animate(card, [{ clipPath: FULL_CLIP }, { clipPath: clipOf(q.category) }], { duration: 380, easing: OUT, keep: true })
    const tile = tileOf(q.category)
    if (tile) void animate(tile, [{ transform: 'scale(1.07)' }, { transform: 'none' }], { duration: 560, easing: SPRING })
  }
  export async function swapOut() {
    moving = true
    stopReading()
    more = false
    aiming = null
    await animate(middle, [{ transform: 'none' }, { transform: 'translateX(-560px) rotate(-22deg)' }], {
      duration: 260,
      easing: 'cubic-bezier(.5,0,.9,.5)',
      keep: true,
    })
  }
  export function swapIn() {
    middle.getAnimations().forEach((a) => a.cancel())
    middle.style.transform = ''
    void animate(middle, [{ transform: 'translateX(480px) rotate(18deg)' }, { transform: 'none' }], { duration: 760, easing: SPRING })
    moving = false
    if (view.phase === 'asking') read()
  }

  // Pull down to put the card back; slide sideways to judge.
  let pointer: number | null = null
  let axis: 'x' | 'y' | null = null
  let start = { x: 0, y: 0, time: 0 }
  let dx = 0
  let dy = 0

  function down(e: PointerEvent) {
    if (e.button || moving || pointer !== null || (e.target as Element).closest('button')) return
    pointer = e.pointerId
    start = { x: e.clientX, y: e.clientY, time: e.timeStamp }
    axis = null
    dx = dy = 0
  }
  function drag(e: PointerEvent) {
    if (e.pointerId !== pointer) return
    dx = e.clientX - start.x
    dy = e.clientY - start.y
    if (!axis) {
      if (Math.hypot(dx, dy) < 9) return
      axis = Math.abs(dx) > Math.abs(dy) ? 'x' : 'y'
      if (axis === 'y' ? dy < 0 || card.scrollTop > 0 || !mayClose : !judging) {
        pointer = null
        return
      }
      card.setPointerCapture(e.pointerId)
      pulling = axis === 'y'
    }
    if (axis === 'y') {
      const pull = Math.max(0, dy)
      card.style.transform = `translateY(${pull * 0.7}px) scale(${1 - Math.min(0.16, pull / 2200)})`
    } else {
      middle.style.transform = `translateX(${dx}px) rotate(${dx / 22}deg)`
      lean = Math.max(-1, Math.min(1, dx / JUDGE_DISTANCE))
    }
  }
  async function drop(e: PointerEvent, cancelled = false) {
    if (e.pointerId !== pointer) return
    pointer = null
    const speed = (axis === 'y' ? dy : dx) / Math.max(1, e.timeStamp - start.time)
    if (axis === 'y') {
      if (!cancelled && (dy > 120 || (speed > FLICK && dy > 30))) return act({ type: 'cancel_question' })
      const from = card.style.transform
      card.style.transform = ''
      await animate(card, [{ transform: from }, { transform: 'none' }], { duration: 520, easing: SPRING })
      pulling = false
    } else if (axis === 'x') {
      const from = middle.style.transform
      if (!cancelled && (Math.abs(dx) > JUDGE_DISTANCE || (Math.abs(speed) > FLICK && Math.abs(dx) > 30))) {
        const side = Math.sign(dx)
        lean = side
        await animate(middle, [{ transform: from }, { transform: `translateX(${side * 560}px) rotate(${side * 24}deg)` }], {
          duration: 220,
          easing: 'ease-out',
          keep: true,
        })
        await judge(side > 0)
        return
      }
      lean = 0
      middle.style.transform = ''
      void animate(middle, [{ transform: from }, { transform: 'none' }], { duration: 620, easing: SPRING })
    }
  }
  async function judge(correct: boolean) {
    buzz(correct ? 'hit' : 'miss')
    await act({ type: 'judge', correct })
  }
  /** Puts the card back in its place, after a rejected action or one that leaves it on the table. */
  export function settle() {
    if (pointer !== null || moving || !middle) return
    lean = 0
    pulling = false
    card.style.transform = ''
    if (middle.style.transform) {
      middle.style.transform = ''
      middle.getAnimations().forEach((a) => a.cancel())
    }
  }
  $effect(() => {
    void view
    untrack(settle)
  })

  function aim(player: PlayerId) {
    const joker = aiming
    aiming = null
    if (joker) void act({ type: 'use_joker_on', joker, player })
  }
  function flag(action: 'discard' | 'report') {
    more = false
    if (action === 'discard') return void act({ type: 'discard_question' })
    void game.report()
    onnotice('Marcada para revisarla. No volverá a salir.')
  }
</script>

<!-- Both gestures have their buttons: the cross at the top, and Falló and Acertó at the bottom. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section
  class={['screen card', { pulling, light: theme.ink === '#fff' }]}
  bind:this={card}
  style:--c={theme.color}
  style:--f={theme.ink}
  aria-label="Pregunta de {theme.name}"
  onpointerdown={down}
  onpointermove={drag}
  onpointerup={drop}
  onpointercancel={(e) => drop(e, true)}
  onscroll={() => card.scrollLeft && (card.scrollLeft = 0)}
>
  <div class="mark"><div><Icon path={theme.icon} /></div></div>

  <div class="top">
    {#if mayClose}
      <button class="round" aria-label="Volver a los colores" onclick={() => act({ type: 'cancel_question' })}>
        <Icon path={ICONS.close} />
      </button>
    {/if}
    <b>{heading}</b>
    {#if q.wedgeAvailable && view.phase === 'asking' && ownTurn}
      <button class="pill" aria-pressed={q.forWedge} onclick={() => act({ type: 'toggle_wedge' })}>Por quesito</button>
    {:else if q.forWedge}
      <span class="pill still">Por quesito</span>
    {/if}
    {#if view.phase === 'asking' || view.phase === 'revealed'}
      <button class="round" aria-label="Más opciones" aria-expanded={more} onclick={() => (more = !more)}>
        <Icon path={ICONS.menu} />
      </button>
    {/if}
  </div>
  {#if q.special || q.boost}
    <p class="stakes">
      {#if q.special}<span><Icon path={ICONS.star} />Especial: si acierta, gana un comodín</span>{/if}
      {#if q.boost}<span><Icon path={JOKERS[q.boost].icon} />{JOKERS[q.boost].name}</span>{/if}
    </p>
  {/if}
  {#if more}
    <div class="more" {@attach rise}>
      <button class="pill" onclick={() => flag('discard')}>Vaya mierda de pregunta</button>
      <button class="pill" onclick={() => flag('report')}>Esto está mal</button>
    </div>
  {/if}

  <div class="middle" bind:this={middle}>
    <h2 class={['text', { small: view.phase === 'steal_window' }]} aria-live="polite">
      {#each words as word, i (i)}<span class={{ lit: i < lit }}>{word}</span>{' '}{/each}
    </h2>

    {#if q.options}
      <div class={['options', { done: uncovered }]}>
        {#each q.options as option, i (option)}
          <button class={{ right: right(i), wrong: uncovered && q.chosen === i && !right(i) }}
            disabled={uncovered || !answering || view.phase !== 'asking'}
            {@attach popOption(i)}
            {@attach markChosen(uncovered && q.chosen === i, right(i))}
            onclick={() => act({ type: 'choose_option', index: i })}
          >{option}</button>
        {/each}
      </div>
    {/if}

    {#if view.phase === 'steal_window'}
      <div class="thieves" {@attach rise}>
        {#each q.thieves as thief (thief)}
          <button class="big solid" disabled={!view.controls.includes(thief)} onclick={() => act({ type: 'steal', player: thief })}>
            {name(thief)}
          </button>
        {/each}
        <p class="clock" role="timer">{secondsLeft} s</p>
        <div class="fuse"><i style:animation-duration="{Math.max(0, game.stealUntil - performance.now())}ms"></i></div>
      </div>
    {:else if q.answer}
      <div class="answer" {@attach rise}>
        {#if !uncovered}<p class="secret">Que no la vea {name(q.answerer)}</p>{/if}
        {#key q.answer.text}<h2 {@attach spell}>{q.answer.text}</h2>{/key}
        <p>{q.answer.note}</p>
      </div>
    {/if}

    {#if lean !== 0}
      <div class={['stamp', { no: lean < 0 }]} style:opacity={Math.abs(lean)} style:transform="translate(-50%,-50%) scale({0.7 + Math.abs(lean) * 0.3})">
        <Icon path={lean > 0 ? ICONS.yes : ICONS.close} />
        <strong>{lean > 0 ? 'Acertó' : 'Falló'}</strong>
      </div>
    {/if}
  </div>

  {#if aiming && view.usableJokers.includes(aiming) && jokers.includes(aiming)}
    <div class="aiming" {@attach rise}>
      <p>{TARGETED[aiming]}</p>
      <div class="tools">
        {#each targets as player (player.id)}
          <button class="pill" onclick={() => aim(player.id)}>{player.name}</button>
        {/each}
        <button class="pill" onclick={() => (aiming = null)}>Cancelar</button>
      </div>
    </div>
  {:else if view.phase === 'asking' && (jokers.length || robbers.length || view.host)}
    <div class="tools">
      {#if view.host}
        <button class={['pill', { talking }]} onclick={read}><Icon path={ICONS.sound} />Repetir</button>
      {/if}
      {#each jokers as joker (joker)}
        <button
          class="pill"
          disabled={!view.usableJokers.includes(joker)}
          onclick={() => (joker in TARGETED ? (aiming = joker) : act({ type: 'use_joker', joker }))}
        >
          <Icon path={JOKERS[joker].icon} />{JOKERS[joker].name}
        </button>
      {/each}
      {#each robbers as thief (thief)}
        <button class="pill rob" onclick={() => act({ type: 'steal', player: thief })}>
          <Icon path={JOKERS.steal.icon} />{name(thief)} roba
        </button>
      {/each}
    </div>
  {/if}

  {#if judging}
    <div class="judge" {@attach rise}>
      <button class="big" style:transform="scale({1 + Math.max(0, -lean) * 0.08})" onclick={() => judge(false)}>Falló</button>
      <button class="big solid" style:transform="scale({1 + Math.max(0, lean) * 0.08})" onclick={() => judge(true)}>Acertó</button>
    </div>
  {:else if view.phase === 'asking' && mayJudge}
    {#if q.thieves.length}
      <button class="big" onclick={() => judge(false)}>Falló, sin destaparla</button>
    {/if}
    <HoldButton label="Mantén para ver la respuesta" hint="Un poco más: mantén pulsado" onhold={() => act({ type: 'reveal' })} />
  {:else if view.phase === 'missed'}
    <button class="big solid" onclick={() => act({ type: 'continue' })} disabled={!view.host && !view.controls.length}>Seguir</button>
  {:else if view.phase !== 'steal_window'}
    <p class="wait">{view.controls.length ? 'Contesta en alto. Los demás deciden.' : 'Estás mirando la partida.'}</p>
  {/if}
</section>

<style>
  .card {
    z-index: 2;
    gap: 16px;
    background: linear-gradient(170deg, color-mix(in srgb, var(--c) 86%, #fff), var(--c) 45%) var(--c);
    color: var(--f);
    overflow: hidden auto;
    --on-solid: var(--c);
  }
  /* Yellow, green and orange on near-black would be hard to read. */
  .card:not(.light) {
    --on-solid: #fff;
  }
  .pulling {
    border-radius: 40px;
    overflow: hidden;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 10px;
    touch-action: none;
  }
  .top b {
    flex: 1;
    font-size: 17px;
    font-weight: 650;
    line-height: 1.2;
  }
  .round,
  .pill {
    background: color-mix(in srgb, var(--f) 16%, transparent);
  }
  .pill {
    min-height: 44px;
    border-radius: 22px;
    padding: 0 16px;
    font-size: 15px;
    font-weight: 600;
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .pill :global(svg) {
    width: 20px;
  }
  .pill[aria-pressed='true'],
  .still {
    background: var(--f);
    color: var(--on-solid);
  }
  .rob {
    background: #ff9bdc;
    color: #1e1438;
  }
  .pill:disabled {
    opacity: 0.45;
  }
  .more,
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .stakes {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 14px;
    font-size: 15px;
    font-weight: 600;
  }
  .stakes span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .stakes :global(svg) {
    width: 18px;
  }
  .aiming {
    display: grid;
    gap: 10px;
    font-weight: 600;
  }
  .mark {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
  }
  .mark div {
    position: absolute;
    right: -70px;
    top: 9%;
    width: 300px;
    opacity: 0.12;
    animation: drift 9s ease-in-out infinite alternate;
  }
  .mark :global(svg) {
    stroke-width: 1.2;
  }
  .middle {
    position: relative;
    flex: 1 0 auto;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 20px;
    padding-block: 8px;
    touch-action: pan-y;
  }
  .text {
    font-size: clamp(31px, 9vw, 42px);
    line-height: 1.1;
    font-weight: 700;
    letter-spacing: -0.03em;
    text-wrap: balance;
  }
  .small {
    font-size: 24px;
  }
  .text span {
    opacity: 0.32;
    transition: opacity 0.22s;
  }
  .text .lit {
    opacity: 1;
  }
  .options {
    display: grid;
    gap: 8px;
  }
  .options button {
    min-height: 52px;
    text-align: left;
    border-radius: 18px;
    padding: 12px 18px;
    font-size: 19px;
    font-weight: 600;
    line-height: 1.2;
    background: color-mix(in srgb, var(--f) 14%, transparent);
    transition: opacity 0.3s;
  }
  .options.done button:not(.right) {
    opacity: 0.45;
  }
  .options .right,
  .solid {
    background: var(--f);
    color: var(--on-solid);
  }
  .options .wrong {
    text-decoration: line-through;
  }
  .answer {
    border-top: 2px solid color-mix(in srgb, var(--f) 35%, transparent);
    padding-top: 16px;
  }
  .answer h2 {
    font-size: clamp(28px, 8vw, 36px);
    line-height: 1.1;
    letter-spacing: -0.025em;
  }
  .answer p {
    margin-top: 8px;
  }
  .answer .secret {
    margin: 0 0 6px;
    font-size: 15px;
    font-weight: 600;
  }
  .big:not(.solid) {
    background: color-mix(in srgb, var(--f) 18%, transparent);
  }
  .judge {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .judge .big {
    transition: transform 0.15s;
  }
  .thieves {
    display: grid;
    gap: 10px;
  }
  .thieves .big {
    min-height: 72px;
    font-size: 26px;
  }
  .clock {
    font-weight: 650;
    font-variant-numeric: tabular-nums;
  }
  .fuse {
    height: 8px;
    border-radius: 4px;
    overflow: hidden;
    background: color-mix(in srgb, var(--f) 20%, transparent);
  }
  .fuse i {
    display: block;
    height: 100%;
    background: var(--f);
    transform-origin: left;
    animation: burn linear both;
  }
  .stamp {
    position: absolute;
    left: 50%;
    top: 50%;
    display: grid;
    justify-items: center;
    gap: 2px;
    padding: 18px 34px 22px;
    border-radius: 36px;
    background: var(--f);
    color: var(--on-solid);
    pointer-events: none;
  }
  .stamp :global(svg) {
    width: 96px;
    stroke-width: 2.6;
  }
  .stamp strong {
    font-size: 34px;
    line-height: 1;
    letter-spacing: -0.03em;
  }
  .wait {
    min-height: 44px;
    text-align: center;
    font-weight: 600;
  }
  .talking :global(path) {
    animation: talk 0.7s ease-in-out infinite alternate;
  }
  @keyframes talk {
    from { opacity: 0.45; }
  }
  @keyframes drift {
    from { transform: rotate(-7deg); }
    to { transform: rotate(9deg) translateY(16px); }
  }
  @keyframes burn {
    to { transform: scaleX(0); }
  }
</style>
