export type Category = 'geography' | 'entertainment' | 'history' | 'arts' | 'science' | 'sports'
export type Difficulty = 'easy' | 'medium' | 'hard'
export type Joker = 'swap' | 'three_options' | 'steal' | 'pass'
export type Role = 'turn' | 'thief' | 'passed'
export type Phase = 'choosing' | 'asking' | 'revealed' | 'steal_window' | 'missed' | 'finished'
export type PlayerId = number

export interface NewPlayer {
  name: string
  difficulty: Difficulty
}

export interface Setup {
  players: NewPlayer[]
  jokers: boolean
}

export interface PlayerView {
  id: PlayerId
  name: string
  difficulty: Difficulty
  wedges: Category[]
  jokers: Joker[]
  hitStreak: number
  skipsNextTurn: boolean
}

export interface AnswerView {
  text: string
  note: string
  correctOption: number | null
}

export interface QuestionView {
  id: string
  category: Category
  text: string
  forWedge: boolean
  wedgeAvailable: boolean
  answerer: PlayerId
  role: Role
  options: string[] | null
  chosen: number | null
  /** Null while this device must not know it. */
  answer: AnswerView | null
  thieves: PlayerId[]
}

export interface GameView {
  players: PlayerView[]
  turn: PlayerId
  phase: Phase
  finalQuestion: boolean
  winner: PlayerId | null
  question: QuestionView | null
  jokersEnabled: boolean
  usableJokers: Joker[]
  canUndo: boolean
  controls: PlayerId[]
  host: boolean
}

export type Action =
  | { type: 'pick_category'; category: Category; for_wedge: boolean }
  | { type: 'use_joker'; joker: Joker }
  | { type: 'pass_to' | 'steal' | 'give_turn_to'; player: PlayerId }
  | { type: 'move_player'; player: PlayerId; to: number }
  | { type: 'choose_option'; index: number }
  | { type: 'judge'; correct: boolean }
  | {
      type:
        | 'toggle_wedge'
        | 'enter_center'
        | 'cancel_question'
        | 'reveal'
        | 'close_steal'
        | 'continue'
        | 'discard_question'
        | 'undo'
    }

export type GameEvent =
  | { type: 'question_opened'; category: Category }
  | { type: 'judged'; player: PlayerId; correct: boolean }
  | { type: 'wedge_won'; player: PlayerId; category: Category }
  | { type: 'joker_won'; player: PlayerId; joker: Joker; comeback: boolean }
  | { type: 'joker_used'; player: PlayerId; joker: Joker }
  | { type: 'question_passed'; from: PlayerId; to: PlayerId }
  | { type: 'steal_opened'; candidates: PlayerId[] }
  | { type: 'question_stolen'; by: PlayerId }
  | { type: 'will_skip_turn' | 'turn_skipped' | 'turn_changed' | 'game_won'; player: PlayerId }
  | { type: 'final_question'; active: boolean }
  | {
      type:
        | 'question_replaced'
        | 'question_closed'
        | 'options_shown'
        | 'answer_revealed'
        | 'steal_closed'
        | 'center_is_free'
        | 'undone'
    }

export interface Seat {
  player: PlayerId
  own_phone: boolean
  connected: boolean
}

export interface LobbyView {
  players: (NewPlayer & { id: PlayerId })[]
  jokers: boolean
  controls: PlayerId[]
  host: boolean
  seats: Seat[]
}
