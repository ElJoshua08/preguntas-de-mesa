<script lang="ts">
  import { DIFFICULTIES, ICONS } from '../lib/catalog'
  import type { RoomGame } from '../lib/game.svelte'
  import type { Difficulty, LobbyView } from '../lib/types'
  import Icon from '../ui/Icon.svelte'
  import Invite from '../ui/Invite.svelte'
  import SeatPicker from '../ui/SeatPicker.svelte'

  let { game, lobby, failure, onleave }: { game: RoomGame; lobby: LobbyView; failure: string; onleave: () => void } = $props()

  let name = $state('')
  let difficulty = $state<Difficulty>('medium')
  const whereIs = (id: number) => {
    const seat = lobby.seats.find((s) => s.player === id)
    if (!seat?.own_phone) return 'En este móvil'
    return seat.connected ? 'En su móvil' : 'Sin conexión'
  }
</script>

<section class="screen">
  <header>
    <h1>{lobby.host ? 'Sala' : '¿Quién eres?'} {#if lobby.host}<span>{game.code}</span>{/if}</h1>
    <button class="round" aria-label="Salir de la sala" onclick={onleave}><Icon path={ICONS.close} /></button>
  </header>

  <div class="scroll">
    {#if lobby.host}
      <Invite link={game.link} code={game.code} />
      <ul>
        {#each lobby.players as player (player.id)}
          <li>
            <b>{player.name}</b>
            <span>{whereIs(player.id)}</span>
          </li>
        {/each}
      </ul>
    {:else}
      <p>Elige tu nombre. Si compartís móvil, marcad a todos los que lo vais a usar.</p>
      <SeatPicker players={lobby.players} controls={lobby.controls} seats={lobby.seats} onclaim={(p) => game.claim(p)} />
      {#if lobby.players.length < 8}
        <form
          onsubmit={(e) => {
            e.preventDefault()
            if (!name.trim()) return
            game.addPlayer(name, difficulty)
            name = ''
          }}
        >
          <input bind:value={name} placeholder="No estoy: añadirme" aria-label="Tu nombre" maxlength="14" autocomplete="off" />
          <select bind:value={difficulty} aria-label="Tu dificultad">
            {#each Object.entries(DIFFICULTIES) as [id, label] (id)}<option value={id}>{label}</option>{/each}
          </select>
          <button class="round" aria-label="Añadirme"><Icon path={ICONS.plus} /></button>
        </form>
      {/if}
    {/if}
  </div>

  {#if !game.online}<p class="status" role="status">Reconectando…</p>
  {:else if failure}<p class="status" role="alert">{failure}</p>{/if}
  {#if lobby.host}
    <button class="big primary" disabled={lobby.players.length < 2 || !game.online} onclick={() => game.start()}>Empezar</button>
  {:else}
    <p class="status">{lobby.controls.length ? 'Listo. La partida empieza cuando quiera el anfitrión.' : 'Elige quién eres para jugar.'}</p>
  {/if}
</section>

<style>
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  h1 {
    font-size: 36px;
    line-height: 1.1;
    letter-spacing: -0.035em;
  }
  h1 span {
    letter-spacing: 0.04em;
  }
  .scroll {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 11px 4px;
    border-bottom: 1px solid var(--off);
  }
  li span {
    color: var(--soft);
  }
  form {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 8px 0 20px;
    min-height: 60px;
    border-radius: 22px;
    background: var(--fill);
  }
  form input {
    flex: 1;
    height: 52px;
    font-size: 17px;
    font-weight: 600;
  }
  form input::placeholder {
    color: var(--soft);
    opacity: 1;
  }
  form input:focus {
    outline: none;
  }
  form:focus-within {
    box-shadow: 0 0 0 2px var(--ink);
  }
  select {
    font: inherit;
    font-size: 15px;
    font-weight: 600;
    height: 44px;
    color: inherit;
    background: var(--fill);
    border: 0;
  }
  form .round {
    background: var(--bg);
  }
  .status {
    text-align: center;
    font-weight: 600;
  }
</style>
