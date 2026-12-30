import { invoke } from '@tauri-apps/api/core'
import { native } from './device'
import type { Action, Difficulty, GameEvent, GameView, LobbyView, PlayerId, Seat, Setup } from './types'

const STEAL_MS = 5000

/** What the screens need from a game, whether it is in this phone or in a room. */
export abstract class Game {
  view = $state.raw<GameView | null>(null)
  seats = $state.raw<Seat[]>([])
  /** When the steal window closes, in the clock of `performance.now()`. */
  stealUntil = $state(0)

  /** Called for every change, in order. The board decides when each one is shown. */
  onupdate: (view: GameView, events: GameEvent[]) => void = () => {}
  onfailure: (code: string) => void = () => {}

  abstract act(action: Action): Promise<void>
  abstract report(): Promise<void>
  abstract rematch(): Promise<void>
  abstract leave(): Promise<void>

  protected receive(view: GameView, events: GameEvent[]): void {
    this.view = view
    this.onupdate(view, events)
  }
}

const codeOf = (error: unknown): string => (typeof error === 'string' ? error : 'not_now')

interface Update {
  view: GameView
  events: GameEvent[]
}

export class LocalGame extends Game {
  private timer: ReturnType<typeof setTimeout> | undefined

  private constructor(view: GameView) {
    super()
    this.view = view
    this.watchSteal(view)
  }

  static async resume(): Promise<LocalGame | null> {
    if (!native) return null
    const view = await invoke<GameView | null>('resume_game').catch(() => null)
    return view && new LocalGame(view)
  }

  static async start(setup: Setup): Promise<LocalGame> {
    try {
      return new LocalGame(await invoke<GameView>('new_game', { setup }))
    } catch (error) {
      throw new Error(codeOf(error))
    }
  }

  async act(action: Action): Promise<void> {
    try {
      const { view, events } = await invoke<Update>('act', { action })
      this.watchSteal(view)
      this.receive(view, events)
    } catch (error) {
      this.onfailure(codeOf(error))
    }
  }

  async report(): Promise<void> {
    await invoke('report_question').catch((e) => this.onfailure(codeOf(e)))
  }

  async rematch(): Promise<void> {
    const setup = this.view && {
      players: this.view.players.map(({ name, difficulty }) => ({ name, difficulty })),
      jokers: this.view.jokersEnabled,
    }
    try {
      this.receive(await invoke<GameView>('new_game', { setup }), [])
    } catch (error) {
      this.onfailure(codeOf(error))
    }
  }

  async leave(): Promise<void> {
    clearTimeout(this.timer)
    await invoke('leave_game').catch(() => {})
  }

  private watchSteal(view: GameView): void {
    clearTimeout(this.timer)
    if (view.phase !== 'steal_window') return
    this.stealUntil = performance.now() + STEAL_MS
    this.timer = setTimeout(() => void this.act({ type: 'close_steal' }), STEAL_MS)
  }
}

type ServerMessage =
  | { type: 'welcome'; code: string; token: string; host: boolean }
  | { type: 'lobby'; lobby: LobbyView }
  | { type: 'game'; view: GameView; events: GameEvent[]; steal_ms: number | null; seats: Seat[] }
  | { type: 'question_used' | 'question_banned'; id: string }
  | { type: 'error'; code: string }
  | { type: 'pong' }

type ClientMessage =
  | { type: 'create'; setup: Setup; used: string[]; banned: string[] }
  | { type: 'join'; code: string; token: string | null }
  | { type: 'add_player'; name: string; difficulty: Difficulty }
  | { type: 'remove_player'; player: PlayerId }
  | { type: 'claim'; players: PlayerId[] }
  | { type: 'act'; action: Action }
  | { type: 'start' | 'report' | 'ping' }

interface SavedRoom {
  server: string
  code: string
  token: string
}

const ROOM_KEY = 'room'
const PING_MS = 15_000
const PONG_MS = 8_000
const FIRST_ANSWER_MS = 8_000

export const pageServer = (): string => location.origin

function socketUrl(server: string): string {
  const url = new URL('/ws', /^[a-z]+:\/\//i.test(server) ? server : `https://${server}`)
  url.protocol = url.protocol === 'http:' || url.protocol === 'ws:' ? 'ws:' : 'wss:'
  return url.href
}

/** A game in a room on the server. It reconnects by itself for as long as it is open. */
export class RoomGame extends Game {
  lobby = $state.raw<LobbyView | null>(null)
  online = $state(false)
  code = $state('')
  /** Set when the room is over for good. */
  gone = $state(false)

  private socket: WebSocket | null = null
  private token: string | null = null
  private retries = 0
  private retry: ReturnType<typeof setTimeout> | undefined
  private pinger: ReturnType<typeof setInterval> | undefined
  private pongDue: ReturnType<typeof setTimeout> | undefined
  private closed = false
  private settle: { done: () => void; fail: (error: Error) => void } | null = null

  private constructor(readonly server: string) {
    super()
    document.addEventListener('visibilitychange', this.wake)
    window.addEventListener('online', this.wake)
  }

  get link(): string {
    const base = /^[a-z]+:\/\//i.test(this.server) ? this.server : `https://${this.server}`
    return new URL(`/j/${this.code}`, base).href
  }

  static async create(server: string, setup: Setup): Promise<RoomGame> {
    const memory = native
      ? await invoke<{ used: string[]; banned: string[] }>('question_memory').catch(() => null)
      : null
    const game = new RoomGame(server)
    await game.open({ type: 'create', setup, used: memory?.used ?? [], banned: memory?.banned ?? [] })
    return game
  }

  static async join(server: string, code: string): Promise<RoomGame> {
    const saved = RoomGame.saved()
    const game = new RoomGame(server)
    game.code = code.toUpperCase()
    game.token = saved && saved.code === game.code && saved.server === server ? saved.token : null
    await game.open({ type: 'join', code: game.code, token: game.token })
    return game
  }

  /** The room this device was in, if it is still there. */
  static async resume(): Promise<RoomGame | null> {
    const saved = RoomGame.saved()
    if (!saved) return null
    try {
      return await RoomGame.join(saved.server, saved.code)
    } catch (error) {
      if (error instanceof Error && error.message === 'no_such_room') RoomGame.forget()
      return null
    }
  }

  private static saved(): SavedRoom | null {
    try {
      return JSON.parse(localStorage.getItem(ROOM_KEY) ?? 'null') as SavedRoom | null
    } catch {
      return null
    }
  }

  private static forget(): void {
    localStorage.removeItem(ROOM_KEY)
  }

  private async open(hello: ClientMessage): Promise<void> {
    try {
      await new Promise<void>((done, fail) => {
        this.settle = { done, fail }
        setTimeout(() => fail(new Error('unreachable')), FIRST_ANSWER_MS)
        this.connect(hello)
      })
    } catch (error) {
      this.close()
      throw error
    } finally {
      this.settle = null
    }
  }

  private connect(hello: ClientMessage): void {
    let socket: WebSocket
    try {
      socket = new WebSocket(socketUrl(this.server))
    } catch {
      this.settle?.fail(new Error('unreachable'))
      return
    }
    this.socket = socket
    socket.onopen = () => socket.send(JSON.stringify(hello))
    socket.onmessage = (e) => {
      if (this.socket === socket) this.handle(JSON.parse(e.data as string) as ServerMessage)
    }
    socket.onclose = () => {
      if (this.socket === socket) this.lost()
    }
  }

  private lost(): void {
    this.socket = null
    this.online = false
    clearInterval(this.pinger)
    clearTimeout(this.pongDue)
    if (this.settle) return this.settle.fail(new Error('unreachable'))
    if (this.closed) return
    clearTimeout(this.retry)
    this.retry = setTimeout(this.reconnect, Math.min(8000, 400 * 2 ** this.retries++))
  }

  private reconnect = (): void => {
    if (this.closed || this.socket || !this.token) return
    clearTimeout(this.retry)
    this.connect({ type: 'join', code: this.code, token: this.token })
  }

  // Phones freeze sockets while locked without closing them, so on waking up it asks.
  private wake = (): void => {
    if (document.hidden) return
    this.retries = 0
    if (this.socket) this.ping()
    else this.reconnect()
  }

  private ping = (): void => {
    if (!this.socket || this.socket.readyState !== WebSocket.OPEN) return
    this.send({ type: 'ping' })
    clearTimeout(this.pongDue)
    const asked = this.socket
    this.pongDue = setTimeout(() => {
      if (this.socket !== asked) return
      asked.close()
      this.lost()
    }, PONG_MS)
  }

  private handle(message: ServerMessage): void {
    switch (message.type) {
      case 'welcome':
        this.code = message.code
        this.token = message.token
        this.online = true
        this.retries = 0
        clearInterval(this.pinger)
        this.pinger = setInterval(this.ping, PING_MS)
        try {
          const saved: SavedRoom = { server: this.server, code: message.code, token: message.token }
          localStorage.setItem(ROOM_KEY, JSON.stringify(saved))
        } catch {
          // Private browsing: the game works, but it cannot be resumed after closing the page.
        }
        break
      case 'lobby':
        this.lobby = message.lobby
        this.seats = message.lobby.seats
        this.settle?.done()
        break
      case 'game':
        this.lobby = null
        this.seats = message.seats
        this.stealUntil = message.steal_ms === null ? 0 : performance.now() + message.steal_ms
        this.receive(message.view, message.events)
        this.settle?.done()
        break
      case 'question_used':
        if (native) void invoke('remember_used', { id: message.id }).catch(() => {})
        break
      case 'question_banned':
        if (native) void invoke('remember_banned', { id: message.id }).catch(() => {})
        break
      case 'error':
        if (this.settle) this.settle.fail(new Error(message.code))
        else if (message.code === 'no_such_room') {
          this.gone = true
          this.close()
          RoomGame.forget()
        } else this.onfailure(message.code)
        break
      case 'pong':
        clearTimeout(this.pongDue)
        break
    }
  }

  private send(message: ClientMessage): void {
    if (this.socket?.readyState === WebSocket.OPEN) this.socket.send(JSON.stringify(message))
    else this.onfailure('unreachable')
  }

  private close(): void {
    this.closed = true
    clearTimeout(this.retry)
    clearInterval(this.pinger)
    clearTimeout(this.pongDue)
    document.removeEventListener('visibilitychange', this.wake)
    window.removeEventListener('online', this.wake)
    const socket = this.socket
    this.socket = null
    this.online = false
    socket?.close()
  }

  async act(action: Action): Promise<void> {
    this.send({ type: 'act', action })
  }

  async report(): Promise<void> {
    this.send({ type: 'report' })
  }

  async rematch(): Promise<void> {
    this.send({ type: 'start' })
  }

  async leave(): Promise<void> {
    this.close()
    RoomGame.forget()
  }

  start(): void {
    this.send({ type: 'start' })
  }

  claim(players: PlayerId[]): void {
    this.send({ type: 'claim', players })
  }

  addPlayer(name: string, difficulty: Difficulty): void {
    this.send({ type: 'add_player', name, difficulty })
  }

  removePlayer(player: PlayerId): void {
    this.send({ type: 'remove_player', player })
  }
}
