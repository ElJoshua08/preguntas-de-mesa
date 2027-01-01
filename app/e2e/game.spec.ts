import { expect, test } from '@playwright/test'
import { createRoom, drag, guest, judge, openQuestions, pick, reveal, start, startHolding, turnOf } from './table'

const COLORS = ['geography', 'entertainment', 'history', 'arts', 'science', 'sports']

test.beforeEach(({ page }) => {
  page.on('pageerror', (error) => {
    throw error
  })
})

test('a whole game on one phone, from the first wedge to the victory', async ({ page }) => {
  await createRoom(page, ['Ana', 'Leo'])
  await start(page)
  for (const color of COLORS) {
    await pick(page, color)
    await expect(page.getByRole('button', { name: 'Por quesito' })).toHaveAttribute('aria-pressed', 'true')
    await reveal(page)
    await judge(page, true)
    await expect(page.locator(`.pips .on[data-pip="${color}"]`)).toBeVisible()
    await expect(turnOf(page)).toHaveAttribute('aria-label', 'Ana')
    await page.waitForTimeout(800)
  }
  await expect(page.getByRole('img', { name: '6 de 6 quesitos' })).toBeVisible()
  await page.getByRole('button', { name: 'Centro' }).click()
  await expect(page.getByText('Los demás eligen color para')).toBeVisible()
  await pick(page, 'arts')
  await expect(page.getByText('Pregunta final', { exact: true })).toBeVisible()
  await reveal(page)
  await judge(page, true)
  await expect(page.getByRole('heading', { name: '¡Gana Ana!' })).toBeVisible()

  await page.getByRole('button', { name: 'Deshacer la última jugada' }).last().click()
  await expect(page.locator('.answer')).toBeVisible()
  await judge(page, true)
  await page.getByRole('button', { name: 'Otra partida' }).click()
  await expect(page.getByRole('img', { name: '0 de 6 quesitos' })).toBeVisible()
})

test('a miss passes the turn, a hit keeps it, and undo brings the question back', async ({ page }) => {
  await createRoom(page, ['Ana', 'Leo'])
  await start(page)
  await pick(page, 'science')
  await reveal(page)
  await judge(page, false)
  await expect(turnOf(page)).toHaveAttribute('aria-label', 'Leo')
  await page.getByRole('button', { name: 'Deshacer la última jugada' }).click()
  await expect(page.locator('.answer')).toBeVisible()
  await judge(page, true)
  await expect(turnOf(page)).toHaveAttribute('aria-label', 'Ana')
  await expect(page.getByText('Quesito de ciencia y naturaleza para Ana. Ana sigue jugando.')).toBeVisible()
})

test('the card can be judged and put back with gestures', async ({ page }) => {
  await createRoom(page, ['Ana', 'Leo'])
  await start(page)
  await pick(page, 'history')
  await drag(page, page.locator('.card .text'), 0, 220)
  await page.mouse.up()
  await expect(page.locator('.card')).toHaveCount(0)

  await pick(page, 'history')
  await reveal(page)
  await page.waitForTimeout(500)
  await drag(page, page.locator('.answer'), -80, 0)
  await expect(page.locator('.stamp')).toContainText('Falló')
  await page.waitForTimeout(400)
  await page.mouse.up()
  await expect(page.locator('.stamp')).toHaveCount(0)
  await drag(page, page.locator('.answer'), 200, 0)
  await expect(page.locator('.stamp')).toContainText('Acertó')
  await page.mouse.up()
  await expect(page.locator('.card')).toHaveCount(0)
  await expect(page.locator('.pips .on')).toHaveCount(1)
  await expect(turnOf(page)).toHaveAttribute('aria-label', 'Ana')
})

test('holding a colour plays for a special square, which also gives a joker', async ({ page }) => {
  await createRoom(page, ['Ana', 'Leo'])
  await start(page)
  await expect(page.locator('.jokers span')).toHaveCount(2)
  await pick(page, 'history', true)
  await expect(page.locator('.stakes')).toContainText('gana un comodín')
  await reveal(page)
  await judge(page, true)
  await expect(page.locator('.jokers span')).toHaveCount(3)
  await expect(page.getByText(/Casilla especial: Ana gana/)).toBeVisible()
  await expect(turnOf(page)).toHaveAttribute('aria-label', 'Ana')
  await page.waitForTimeout(800)

  await pick(page, 'history')
  await expect(page.locator('.stakes')).toHaveCount(0)
  await reveal(page)
  await judge(page, true)
  await expect(page.locator('.pips .on')).toHaveCount(1)
  await expect(page.locator('.jokers span')).toHaveCount(3)
})

test('whoever holds a Robo can take the question and its wedge', async ({ page }) => {
  const thief = await startHolding(page, 'steal')
  const rival = thief === 'Nico' ? 'Marta' : 'Nico'
  await page.getByRole('button', { name: `Dar el turno a ${rival}` }).click()
  await expect(turnOf(page)).toHaveAttribute('aria-label', rival)
  await page.waitForTimeout(800)
  await pick(page, 'arts')
  await page.getByRole('button', { name: `${thief} roba` }).click()
  await expect(page.locator('.card .top')).toContainText(`${thief} la roba`)
  await expect(page.locator('.rob')).toHaveCount(0)
  await reveal(page)
  await judge(page, true)
  await expect(page.getByText(`Quesito de arte y literatura para ${thief}.`)).toBeVisible()
  await expect(turnOf(page)).toHaveAttribute('aria-label', rival === 'Nico' ? 'Ana' : 'Nico')
})

test('a joker against a rival asks who', async ({ page }) => {
  const name = await startHolding(page, 'skip_turn')
  await pick(page, 'arts')
  await page.getByRole('button', { name: 'Siesta' }).click()
  await expect(page.getByText('¿Quién pierde el turno?')).toBeVisible()
  await expect(page.locator('.aiming .pill')).toHaveCount(4)
  await expect(page.locator('.aiming').getByRole('button', { name })).toHaveCount(0)
  await page.locator('.aiming .pill').first().click()
  await expect(page.locator('.over')).toContainText(/perderá su próximo turno|El Escudo de/)
  await expect(page.locator('.card')).toBeVisible()
})

test('playing again keeps the turn', async ({ page }) => {
  const name = await startHolding(page, 'extra_turn')
  await pick(page, 'arts')
  await page.getByRole('button', { name: 'Repite', exact: true }).click()
  await expect(page.locator('.stakes')).toContainText('Repite')
  await reveal(page)
  await judge(page, false)
  await expect(page.getByText(`${name} repite turno.`)).toBeVisible()
  await expect(turnOf(page)).toHaveAttribute('aria-label', name)
  await pick(page, 'arts')
})

test('jokers: one per turn, options can be chosen', async ({ page }) => {
  await startHolding(page, 'three_options')
  await pick(page, 'arts')
  await page.getByRole('button', { name: 'Tres opciones' }).click()
  await expect(page.locator('.options button')).toHaveCount(3)
  await expect(page.locator('.tools .pill:enabled:not(.rob)')).toHaveText(['Repetir'])
  await page.waitForTimeout(900)
  await page.locator('.options button').first().click()
  await expect(page.locator('.options .right')).toHaveCount(1)
  await expect(page.locator('.answer')).toBeVisible()
})

test('swapping and discarding bring another question of the same colour', async ({ page }) => {
  await startHolding(page, 'swap')
  await pick(page, 'sports')
  const text = page.locator('.card .text')
  const first = await text.innerText()
  await page.getByRole('button', { name: 'Cambiazo' }).click()
  await expect(text).not.toHaveText(first)
  const second = await text.innerText()
  await page.waitForTimeout(900)
  await page.getByRole('button', { name: 'Más opciones' }).click()
  await page.getByRole('button', { name: 'Vaya mierda de pregunta' }).click()
  await expect(text).not.toHaveText(second)
  await page.waitForTimeout(900)
  await page.getByRole('button', { name: 'Más opciones' }).click()
  await page.getByRole('button', { name: 'Esto está mal' }).click()
  await expect(page.locator('.over')).toContainText('Marcada para revisarla')
})

test('the turn is given by tapping and by dragging', async ({ page }) => {
  await createRoom(page, ['Ana', 'Leo', 'Marta'])
  await start(page)
  await page.getByRole('button', { name: 'Dar el turno a Marta' }).click()
  await expect(turnOf(page)).toHaveAttribute('aria-label', 'Marta')
  await page.waitForTimeout(800)
  await drag(page, page.locator('.rail button').nth(2), -260, 0)
  await page.mouse.up()
  await expect(turnOf(page)).toHaveAttribute('aria-label', 'Ana')
})

test('the mark of the turn never leaves its bar', async ({ page }) => {
  await createRoom(page, ['Ana', 'Leo', 'Marta', 'Nico'])
  await start(page)
  for (const name of ['Nico', 'Ana']) {
    const outside = await page.evaluate(async (label) => {
      document.querySelector<HTMLElement>(`[aria-label="${label}"]`)!.click()
      const thumb = document.querySelector<HTMLElement>('.rail .thumb')!
      const rail = document.querySelector('.rail')!.getBoundingClientRect()
      const frame = () => new Promise(requestAnimationFrame)
      let slide: Animation | undefined
      for (let i = 0; i < 100 && !slide; i++) {
        await frame()
        slide = thumb.getAnimations().find((a) => (a as CSSTransition).transitionProperty === 'transform')
      }
      if (!slide) return null
      slide.pause()
      let worst = -Infinity
      for (let at = 0; at <= Number(slide.effect!.getComputedTiming().endTime); at += 15) {
        slide.currentTime = at
        const box = thumb.getBoundingClientRect()
        worst = Math.max(worst, rail.left - box.left, box.right - rail.right)
      }
      slide.finish()
      return worst
    }, `Dar el turno a ${name}`)
    expect(outside).not.toBeNull()
    expect(outside).toBeLessThan(0)
    await expect(turnOf(page)).toHaveAttribute('aria-label', name)
    await page.waitForTimeout(900)
  }
})

test('holding a name and dragging it changes who comes next', async ({ page }) => {
  await createRoom(page, ['Ana', 'Leo', 'Marta'])
  await start(page)
  const names = page.locator('.rail button span')
  const marta = (await names.nth(2).boundingBox())!
  await page.mouse.move(marta.x + marta.width / 2, marta.y + 10)
  await page.mouse.down()
  await page.waitForTimeout(500)
  await expect(page.locator('.lifted')).toHaveText('Marta')
  const leo = (await names.nth(1).boundingBox())!
  await page.mouse.move(leo.x + leo.width / 2, leo.y + 10, { steps: 6 })
  await page.mouse.up()
  await expect(names).toHaveText(['Ana', 'Marta', 'Leo'])
  await page.waitForTimeout(1700)
  await expect(names).toHaveText(['Ana', 'Marta', 'Leo'])
  await expect(turnOf(page)).toHaveAttribute('aria-label', 'Ana')

  await pick(page, 'arts')
  await reveal(page)
  await judge(page, false)
  await expect(turnOf(page)).toHaveAttribute('aria-label', 'Marta')
})

test('players can be reordered, and repeated names are explained', async ({ page }) => {
  await openQuestions(page)
  const inputs = page.getByRole('textbox', { name: /Nombre del jugador/ })
  await inputs.nth(0).fill('Ana')
  await inputs.nth(1).fill('Leo')
  await drag(page, page.getByRole('button', { name: /Mover o quitar a Ana/ }), 0, 75)
  await page.mouse.up()
  await expect(inputs.nth(0)).toHaveValue('Leo')
  await expect(inputs.nth(1)).toHaveValue('Ana')
  await inputs.nth(2).fill('ana')
  await page.getByRole('button', { name: 'Crear la sala' }).click()
  await expect(page.getByRole('alert')).toContainText('nombre distinto')
})

test('a guest plays from another phone without ever receiving their own answer', async ({ page, browser }) => {
  // Dealt a Robo, the host would not be told the answer either.
  const code = await createRoom(page, ['Ana', 'Leo'], false)
  const ana = await guest(browser, code)
  const received: string[] = []
  ana.on('websocket', (socket) => socket.on('framereceived', (f) => received.push(String(f.payload))))
  await ana.reload()
  await ana.getByRole('button', { name: 'Ana' }).click()
  await expect(page.getByText('En su móvil')).toBeVisible()
  await start(page)

  await expect(page.locator('[data-tile]').first()).toBeEnabled()
  await pick(ana, 'geography')
  await expect(ana.getByText('Los demás deciden')).toBeVisible()
  await expect(ana.locator('.answer')).toHaveCount(0)
  await expect(page.locator('.answer')).toBeVisible()
  const answer = await page.locator('.answer h2').getAttribute('aria-label')
  expect(received.filter((f) => f.includes('"phase":"asking"')).every((f) => f.includes('"answer":null'))).toBe(true)
  await page.waitForTimeout(600)
  await judge(page, true)
  await expect(ana.locator('.card')).toHaveCount(0)
  await expect(turnOf(page)).toHaveAttribute('aria-label', 'Ana')
  await expect(ana.getByRole('img', { name: '1 de 6 quesitos' })).toBeVisible()
  expect(answer).toBeTruthy()

  await ana.reload()
  await expect(ana.getByRole('img', { name: '1 de 6 quesitos' })).toBeVisible()

  const late = await guest(browser, code)
  await expect(late.getByText('¿Quién eres?')).toBeVisible()
  await late.getByRole('button', { name: 'Leo', exact: true }).click()
  await expect(late.getByText('Elige Ana, en su móvil.')).toBeVisible()
})

test('a room that does not exist is explained', async ({ page }) => {
  await page.goto('/j/BBBBBB')
  await expect(page.getByRole('alert')).toContainText('Esa sala no existe')
})
