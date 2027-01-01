export type Category = 'geography' | 'entertainment' | 'history' | 'arts' | 'science' | 'sports'
export type Difficulty = 'easy' | 'medium' | 'hard'
export type Joker =
  | 'swap'
  | 'three_options'
  | 'steal'
  | 'pass'
  | 'easier'
  | 'double_or_nothing'
  | 'extra_turn'
  | 'skip_turn'
  | 'pickpocket'
  | 'shield'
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
  /** On a special square a hit also wins a joker. */
  special: boolean
  /** A joker already played that takes effect when the question ends. */
  boost: Joker | null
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
  | { type: 'pick_category'; category: Category; for_wedge: boolean; special: boolean }
  | { type: 'use_joker'; joker: Joker }
  | { type: 'use_joker_on'; joker: Joker; player: PlayerId }
  | { type: 'steal' | 'give_turn_to'; player: PlayerId }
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
  | { type: 'wedge_won' | 'wedge_lost'; player: PlayerId; category: Category }
  | { type: 'joker_won'; player: PlayerId; joker: Joker; reason: 'streak' | 'comeback' | 'special' }
  | { type: 'joker_used' | 'joker_blocked'; player: PlayerId; joker: Joker }
  | { type: 'joker_taken'; from: PlayerId; to: PlayerId; joker: Joker }
  | { type: 'question_passed'; from: PlayerId; to: PlayerId }
  | { type: 'steal_opened'; candidates: PlayerId[] }
  | { type: 'question_stolen'; by: PlayerId }
  | { type: 'will_skip_turn' | 'turn_kept' | 'extra_turn' | 'jokers_full' | 'turn_skipped' | 'turn_changed' | 'game_won'; player: PlayerId }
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
