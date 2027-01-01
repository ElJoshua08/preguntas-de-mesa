import { type Browser, type Locator, type Page, expect } from '@playwright/test'

/** From the list of games to the players of the trivia one. */
export async function openQuestions(page: Page): Promise<void> {
  await page.goto('/')
  await page.getByRole('button', { name: /^Trivial/ }).click()
  // Nobody drags while the screen is still growing out of its card.
  await page.waitForFunction(() => document.getAnimations().every((a) => a.playState !== 'running'))
}

export async function createRoom(page: Page, names: string[], jokers = true): Promise<string> {
  await openQuestions(page)
  const inputs = page.getByRole('textbox', { name: /Nombre del jugador/ })
  while ((await inputs.count()) > names.length) {
    await page.getByRole('button', { name: /Mover o quitar/ }).last().click()
    await page.getByRole('button', { name: 'Quitar', exact: true }).click()
  }
  for (const [i, name] of names.entries()) await inputs.nth(i).fill(name)
  if (!jokers) await page.getByRole('switch', { name: /Comodines/ }).click()
  await page.getByRole('button', { name: 'Crear la sala' }).click()
  await expect(page.getByRole('img', { name: /Código QR/ })).toBeVisible()
  return (await page.locator('h1 span').innerText()).trim()
}

export async function start(page: Page): Promise<void> {
  await page.getByRole('button', { name: 'Empezar' }).click()
  await expect(page.locator('[data-tile]').first()).toBeEnabled()
  await page.waitForTimeout(1000)
}

export async function guest(browser: Browser, code: string): Promise<Page> {
  const context = await browser.newContext()
  const page = await context.newPage()
  await page.goto(`/j/${code}`)
  return page
}

export const turnOf = (page: Page): Locator => page.locator('header h1')

async function press(page: Page, target: Locator, ms: number): Promise<void> {
  const box = (await target.boundingBox())!
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
  await page.mouse.down()
  await page.waitForTimeout(ms)
  await page.mouse.up()
}

/** Starts a game and gives the turn to someone who was dealt all these jokers. */
export async function startHolding(page: Page, ...jokers: string[]): Promise<string> {
  type Dealt = { name: string; jokers: string[] }
  let players: Dealt[] = []
  page.on('websocket', (socket) =>
    socket.on('framereceived', ({ payload }) => {
      const found = /"players":(\[.*?\]),"turn"/.exec(String(payload))
      if (found) players = JSON.parse(found[1]!) as Dealt[]
    }),
  )
  for (let attempt = 0; attempt < 30; attempt++) {
    // The phone would otherwise go back to the room it already hosts.
    if (attempt > 0) await page.evaluate(() => (localStorage.clear(), sessionStorage.clear()))
    players = []
    await createRoom(page, ['Ana', 'Leo', 'Marta', 'Nico'])
    await page.getByRole('button', { name: 'Empezar' }).click()
    await expect.poll(() => players.length).toBeGreaterThan(0)
    const holder = players.findIndex((p) => jokers.every((j) => p.jokers.includes(j)))
    if (holder < 0) continue
    await expect(page.locator('[data-tile]').first()).toBeEnabled()
    await page.waitForTimeout(1000)
    const { name } = players[holder]!
    if (holder > 0) await page.getByRole('button', { name: `Dar el turno a ${name}` }).click()
    await expect(turnOf(page)).toHaveAttribute('aria-label', name)
    await page.waitForTimeout(800)
    return name
  }
  throw new Error(`nobody was dealt ${jokers.join(' and ')}`)
}

export async function pick(page: Page, category: string, special = false): Promise<void> {
  await expect(page.locator(`[data-tile="${category}"]`)).toBeEnabled()
  await press(page, page.locator(`[data-tile="${category}"]`), special ? 600 : 40)
  await expect(page.locator('.card')).toBeVisible()
  await page.waitForTimeout(700)
}

export async function reveal(page: Page): Promise<void> {
  await press(page, page.getByRole('button', { name: /Mantén para ver/ }), 700)
  await expect(page.locator('.answer')).toBeVisible()
}

export async function judge(page: Page, correct: boolean): Promise<void> {
  await page.getByRole('button', { name: correct ? 'Acertó' : 'Falló', exact: true }).click()
  await expect(page.locator('.card')).toHaveCount(0)
}

export async function drag(page: Page, from: Locator, dx: number, dy: number): Promise<void> {
  const box = (await from.boundingBox())!
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2]
  await page.mouse.move(x, y)
  await page.mouse.down()
  for (let i = 1; i <= 10; i++) await page.mouse.move(x + (dx * i) / 10, y + (dy * i) / 10)
}
