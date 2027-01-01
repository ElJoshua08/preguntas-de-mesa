import { type Page, expect, test } from '@playwright/test'
import { createRoom, start, turnOf } from './table'

const action = (page: Page) => page.locator('.big.primary')
const letter = (page: Page) => page.locator('.sign .big')

async function openStop(page: Page): Promise<void> {
  await page.goto('/')
  await page.getByRole('button', { name: /^Stop/ }).click()
}

test.beforeEach(({ page }) => {
  page.on('pageerror', (error) => {
    throw error
  })
})

test('a letter comes out, is spent, and is remembered', async ({ page }) => {
  await openStop(page)
  await expect(page.getByRole('button', { name: 'Letras 22' })).toBeVisible()
  await action(page).click()
  await expect(action(page)).toBeDisabled()
  await expect(letter(page)).toBeVisible()
  const first = await letter(page).textContent()
  await expect(page.getByText(`¡Con la ${first}!`)).toBeVisible()
  await expect(page.getByRole('button', { name: 'Letras 21' })).toBeVisible()

  await openStop(page)
  await expect(letter(page)).toHaveText(first!)
  await page.getByRole('button', { name: 'Letras 21' }).click()
  await expect(page.locator('.letters [aria-pressed="false"]')).toHaveCount(6)
  await expect(page.locator('.letters [aria-pressed="false"]', { hasText: first! })).toHaveCount(1)
})

test('no letter is repeated until they run out', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await openStop(page)
  const seen = new Set<string>()
  for (let i = 1; i <= 22; i++) {
    await action(page).click()
    await expect(page.getByRole('button', { name: `Letras ${22 - i}` })).toBeVisible()
    seen.add((await letter(page).textContent())!)
  }
  expect(seen.size).toBe(22)
  expect(['Ñ', 'K', 'W', 'X', 'Y'].some((l) => seen.has(l))).toBe(false)
  await action(page).click()
  await expect(page.getByRole('button', { name: 'Letras 22' })).toBeVisible()
})

test('the clock runs out, or someone calls it', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.clock.install()
  await openStop(page)
  await page.getByRole('button', { name: '60 s' }).click()
  await action(page).click()
  await page.clock.runFor(1000)
  await expect(page.getByRole('timer')).toHaveText(/^5\d s$/)
  await page.clock.runFor(52_000)
  await expect(page.locator('.sign.nervous')).toBeVisible()
  await page.clock.runFor(9000)
  await expect(page.getByText('¡Stop! Bolis arriba')).toBeVisible()
  await expect(action(page)).toHaveText('Otra letra')

  await action(page).click()
  await page.clock.runFor(2000)
  await expect(action(page)).toHaveText('¡Stop!')
  await action(page).click()
  await expect(page.getByText('¡Stop! Bolis arriba')).toBeVisible()
})

test('categories are chosen, drawn and put back', async ({ page }) => {
  await openStop(page)
  await expect(page.locator('.topics span')).toHaveCount(7)
  await page.getByRole('button', { name: 'Cambiar las categorías' }).click()
  await page.getByRole('button', { name: 'Videojuego' }).click()
  await expect(page.getByText('Jugáis con 8.')).toBeVisible()
  await page.getByRole('button', { name: 'Sortear 7' }).click()
  await expect(page.locator('.chips [aria-pressed="true"]')).toHaveCount(7)
  await page.getByRole('button', { name: 'Las clásicas' }).click()
  await expect(page.locator('.topics span').first()).toHaveText('Nombre')
})

test('a game of questions waits while another game is open', async ({ page }) => {
  await createRoom(page, ['Ana', 'Leo'])
  await start(page)
  await page.getByRole('button', { name: 'Dar el turno a Leo' }).click()
  await expect(turnOf(page)).toHaveAttribute('aria-label', 'Leo')
  await page.getByRole('button', { name: 'Menú de la partida' }).click()
  await page.getByRole('button', { name: 'Volver a los juegos' }).click()
  await expect(page.getByText('Partida a medias: le toca a Leo')).toBeVisible()
  await page.getByRole('button', { name: /^Stop/ }).click()
  await page.getByRole('button', { name: 'Volver a los juegos' }).click()
  await page.getByRole('button', { name: /^Trivial/ }).click()
  await expect(turnOf(page)).toHaveAttribute('aria-label', 'Leo')
})
