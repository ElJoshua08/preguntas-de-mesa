import type { Category, Difficulty, Joker } from './types'

interface CategoryLook {
  id: Category
  name: string
  color: string
  ink: string
  icon: string
}

/** Softer than the colours of the categories, so nobody takes one for the other. */
const PLAYER_COLORS = ['#ff8a80', '#3fd6cc', '#b99aff', '#bfe64a', '#74ccff', '#ffba75', '#ff9bdc', '#7fe8b0']
/** By id, which is where they sat at the start, so moving someone does not repaint them. All of them take dark text. */
export const playerColor = (id: number): string => PLAYER_COLORS[id % PLAYER_COLORS.length]!

const WHITE = '#fff'
const DARK = '#17130a'

export const CATEGORIES: CategoryLook[] = [
  { id: 'geography', name: 'Geografía', color: '#0a6cf5', ink: WHITE, icon: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c5 5 5 13 0 18M12 3c-5 5-5 13 0 18"/>' },
  { id: 'entertainment', name: 'Entretenimiento', color: '#e8246f', ink: WHITE, icon: '<path d="M3.500 10h17v9.500h-17zM3.500 10l16-5 1 3.500-13 4M8 8.600l3 1.200M13 7l3 1.200"/>' },
  { id: 'history', name: 'Historia', color: '#ffc91f', ink: DARK, icon: '<path d="M3 9.500L12 4l9 5.500zM4 20h16M6 9.500V17M10 9.500V17M14 9.500V17M18 9.500V17M5 17h14"/>' },
  { id: 'arts', name: 'Arte y literatura', color: '#7838e8', ink: WHITE, icon: '<path d="M14 4l6 6-8 6-4-4zM8 12c-3 0-4 2-4 4.500 0 1.500-.5 2.500-1 3.500 5 .500 9-1 9-4"/>' },
  { id: 'science', name: 'Ciencia y naturaleza', color: '#2cc264', ink: DARK, icon: '<path d="M5 19C3 9 10 4 20 4c0 10-5 17-15 15zM5 19c3-5 6-7.500 10-10"/>' },
  { id: 'sports', name: 'Deportes y juegos', color: '#ff7d24', ink: DARK, icon: '<circle cx="12" cy="12" r="9"/><path d="M12 3v18M3 12h18M5.600 5.600c4 3.500 4 9.300 0 12.800M18.400 5.600c-4 3.500-4 9.300 0 12.800"/>' },
]

export const COLORS = CATEGORIES.map((c) => c.color)

export const look = (id: Category): CategoryLook => {
  const found = CATEGORIES.find((c) => c.id === id)
  if (!found) throw new Error(`unknown category ${id}`)
  return found
}

export const JOKERS: Record<Joker, { name: string; does: string; color: string; icon: string }> = {
  swap: { name: 'Cambiazo', does: 'Cambia la pregunta por otra del mismo color.', color: '#74ccff', icon: '<path d="M4 9h15l-4-4M20 15H5l4 4"/>' },
  three_options: { name: 'Tres opciones', does: 'La pregunta pasa a ser tipo test.', color: '#ffc91f', icon: '<path d="M9 6h11M9 12h11M9 18h11M4.500 6h.01M4.500 12h.01M4.500 18h.01"/>' },
  steal: { name: 'Robo', does: 'Le robas la pregunta a otro antes de ver la respuesta. Si aciertas, el quesito es tuyo. Después el turno sigue su orden.', color: '#ff9bdc', icon: '<path d="M7 11V6.500a1.500 1.500 0 013 0V10M10 10V4.500a1.500 1.500 0 013 0V10M13 10V5.500a1.500 1.500 0 013 0V12M16 9.500a1.500 1.500 0 013 0V14c0 4-2.500 7-6.500 7-3 0-4.500-1.500-6-4l-2-3.500c-.8-1.500 1-2.700 2-1.500L7 13.500"/>' },
  pass: { name: 'Marrón', does: 'Le pasas la pregunta a otro. Si falla, pierde un turno; si acierta, se lleva el premio.', color: '#bfe64a', icon: '<path d="M4 5h9a5 5 0 015 5v8M14 14l4 4 4-4"/>' },
  easier: { name: 'Enchufe', does: 'Cambia la pregunta por una fácil del mismo color.', color: '#3fd6cc', icon: '<path d="M9 3v5M15 3v5M6 8h12v3a6 6 0 01-12 0zM12 17v4"/>' },
  double_or_nothing: { name: 'Doble o nada', does: 'Si aciertas, ganas otro quesito más al azar. Si fallas, pierdes uno de los tuyos.', color: '#ffba75', icon: '<rect x="3" y="8" width="12" height="12" rx="3"/><path d="M8 4h10a3 3 0 013 3v9M7 12h.01M11 16h.01"/>' },
  extra_turn: { name: 'Repite', does: 'Si fallas, no pierdes el turno.', color: '#7fe8b0', icon: '<path d="M20 12a8 8 0 11-2.500-5.800M20 3v4.500h-4.500"/>' },
  skip_turn: { name: 'Siesta', does: 'Eliges a alguien y pierde su próximo turno.', color: '#b99aff', icon: '<path d="M4 11h8l-8 9h8M14 4h6l-6 7h6"/>' },
  pickpocket: { name: 'Carterista', does: 'Le quitas a otro un comodín al azar.', color: '#ff8a80', icon: '<path d="M4 8h13a3 3 0 013 3v6a3 3 0 01-3 3H7a3 3 0 01-3-3zM4 8l10-4v4M16 14h.01"/>' },
  shield: { name: 'Escudo', does: 'Se gasta solo para pararte un Marrón, una Siesta o un Carterista.', color: '#c9d4e8', icon: '<path d="M12 3l8 3v6c0 5-3.500 8-8 9.500C7.500 20 4 17 4 12V6z"/>' },
}

export const DIFFICULTIES: Record<Difficulty, string> = { easy: 'Fácil', medium: 'Media', hard: 'Difícil' }

export const ICONS = {
  close: '<path d="M6 6l12 12M18 6L6 18"/>',
  back: '<path d="M15 5l-7 7 7 7"/>',
  undo: '<path d="M8 5L4 9l4 4M4 9h10a6 6 0 010 12h-3"/>',
  menu: '<path d="M5 12h.01M12 12h.01M19 12h.01" stroke-width="3"/>',
  sound: '<path d="M4 9.500v5h3.500L12 18.500V5.500L7.500 9.500z"/><path d="M15.500 9a4 4 0 010 6M18 6.500a8 8 0 010 11"/>',
  muted: '<path d="M4 9.500v5h3.500L12 18.500V5.500L7.500 9.500z"/><path d="M16 9.500l5 5M21 9.500l-5 5"/>',
  yes: '<path d="M4.500 12.500l5 5L19.500 7"/>',
  handle: '<path d="M5 9h14M5 15h14"/>',
  up: '<path d="M6 14l6-6 6 6"/>',
  down: '<path d="M6 10l6 6 6-6"/>',
  star: '<path d="M12 3.500l2.600 5.400 5.900.800-4.300 4.100 1 5.900-5.200-2.800-5.200 2.800 1-5.900-4.300-4.100 5.900-.800z"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  trash: '<path d="M5 7h14M10 7V4.500h4V7M7 7l1 13h8l1-13"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.600 5.600L7 7M17 17l1.400 1.400M18.400 5.600L17 7M7 17l-1.400 1.400"/>',
  moon: '<path d="M20 14.500A8.500 8.500 0 019.500 4a8.500 8.500 0 1010.500 10.500z"/>',
  phone: '<rect x="7" y="3" width="10" height="18" rx="2.500"/><path d="M11 18h2"/>',
}

const FAILURES: Record<string, string> = {
  nothing_to_undo: 'No hay nada que deshacer.',
  joker_unavailable: 'Ese comodín no se puede usar ahora.',
  player_count: 'Hacen falta entre 2 y 8 jugadores.',
  names: 'Cada jugador necesita un nombre distinto.',
  no_questions: 'No quedan preguntas de ese color.',
  storage: 'No se ha podido guardar en el móvil.',
  not_allowed: 'Eso le toca a otro.',
  no_such_room: 'Esa sala no existe o ya se ha cerrado.',
  room_full: 'La sala está llena.',
  server_full: 'No caben más salas ahora mismo. Prueba dentro de un rato.',
  player_taken: 'Ese jugador ya está en otro móvil.',
  already_started: 'La partida ya ha empezado.',
  unreachable: 'No se puede conectar con la sala.',
}

export const explain = (code: string): string => FAILURES[code] ?? 'Ahora no se puede hacer eso.'
