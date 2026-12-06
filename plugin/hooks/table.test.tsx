import { expect, test } from 'claude-code/testing'

import { OPEN, PANE, READY, START, edits, task, texts, world } from './world'

const LIST = ['list', '--all']
const IN = 'table'

// 첫 줄(y=0)은 열의 이름이고 행은 y=1부터 한 줄씩 차지함. 손잡이 열은 x가 0~2인 칸.
const HANDLE = 1
const TITLE = 20
const rowY = (index: number): number => index + 1

const point = (type: 'down' | 'move' | 'up', x: number, y: number) =>
  ({ type, x, y, button: 'left' }) as const

test('화면 모듈: 열의 이름과 행을 그리고 상태 선택과 제목 버튼을 행마다 둠', READY, async ($, on) => {
  world(on, [
    task(5, 1, { due: '2026-12-01', overdue: true }),
    task(6, 2, { status: 'doing', title: '긴 제목 '.repeat(30) }),
  ])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  const heads = texts(
    (await ui.findAll({ type: 'Text', in: IN })).filter(
      one => one.props.bold === true && one.props.color === undefined,
    ),
  )
  expect(heads).toEqual(['번호', '상태', '할 일 2', '마감', '생성'])
  expect(texts(await ui.findAll({ type: 'Text', text: /^#\d+$/, in: IN }))).toEqual([
    '#5',
    '#6',
  ])
  expect(await ui.findAll({ type: 'Text', text: '12-05', in: IN })).toHaveLength(2)
  expect((await ui.find({ key: 'status-5', in: IN }))?.props.value).toBe('todo')
  expect((await ui.find({ key: 'status-6', in: IN }))?.props.value).toBe('doing')
  const titles = (await ui.findAll({ type: 'Text', in: IN })).filter(
    one => one.props.wrap === 'truncate-end',
  )
  expect(titles).toHaveLength(2)
  const due = await ui.find({ type: 'Text', text: '12-01', in: IN })
  expect(due?.props.color).toBe('red')
  // 끌 수 있는 행에는 손잡이를 보여 줌.
  expect(await ui.findAll({ type: 'Text', text: '⠿', in: IN })).toHaveLength(2)
  await ui.unmount()
})

test('화면 모듈: 상태를 고르면 그 값으로 바꾸고 같은 값이면 보내지 않음', READY, async ($, on) => {
  const seen = world(on, [task(5, 1), task(6, 2)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  seen.runs.length = 0
  await ui.select({ key: 'status-6', value: 'todo' })
  expect(seen.runs).toEqual([])

  await ui.select({ key: 'status-6', value: 'doing' })
  expect(seen.runs).toEqual([['edit', '6', '--status=doing'], LIST])
  expect(seen.prompts).toBe(0)
  await ui.unmount()
})

test('화면 모듈: 제목을 누르면 상세 보기를 엶', READY, async ($, on) => {
  const seen = world(on, [task(5, 1), task(6, 2)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  seen.runs.length = 0
  await ui.press({ key: 'open-6' })

  expect(seen.runs).toEqual([['show', '6']])
  expect(await ui.find({ key: 'back' })).toBeDefined()
  await ui.unmount()
})

test('드래그: 위로 끌어 놓으면 놓은 행의 순서를 지정함', READY, async ($, on) => {
  const seen = world(on, [task(5, 1), task(6, 2), task(7, 4), task(8, 5)])

  await $.command.run(OPEN)
  for (const surface of ['terminal', 'desktop'] as const) {
    const ui = await $.ui.mount({ ...PANE, surface })
    seen.runs.length = 0
    await ui.pointer(point('down', HANDLE, rowY(3)))
    await ui.pointer(point('move', HANDLE, rowY(2)))
    await ui.pointer(point('up', HANDLE, rowY(1)))

    expect(seen.runs).toEqual([['edit', '8', '--order=2'], LIST])
    await ui.unmount()
  }
  expect(seen.prompts).toBe(0)
})

test('드래그: 아래로 끌어 놓으면 놓은 행의 다음 순서를 지정함', READY, async ($, on) => {
  const seen = world(on, [task(5, 1), task(6, 2), task(7, 4), task(8, 5)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  seen.runs.length = 0
  await ui.pointer(point('down', HANDLE, rowY(0)))
  await ui.pointer(point('up', HANDLE, rowY(2)))

  expect(seen.runs).toEqual([['edit', '5', '--order=5'], LIST])
  await ui.unmount()
})

test('드래그: 같은 행이나 표의 바깥에 놓으면 아무것도 바꾸지 않음', READY, async ($, on) => {
  const seen = world(on, [task(5, 1), task(6, 2), task(7, 3)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  seen.runs.length = 0
  // 같은 행.
  await ui.pointer(point('down', HANDLE, rowY(1)))
  await ui.pointer(point('up', HANDLE, rowY(1)))
  // 열의 이름 줄.
  await ui.pointer(point('down', HANDLE, rowY(1)))
  await ui.pointer(point('up', HANDLE, 0))
  // 마지막 행의 아래.
  await ui.pointer(point('down', HANDLE, rowY(1)))
  await ui.pointer(point('up', HANDLE, rowY(3)))

  expect(seen.runs).toEqual([])
  // 끄는 표시도 남지 않음.
  expect(await ui.find({ type: 'Text', text: '▶', in: IN })).toBeUndefined()
  await ui.unmount()
})

test('드래그: 손잡이 열 밖에서 누르면 끌지 않음', READY, async ($, on) => {
  const seen = world(on, [task(5, 1), task(6, 2), task(7, 3)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  seen.runs.length = 0
  await ui.pointer(point('down', TITLE, rowY(2)))
  await ui.pointer(point('move', TITLE, rowY(1)))
  expect(await ui.find({ type: 'Text', text: '▶', in: IN })).toBeUndefined()
  await ui.pointer(point('up', TITLE, rowY(0)))

  expect(edits(seen)).toEqual([])
  await ui.unmount()
})

test('드래그: 끄는 동안 놓일 행을 표시하고 놓으면 표시를 지움', READY, async ($, on) => {
  world(on, [task(5, 1), task(6, 2), task(7, 3)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  await ui.pointer(point('down', HANDLE, rowY(2)))
  // 누른 직후에는 끄는 행만 강조함.
  expect(await ui.find({ type: 'Text', text: '▶', in: IN })).toBeUndefined()
  const held = await ui.find({ type: 'Text', text: '할 일 7', in: IN })
  expect(held?.props.inverse).toBe(true)

  await ui.pointer(point('move', HANDLE, rowY(0)))
  expect(await ui.findAll({ type: 'Text', text: '▶', in: IN })).toHaveLength(1)
  const target = (await ui.findAll({ type: 'Box', in: IN })).filter(
    box => box.props.backgroundColor === 'green',
  )
  expect(target).toHaveLength(1)

  await ui.pointer(point('up', HANDLE, rowY(0)))
  expect(await ui.find({ type: 'Text', text: '▶', in: IN })).toBeUndefined()
  await ui.unmount()
})

test('드래그: 끄는 동안 바깥에서 목록이 바뀌어도 행이 움직이지 않고 놓은 뒤에 반영함', READY, async ($, on) => {
  const seen = world(on, [task(5, 1), task(6, 2), task(7, 3)])
  const { clock } = seen

  await $.session.start(START)
  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  await ui.pointer(point('down', HANDLE, rowY(2)))
  // 끄는 도중에 터미널에서 9번을 맨 앞에 넣음.
  seen.tasks = [task(9, 1), task(5, 2), task(6, 3), task(7, 4)]
  await clock.advance(2_000)
  expect(texts(await ui.findAll({ type: 'Button', text: /^할 일 \d$/, in: IN }))).toEqual(['할 일 5', '할 일 6', '할 일 7'])

  seen.runs.length = 0
  await ui.pointer(point('up', HANDLE, rowY(0)))

  // 누를 때 보던 행(5번)의 지금 순서로 옮김.
  expect(seen.runs).toEqual([['edit', '7', '--order=2'], LIST])
  expect(texts(await ui.findAll({ type: 'Button', text: /^할 일 \d$/, in: IN }))).toEqual([
    '할 일 9',
    '할 일 5',
    '할 일 6',
    '할 일 7',
  ])
  await ui.unmount()
})

test('드래그: 번호가 중복된 행은 끌 수 없고 그 행에 놓을 수도 없음', READY, async ($, on) => {
  const seen = world(on, [
    task(5, 1),
    task(9, 2, { file: 'tasks/0009.md' }),
    task(9, 3, { file: 'tasks/copy.md' }),
    task(7, 4),
  ])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  expect(await ui.find({ key: 'status-9', in: IN })).toBeUndefined()
  expect(await ui.find({ key: 'open-9', in: IN })).toBeUndefined()
  expect(
    await ui.findAll({ type: 'Text', text: /\(번호 중복\)$/, in: IN }),
  ).toHaveLength(2)
  // 손잡이는 번호가 하나뿐인 두 행에만 있음.
  expect(await ui.findAll({ type: 'Text', text: '⠿', in: IN })).toHaveLength(2)

  seen.runs.length = 0
  await ui.pointer(point('down', HANDLE, rowY(1)))
  await ui.pointer(point('up', HANDLE, rowY(3)))
  await ui.pointer(point('down', HANDLE, rowY(3)))
  await ui.pointer(point('move', HANDLE, rowY(2)))
  expect(await ui.find({ type: 'Text', text: '▶', in: IN })).toBeUndefined()
  await ui.pointer(point('up', HANDLE, rowY(2)))
  expect(seen.runs).toEqual([])

  // 번호가 하나뿐인 행끼리는 옮길 수 있음.
  await ui.pointer(point('down', HANDLE, rowY(3)))
  await ui.pointer(point('up', HANDLE, rowY(0)))
  expect(seen.runs).toEqual([['edit', '7', '--order=1'], LIST])
  await ui.unmount()
})

test('드래그: 끝나지 않은 할 일이 하나뿐이면 손잡이를 보여 주지 않고 끌지 않음', READY, async ($, on) => {
  const seen = world(on, [task(5, 1)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  expect(await ui.find({ type: 'Text', text: '⠿', in: IN })).toBeUndefined()

  seen.runs.length = 0
  await ui.pointer(point('down', HANDLE, rowY(0)))
  const title = await ui.find({ type: 'Text', text: '할 일 5', in: IN })
  expect(title?.props.inverse).toBeFalsy()
  await ui.pointer(point('up', HANDLE, rowY(0)))

  expect(seen.runs).toEqual([])
  await ui.unmount()
})
