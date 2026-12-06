import type { JsonValue } from 'claude-code'
import { expect, test } from 'claude-code/testing'

import {
  NOW,
  OPEN,
  PANE,
  PLAIN,
  READY,
  START,
  edits,
  task,
  texts,
  world,
} from './world'

const HOUR = 60 * 60 * 1000
const LIST = ['list', '--all']

const at = (ms: number): string => new Date(ms).toISOString()

/** `agoMs` 전에 완료한 할 일. */
const done = (id: number, agoMs: number, more: Record<string, unknown> = {}) =>
  task(id, 0, {
    status: 'done',
    order: null,
    completed: at(NOW - agoMs),
    updated: at(NOW - agoMs),
    ...more,
  })

/** `agoMs` 전에 취소한 할 일. 취소에는 완료 시각이 없음. */
const cancelled = (id: number, agoMs: number) =>
  task(id, 0, { status: 'cancelled', order: null, updated: at(NOW - agoMs) })

// ---------------------------------------------------------------------------
// 표 (User Story 1)
// ---------------------------------------------------------------------------

test('/tooktak이 패널을 열고 표의 행을 명령이 돌려준 순서대로 보여 줌', READY, async ($, on) => {
  const seen = world(on, [task(3, 1), task(1, 2), task(2, 3)])

  await $.session.start(START)
  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)

  // 패널을 여는 데 드는 명령은 list --all 한 번뿐임.
  expect(seen.runs).toEqual([LIST])
  const rows = await ui.findAll({ type: 'Button', text: /^할 일 \d+$/ })
  expect(texts(rows)).toEqual(['할 일 3', '할 일 1', '할 일 2'])
  await ui.unmount()
})

test('표: 열의 이름을 맨 위에 보여 주고 상태와 마감 칸의 너비가 행마다 같음', READY, async ($, on) => {
  world(on, [
    task(1, 1, { title: '한글 제목' }),
    task(2, 2, { title: 'English title', due: '2026-12-20' }),
    task(3, 3, { title: '아주 긴 제목 '.repeat(20) }),
  ])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)

  const heads = texts(
    await ui.findAll({ type: 'Text', text: /^(번호|상태|할 일 \d+|마감|생성)$/ }),
  )
  expect(heads).toEqual(['번호', '상태', '할 일 3', '마감', '생성'])
  // 열의 이름 행과 할 일 세 행: 번호(5), 상태(14), 마감(12), 생성(9) 칸이 4개씩.
  const boxes = await ui.findAll({ type: 'Box' })
  for (const width of [5, 14, 12, 9]) {
    expect(boxes.filter(box => box.props.width === width)).toHaveLength(4)
  }
  // 번호와 생성일을 행마다 보여 줌.
  expect(texts(await ui.findAll({ type: 'Text', text: /^#\d+$/ }))).toEqual([
    '#1',
    '#2',
    '#3',
  ])
  expect(await ui.findAll({ type: 'Text', text: '12-05' })).toHaveLength(3)
  // 제목은 한 줄로 자름.
  const titles = (await ui.findAll({ type: 'Text' })).filter(
    one => one.props.wrap === 'truncate-end',
  )
  expect(texts(titles)).toEqual([
    '한글 제목',
    'English title',
    '아주 긴 제목 '.repeat(20),
  ])
  // 완료 버튼은 없음.
  expect(await ui.find({ key: 'done-1' })).toBeUndefined()
  await ui.unmount()
})

test('표: 마감은 올해면 월과 일만, 다른 해면 연도까지 보여 주고 기한이 지나면 빨갛게 그림', READY, async ($, on) => {
  world(on, [
    task(1, 1, { due: '2026-12-01', overdue: true }),
    task(2, 2, { due: '2026-12-11T14:00:00+09:00' }),
    task(3, 3, { due: '2027-03-14' }),
    task(4, 4),
  ])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)

  // 생성일(12-05)은 뺌.
  const dues = (
    await ui.findAll({ type: 'Text', text: /^\d{2,4}-\d{2}/ })
  ).filter(one => one.text !== '12-05')
  expect(texts(dues)).toEqual(['12-01', '12-11 14:00', '2027-03-14'])
  expect(dues.map(one => one.props.color)).toEqual(['red', undefined, undefined])
  await ui.unmount()
})

test('50개를 보여 주고 더 보기로 50개씩 늘림', READY, async ($, on) => {
  world(
    on,
    Array.from({ length: 120 }, (_, i) => task(i + 1, i + 1)),
  )

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)

  expect(await ui.findAll({ type: 'Button', text: /^할 일 \d+$/ })).toHaveLength(50)
  expect((await ui.find({ key: 'more' }))?.text).toContain('70')
  await ui.press({ key: 'more' })
  expect(await ui.findAll({ type: 'Button', text: /^할 일 \d+$/ })).toHaveLength(100)
  await ui.press({ key: 'more' })
  expect(await ui.findAll({ type: 'Button', text: /^할 일 \d+$/ })).toHaveLength(120)
  expect(await ui.find({ key: 'more' })).toBeUndefined()
  await ui.unmount()
})

test('할 일 500개: 50개만 먼저 그리고 더 보기로 전부 봄', READY, async ($, on) => {
  const seen = world(
    on,
    Array.from({ length: 500 }, (_, i) => task(i + 1, i + 1)),
  )

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)

  expect(seen.runs).toEqual([LIST])
  expect(await ui.findAll({ type: 'Button', text: /^할 일 \d+$/ })).toHaveLength(50)
  for (let page = 0; page < 9; page += 1) await ui.press({ key: 'more' })
  expect(await ui.findAll({ type: 'Button', text: /^할 일 \d+$/ })).toHaveLength(500)
  expect(await ui.find({ key: 'status-500' })).toBeDefined()
  expect(await ui.find({ key: 'more' })).toBeUndefined()
  await ui.unmount()
})

test('목록이 비면 안내를 보여 줌', READY, async ($, on) => {
  world(on)

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  expect(await ui.find({ type: 'Text', text: '할 일이 없음' })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /던지면/ })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /끝난 할 일/ })).toBeUndefined()
  expect(await ui.find({ type: 'Client' })).toBeUndefined()
  await ui.unmount()
})

test('problems가 있으면 개수와 파일 이름을 보여 줌', READY, async ($, on) => {
  const seen = world(on, [task(1, 1)])
  seen.problems = [
    { kind: 'unreadable', file: 'tasks/broken.md', message: '깨짐' },
  ]

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  expect(await ui.find({ type: 'Text', text: /문제가 있는 파일 1개/ })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /tasks\/broken\.md: 깨짐/ })).toBeDefined()
  await ui.unmount()
})

test('번호가 같은 할 일은 둘 다 보여 주되 번호 중복을 알리고 동작을 보여 주지 않음', READY, async ($, on) => {
  const seen = world(on, [
    task(1, 1),
    task(2, 2, { title: '원본', status: 'doing', file: 'tasks/0002.md' }),
    task(2, 3, { title: '사본', file: 'tasks/copy.md' }),
    task(4, 4),
  ])
  seen.problems = [
    { kind: 'duplicate_id', file: 'tasks/0002.md', message: '번호 2인 할 일이 여러 개임' },
    { kind: 'duplicate_id', file: 'tasks/copy.md', message: '번호 2인 할 일이 여러 개임' },
  ]

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)

  expect(await ui.find({ type: 'Text', text: '원본 (번호 중복)' })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: '사본 (번호 중복)' })).toBeDefined()
  // 상태 선택 대신 상태의 이름을 글로 보여 줌.
  expect(await ui.find({ type: 'Text', text: '진행 중' })).toBeDefined()
  expect(await ui.find({ key: 'status-2' })).toBeUndefined()
  expect(await ui.find({ key: 'open-2' })).toBeUndefined()
  expect(await ui.find({ key: 'up-2' })).toBeUndefined()
  expect(await ui.find({ key: 'down-2' })).toBeUndefined()
  expect(await ui.find({ key: 'first-2' })).toBeUndefined()
  // 번호가 하나뿐인 할 일의 동작은 그대로 둠.
  expect(await ui.find({ key: 'status-1' })).toBeDefined()
  expect(await ui.find({ key: 'status-4' })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /문제가 있는 파일 2개/ })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /tasks\/copy\.md: 번호 2인 할 일이 여러 개임/ })).toBeDefined()
  await ui.unmount()
})

test('없는 첨부 파일과 읽지 못한 파일이 함께 있으면 모두 알려 줌', READY, async ($, on) => {
  const seen = world(on, [task(1, 1)])
  seen.problems = [
    { kind: 'unreadable', file: 'tasks/broken.md', message: '깨짐' },
    { kind: 'missing_attachment', file: 'tasks/0001.md', message: '첨부 파일이 없음: a.png' },
  ]

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)

  expect(await ui.find({ type: 'Text', text: /문제가 있는 파일 2개/ })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /첨부 파일이 없음: a\.png/ })).toBeDefined()
  expect(await ui.find({ key: 'status-1' })).toBeDefined()
  await ui.unmount()
})

// ---------------------------------------------------------------------------
// 연결 상태
// ---------------------------------------------------------------------------

test('저장 폴더를 지정하지 않았으면 원인과 지정하는 방법만 보여 줌', async ($, on) => {
  const seen = world(on, [task(1, 1)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  expect(await ui.find({ type: 'Text', text: /저장 폴더를 지정하지 않음/ })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /\/tooktak store <경로>/ })).toBeDefined()
  expect(await ui.findAll({ type: 'Button' })).toEqual([])
  expect(await ui.findAll({ type: 'Select' })).toEqual([])
  expect(seen.runs).toEqual([])
  expect(seen.opened).toEqual([])
  await ui.unmount()
})

test('저장 폴더가 없으면 그 경로와 해결 방법만 보여 주고 폴더를 만들지 않음', READY, async ($, on) => {
  const seen = world(on, [task(1, 1)])
  seen.exists = false

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  expect(await ui.find({ type: 'Text', text: /저장 폴더를 찾을 수 없음: \/s/ })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /\/tooktak store <경로>/ })).toBeDefined()
  expect(await ui.findAll({ type: 'Button' })).toEqual([])
  expect(seen.runs).toEqual([])
  expect(seen.opened).toEqual([])
  await ui.unmount()
})

test('tooktak을 실행할 수 없으면 원인과 설치 안내만 보여 줌', READY, async ($, on) => {
  const seen = world(on, [task(1, 1)])
  seen.noCli = true

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  expect(
    await ui.find({ type: 'Text', text: /tooktak 실행 파일을 실행할 수 없음: tooktak/ }),
  ).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /tooktak 실행 파일"에 절대 경로/ })).toBeDefined()
  expect(await ui.findAll({ type: 'Button' })).toEqual([])
  expect(seen.opened).toEqual([])
  await ui.unmount()
})

test('연결이 돌아오면 다음 주기에 목록을 보여 줌', READY, async ($, on) => {
  const seen = world(on, [task(1, 1)])
  seen.exists = false

  await $.session.start(START)
  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)
  expect(await ui.findAll({ type: 'Button' })).toEqual([])

  seen.exists = true
  await seen.clock.advance(2000)

  expect(await ui.find({ type: 'Select', key: 'status-1' })).toBeDefined()
  await ui.unmount()
})

// ---------------------------------------------------------------------------
// 상태 선택 (User Story 1)
// ---------------------------------------------------------------------------

test('상태 선택: 다섯 상태를 차례로 보여 주고 지금 상태가 골라져 있음', READY, async ($, on) => {
  world(on, [task(1, 1), task(2, 2, { status: 'doing' })])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)

  const select = await ui.find({ type: 'Select', key: 'status-2' })
  expect(select?.props.value).toBe('doing')
  expect(select?.props.options).toEqual([
    { value: 'inbox', label: '미분류' },
    { value: 'todo', label: '할 일' },
    { value: 'doing', label: '진행 중' },
    { value: 'done', label: '완료' },
    { value: 'cancelled', label: '취소' },
  ])
  expect((await ui.find({ key: 'status-1' }))?.props.value).toBe('todo')
  await ui.unmount()
})

test('상태 선택: 고른 값으로 status를 바꾸고 목록을 다시 읽음', READY, async ($, on) => {
  const seen = world(on, [task(1, 1), task(2, 2)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)
  seen.runs.length = 0
  await ui.select({ key: 'status-2', value: 'doing' })

  expect(seen.runs).toEqual([['edit', '2', '--status=doing'], LIST])
  expect(seen.prompts).toBe(0)
  await ui.unmount()
})

test('상태 선택: 지금과 같은 값을 고르면 아무 명령도 실행하지 않음', READY, async ($, on) => {
  const seen = world(on, [task(1, 1), task(2, 2, { status: 'doing' })])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)
  seen.runs.length = 0
  await ui.select({ key: 'status-2', value: 'doing' })

  expect(seen.runs).toEqual([])
  await ui.unmount()
})

test('상태 선택: 완료를 고르면 표에서 빠지고 끝난 할 일 영역의 맨 위에 나옴', READY, async ($, on) => {
  const seen = world(on, [task(1, 1), task(2, 2), done(7, HOUR)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)
  // 가짜 `tooktak`은 파일을 바꾸지 않으므로 완료한 뒤의 목록을 미리 넣음.
  seen.tasks = [task(1, 1), done(2, 0), done(7, HOUR)]
  await ui.select({ key: 'status-2', value: 'done' })

  expect(edits(seen)).toEqual([['edit', '2', '--status=done']])
  const rows = texts(await ui.findAll({ type: 'Button', text: /^할 일 \d+$/ }))
  expect(rows).toEqual(['할 일 1', '할 일 2', '할 일 7'])
  expect((await ui.find({ key: 'status-2' }))?.props.value).toBe('done')
  // 기능 002의 되돌리기 줄은 나오지 않음.
  expect(await ui.find({ key: 'undo' })).toBeUndefined()
  expect(await ui.find({ type: 'Text', text: /완료함/ })).toBeUndefined()
  await ui.unmount()
})

test('동작이 실패하면 목록을 다시 읽고 원인을 보여 줌', READY, async ($, on) => {
  const seen = world(on, [task(1, 1), task(2, 2)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)
  seen.runs.length = 0
  seen.failEdit = { kind: 'TaskNotFound', message: '번호 2인 할 일이 없음' }
  seen.tasks = [task(1, 1)]
  await ui.select({ key: 'status-2', value: 'done' })

  expect(seen.runs).toEqual([['edit', '2', '--status=done'], LIST])
  expect(await ui.find({ type: 'Text', text: /번호 2인 할 일이 없음/ })).toBeDefined()
  expect(await ui.find({ key: 'status-2' })).toBeUndefined()

  await ui.select({ key: 'status-1', value: 'doing' })
  expect(await ui.find({ type: 'Text', text: /번호 2인 할 일이 없음/ })).toBeUndefined()
  await ui.unmount()
})

test('번호가 중복된 할 일의 동작이 거부되면 원인을 보여 줌', READY, async ($, on) => {
  const seen = world(on, [task(1, 1), task(2, 2)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)
  // 패널이 다시 읽기 전에 바깥에서 2번의 사본이 생김.
  seen.failEdit = {
    kind: 'DuplicateId',
    message: '번호 2인 할 일이 여러 개여서 처리할 수 없음',
  }
  seen.tasks = [task(1, 1), task(2, 2), task(2, 3, { file: 'tasks/copy.md' })]
  await ui.select({ key: 'status-2', value: 'done' })

  expect(await ui.find({ type: 'Text', text: /여러 개여서 처리할 수 없음/ })).toBeDefined()
  expect(await ui.find({ key: 'status-2' })).toBeUndefined()
  await ui.unmount()
})

// ---------------------------------------------------------------------------
// 순서 버튼 (드래그를 쓸 수 없는 화면)
// ---------------------------------------------------------------------------

test('위로, 아래로, 맨 앞으로: 표의 명령을 실행함', READY, async ($, on) => {
  const seen = world(on, [task(5, 1), task(6, 2), task(7, 4)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)
  await ui.press({ key: 'up-7' })
  await ui.press({ key: 'down-5' })
  await ui.press({ key: 'first-7' })

  expect(edits(seen)).toEqual([
    ['edit', '7', '--order=2'],
    ['edit', '6', '--order=1'],
    ['edit', '7', '--order=1'],
  ])
  expect(seen.runs.filter(args => args[0] === 'list')).toHaveLength(4)
  expect(seen.prompts).toBe(0)
  await ui.unmount()
})

test('맨 앞에는 위로와 맨 앞으로를, 맨 뒤에는 아래로를 보여 주지 않음', READY, async ($, on) => {
  world(on, [task(5, 1), task(6, 2), task(7, 3)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)

  expect(await ui.find({ key: 'up-5' })).toBeUndefined()
  expect(await ui.find({ key: 'first-5' })).toBeUndefined()
  expect(await ui.find({ key: 'down-5' })).toBeDefined()
  expect(await ui.find({ key: 'up-6' })).toBeDefined()
  expect(await ui.find({ key: 'down-7' })).toBeUndefined()
  expect(await ui.find({ key: 'first-7' })).toBeDefined()
  await ui.unmount()
})

test('끝나지 않은 할 일이 하나뿐이면 순서 버튼을 보여 주지 않음', READY, async ($, on) => {
  world(on, [task(5, 1), done(6, HOUR)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)

  expect(await ui.find({ key: 'status-5' })).toBeDefined()
  const moves = (await ui.findAll({ type: 'Button' })).filter(button =>
    /^(up|down|first)-/.test(button.key ?? ''),
  )
  expect(moves).toEqual([])
  await ui.unmount()
})

test('이웃과 순서가 같을 때: 위로는 같은 값을 다시 지정하고 아래로는 한 칸 뒤를 지정함', READY, async ($, on) => {
  const seen = world(on, [task(5, 2), task(6, 2), task(7, 2)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)
  await ui.press({ key: 'up-6' })
  await ui.press({ key: 'down-6' })

  expect(edits(seen)).toEqual([
    ['edit', '6', '--order=2'],
    ['edit', '6', '--order=3'],
  ])
  await ui.unmount()
})

test('동작 도중에 바깥에서 목록이 바뀌면 명령을 그대로 실행하고 최신 상태를 보여 줌', READY, async ($, on) => {
  const seen = world(on, [task(5, 1), task(6, 2), task(7, 3)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)
  seen.runs.length = 0
  // 패널이 다시 읽기 전에 터미널에서 5번을 지우고 8번을 맨 앞에 넣음.
  seen.tasks = [task(8, 1, { title: '밖에서 추가' }), task(7, 2), task(6, 3)]
  await ui.press({ key: 'up-7' })

  // 순서를 다시 계산하는 것은 코어이고, 패널은 결과를 다시 읽기만 함.
  expect(seen.runs).toEqual([['edit', '7', '--order=2'], LIST])
  expect(await ui.find({ type: 'Button', text: '밖에서 추가' })).toBeDefined()
  expect(await ui.find({ key: 'status-5' })).toBeUndefined()
  expect(await ui.find({ key: 'up-8' })).toBeUndefined()
  expect(await ui.find({ key: 'up-7' })).toBeDefined()
  await ui.unmount()
})

// ---------------------------------------------------------------------------
// 끝난 할 일 영역 (User Story 2)
// ---------------------------------------------------------------------------

test('끝난 할 일: 표 아래에 끝난 시각이 늦은 것부터 끝난 날짜와 함께 보여 줌', READY, async ($, on) => {
  world(on, [
    task(1, 1),
    done(5, 30 * HOUR),
    cancelled(6, HOUR),
    done(7, 4 * 24 * HOUR),
  ])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)

  expect(await ui.find({ type: 'Text', text: '끝난 할 일 2 · 최근 3일' })).toBeDefined()
  const rows = texts(await ui.findAll({ type: 'Button', text: /^할 일 \d+$/ }))
  // 4일 전에 완료한 7번은 어느 영역에도 나오지 않음.
  expect(rows).toEqual(['할 일 1', '할 일 6', '할 일 5'])
  expect((await ui.find({ key: 'status-6' }))?.props.value).toBe('cancelled')
  expect((await ui.find({ key: 'status-5' }))?.props.value).toBe('done')
  // 끝난 날은 기록된 시각의 날짜 부분: 6번은 12-06, 5번은 UTC로 적힌 12-04.
  expect(await ui.findAll({ type: 'Text', text: '12-06' })).toHaveLength(1)
  expect(await ui.findAll({ type: 'Text', text: '12-04' })).toHaveLength(1)
  // 생성일은 세 행 모두 12-05.
  expect(await ui.findAll({ type: 'Text', text: '12-05' })).toHaveLength(3)
  // 끝난 할 일의 제목에는 취소선을 그음.
  const struck = (await ui.findAll({ type: 'Text' })).filter(
    one => one.props.strikethrough === true,
  )
  expect(texts(struck)).toEqual(['할 일 6', '할 일 5'])
  await ui.unmount()
})

test('끝난 할 일: 행에 순서 버튼을 보여 주지 않음', READY, async ($, on) => {
  world(on, [task(1, 1), task(2, 2), done(5, HOUR), done(6, 2 * HOUR)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)

  for (const id of [5, 6]) {
    expect(await ui.find({ key: `up-${id}` })).toBeUndefined()
    expect(await ui.find({ key: `down-${id}` })).toBeUndefined()
    expect(await ui.find({ key: `first-${id}` })).toBeUndefined()
  }
  expect(await ui.find({ key: 'down-1' })).toBeDefined()
  await ui.unmount()
})

test('끝난 할 일: 최근 3일 안에 끝난 것이 없으면 영역을 보여 주지 않음', READY, async ($, on) => {
  world(on, [task(1, 1), done(7, 4 * 24 * HOUR)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)

  expect(await ui.find({ type: 'Text', text: /끝난 할 일/ })).toBeUndefined()
  expect(await ui.find({ key: 'status-7' })).toBeUndefined()
  await ui.unmount()
})

test('끝난 할 일: 끝나지 않은 할 일이 없어도 영역은 보여 줌', READY, async ($, on) => {
  world(on, [done(5, HOUR)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  expect(await ui.find({ type: 'Text', text: '할 일이 없음' })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: '끝난 할 일 1 · 최근 3일' })).toBeDefined()
  expect(await ui.find({ key: 'status-5' })).toBeDefined()
  await ui.unmount()
})

test('끝난 할 일: 상태를 할 일로 바꾸면 되돌리는 명령을 실행함', READY, async ($, on) => {
  const seen = world(on, [task(1, 1), done(5, HOUR)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  seen.runs.length = 0
  seen.tasks = [task(1, 1), task(5, 2)]
  await ui.select({ key: 'status-5', value: 'todo' })

  expect(seen.runs).toEqual([['edit', '5', '--status=todo'], LIST])
  expect(await ui.find({ type: 'Text', text: /끝난 할 일/ })).toBeUndefined()
  expect(seen.prompts).toBe(0)
  await ui.unmount()
})

test('끝난 할 일: 끝난 지 72시간이 넘으면 다음에 읽을 때 사라짐', READY, async ($, on) => {
  const { clock } = world(on, [task(1, 1), done(5, 72 * HOUR - 60_000)])

  await $.session.start(START)
  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)
  expect(await ui.find({ key: 'status-5' })).toBeDefined()

  await clock.advance(58_000)
  expect(await ui.find({ key: 'status-5' })).toBeDefined()
  await clock.advance(4_000)
  expect(await ui.find({ key: 'status-5' })).toBeUndefined()
  expect(await ui.find({ type: 'Text', text: /끝난 할 일/ })).toBeUndefined()
  await ui.unmount()
})

test('끝난 할 일: 50개를 보여 주고 더 보기로 나머지를 보여 줌', READY, async ($, on) => {
  world(on, [
    task(1, 1),
    ...Array.from({ length: 51 }, (_, i) => done(100 + i, (i + 1) * 60_000)),
  ])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)

  expect(await ui.findAll({ type: 'Button', text: /^할 일 1\d\d$/ })).toHaveLength(50)
  expect((await ui.find({ key: 'more-finished' }))?.text).toContain('1개')
  expect(await ui.find({ key: 'more' })).toBeUndefined()
  await ui.press({ key: 'more-finished' })
  expect(await ui.findAll({ type: 'Button', text: /^할 일 1\d\d$/ })).toHaveLength(51)
  expect(await ui.find({ key: 'more-finished' })).toBeUndefined()
  await ui.unmount()
})

// ---------------------------------------------------------------------------
// 다시 읽기
// ---------------------------------------------------------------------------

test('패널을 연 뒤 2초마다 목록을 다시 읽어 바깥의 변경을 반영함', READY, async ($, on) => {
  const seen = world(on, [task(1, 1)])
  const { clock } = seen

  await $.session.start(START)
  await clock.advance(6_000)
  expect(seen.runs).toEqual([])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)
  seen.runs.length = 0
  seen.tasks = [task(1, 1), task(2, 2, { title: '밖에서 추가' })]
  await clock.advance(4_000)

  expect(seen.runs).toEqual([LIST, LIST])
  expect(await ui.find({ type: 'Button', text: '밖에서 추가' })).toBeDefined()
  await ui.unmount()
})

test('다시 읽은 내용이 같으면 상태를 쓰지 않음', READY, async ($, on) => {
  const { clock } = world(on, [task(1, 1), done(5, HOUR)])
  let writes = 0
  on('state.set', (_, e, next) => {
    writes += 1

    return next(e)
  })

  await $.session.start(START)
  await $.command.run(OPEN)
  const before = writes
  await clock.advance(10_000)

  expect(writes).toBe(before)
})

test('add 도구가 끝나면 열린 패널의 목록을 바로 다시 읽음', READY, async ($, on) => {
  const seen = world(on, [task(1, 1)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)
  seen.runs.length = 0
  seen.tasks = [task(1, 1), task(2, 2)]
  await $.tool.run({ tool: 'mcp__tooktak__add', tool_use_id: 't', title: '할 일 2' })

  expect(seen.runs).toEqual([['add', '--', '할 일 2'], LIST])
  expect(await ui.find({ key: 'status-2' })).toBeDefined()
  await ui.unmount()
})

// ---------------------------------------------------------------------------
// 상세 보기
// ---------------------------------------------------------------------------

test('상세 보기: show를 실행하고 모든 항목을 보여 줌', READY, async ($, on) => {
  const seen = world(on, [
    task(1, 1),
    task(3, 2, {
      title: '치과 예약',
      status: 'doing',
      due: '2026-12-10',
      detail: '오전 시간으로 요청\n',
      source_text: '원문 그대로의 글',
      links: ['https://example.com/reservation'],
      attachments: [
        { path: 'attachments/0003/공지 캡처.png', exists: true },
        { path: 'attachments/0003/lost.png', exists: false },
      ],
    }),
  ])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)
  seen.runs.length = 0
  await ui.press({ key: 'open-3' })

  expect(seen.runs).toEqual([['show', '3']])
  expect(await ui.find({ type: 'Text', text: '#3 치과 예약' })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /진행 중/ })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /오전 시간으로 요청/ })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /원문 그대로의 글/ })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /lost\.png \(파일 없음\)/ })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /대화에서/ })).toBeDefined()
  const links = texts(await ui.findAll({ type: 'Link' }))
  expect(links).toEqual(['https://example.com/reservation'])
  expect(await ui.find({ type: 'Text', text: '공지 캡처.png' })).toBeDefined()
  expect(await ui.find({ key: 'file-1' })).toBeUndefined()

  // 첨부 파일은 동작 한 번으로 운영체제의 기본 앱에서 열림.
  await ui.press({ key: 'file-0' })
  expect(seen.opened).toEqual([
    ['open', '/s/attachments/0003/공지 캡처.png'],
  ])
  expect(await ui.find({ key: 'status-1' })).toBeUndefined()
  expect(seen.prompts).toBe(0)

  await ui.press({ key: 'back' })
  expect(await ui.find({ key: 'status-1' })).toBeDefined()
  await ui.unmount()
})

test('상세 보기: 끝난 할 일도 제목을 누르면 열림', READY, async ($, on) => {
  const seen = world(on, [task(1, 1), done(5, HOUR, { title: '끝낸 일' })])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  seen.runs.length = 0
  await ui.press({ key: 'open-5' })

  expect(seen.runs).toEqual([['show', '5']])
  expect(await ui.find({ type: 'Text', text: '#5 끝낸 일' })).toBeDefined()
  await ui.unmount()
})

test('상세 보기 중인 할 일이 없어지면 목록으로 돌아감', READY, async ($, on) => {
  const seen = world(on, [task(1, 1), task(3, 2)])
  const { clock } = seen

  await $.session.start(START)
  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)
  await ui.press({ key: 'open-3' })
  expect(await ui.find({ key: 'back' })).toBeDefined()

  seen.tasks = [task(1, 1)]
  await clock.advance(2_000)

  expect(await ui.find({ key: 'back' })).toBeUndefined()
  expect(await ui.find({ key: 'status-1' })).toBeDefined()
  await ui.unmount()
})

// ---------------------------------------------------------------------------
// 화면별 분기와 화면 모듈이 보낸 값 (User Story 3)
// ---------------------------------------------------------------------------

test('화면별 분기: 터미널과 데스크톱은 화면 모듈로, 그 밖의 화면은 버튼이 있는 표로 그림', READY, async ($, on) => {
  world(on, [task(1, 1), task(2, 2), done(5, HOUR)])

  await $.command.run(OPEN)
  for (const surface of ['terminal', 'desktop'] as const) {
    const ui = await $.ui.mount({ ...PANE, surface })
    const client = await ui.find({ type: 'Client', key: 'table' })
    expect(client?.props.module).toContain('table.tsx')
    expect(await ui.find({ type: 'Select', key: 'status-1', in: 'table' })).toBeDefined()
    // 드래그를 쓰는 화면에는 순서 버튼이 없음.
    expect(await ui.find({ key: 'down-1' })).toBeUndefined()
    expect(await ui.find({ key: 'down-1', in: 'table' })).toBeUndefined()
    // 끝난 할 일 영역은 화면 모듈 밖에 그림.
    expect(await ui.find({ type: 'Select', key: 'status-5' })).toBeDefined()
    await ui.unmount()
  }
  for (const surface of ['vscode', 'mobile'] as const) {
    const ui = await $.ui.mount({ ...PANE, surface })
    expect(await ui.find({ type: 'Client' })).toBeUndefined()
    expect(await ui.find({ key: 'down-1' })).toBeDefined()
    expect(await ui.find({ key: 'up-2' })).toBeDefined()
    expect(await ui.find({ key: 'first-2' })).toBeDefined()
    await ui.unmount()
  }
})

test('목록과 상세 보기가 모든 화면 종류에서 그려짐', READY, async ($, on) => {
  world(on, [
    task(1, 1, { due: '2026-12-01', overdue: true }),
    task(2, 2, {
      links: ['https://example.com/a'],
      attachments: [{ path: 'attachments/0002/a.png', exists: true }],
    }),
    done(5, HOUR),
  ])

  await $.command.run(OPEN)
  for (const surface of ['terminal', 'desktop', 'vscode', 'mobile'] as const) {
    const ui = await $.ui.mount({ ...PANE, surface })
    expect(await ui.find({ key: 'status-5' })).toBeDefined()
    await ui.press({ key: 'open-2' })
    expect(await ui.find({ key: 'file-0' })).toBeDefined()
    await ui.press({ key: 'back' })
    await ui.unmount()
  }
})

test('화면 모듈이 보낸 값: 위로 옮기면 놓은 행의 순서를, 아래로 옮기면 그다음 순서를 지정함', READY, async ($, on) => {
  const seen = world(on, [task(5, 1), task(6, 2), task(7, 4), task(8, 5)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  seen.runs.length = 0
  await ui.post({ kind: 'move', id: 8, to: 6 })
  await ui.post({ kind: 'move', id: 5, to: 7 })

  expect(seen.runs).toEqual([
    ['edit', '8', '--order=2'],
    LIST,
    ['edit', '5', '--order=5'],
    LIST,
  ])
  expect(seen.prompts).toBe(0)
  await ui.unmount()
})

test('화면 모듈이 보낸 값: 상태는 지금과 다를 때만 바꾸고 제목은 상세 보기를 엶', READY, async ($, on) => {
  const seen = world(on, [task(5, 1), task(6, 2, { status: 'doing' })])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  seen.runs.length = 0
  await ui.post({ kind: 'status', id: 6, value: 'doing' })
  expect(seen.runs).toEqual([])

  await ui.post({ kind: 'status', id: 6, value: 'done' })
  expect(seen.runs).toEqual([['edit', '6', '--status=done'], LIST])

  seen.runs.length = 0
  await ui.post({ kind: 'open', id: 5 })
  expect(seen.runs).toEqual([['show', '5']])
  expect(await ui.find({ key: 'back' })).toBeDefined()
  await ui.unmount()
})

test('화면 모듈이 보낸 값: 지금의 표와 맞지 않으면 실행하지 않고 다시 읽기만 함', READY, async ($, on) => {
  const seen = world(on, [
    task(5, 1),
    task(6, 2),
    task(9, 3, { file: 'tasks/0009.md' }),
    task(9, 4, { file: 'tasks/copy.md' }),
    done(20, HOUR),
  ])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  const wrong: JsonValue[] = [
    { kind: 'move', id: 5, to: 99 },
    { kind: 'move', id: 99, to: 5 },
    { kind: 'move', id: 5, to: 5 },
    // 번호가 중복된 행으로는 옮기지 않고, 그 행도 옮기지 않음.
    { kind: 'move', id: 5, to: 9 },
    { kind: 'move', id: 9, to: 5 },
    // 끝난 할 일은 표에 없음.
    { kind: 'move', id: 5, to: 20 },
    { kind: 'status', id: 5, value: 'archived' },
    { kind: 'status', id: 99, value: 'done' },
    { kind: 'status', id: 9, value: 'done' },
    { kind: 'purge', id: 5 },
    { kind: 'move', id: '5', to: 6 },
    { kind: 'open', id: 99 },
    'move',
    null,
    [],
  ]
  for (const data of wrong) {
    seen.runs.length = 0
    await ui.post(data)
    expect(seen.runs).toEqual([LIST])
  }
  expect(await ui.find({ key: 'back' })).toBeUndefined()
  await ui.unmount()
})

// ---------------------------------------------------------------------------
// 꾸밈: 요약 줄, 상태 표시 점, 오늘과 내일, 카드
// ---------------------------------------------------------------------------

test('요약 줄: 남은 일, 오늘 마감, 기한 지남의 수와 최근에 끝낸 수를 보여 줌', READY, async ($, on) => {
  world(on, [
    task(1, 1, { due: '2026-12-01', overdue: true }),
    task(2, 2, { due: '2026-12-06' }),
    task(3, 3, { due: '2026-12-06T09:00:00+09:00', overdue: true }),
    task(4, 4),
    done(8, HOUR),
    cancelled(9, HOUR),
  ])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  expect(await ui.find({ type: 'Text', text: '남은 일 4' })).toBeDefined()
  const today = await ui.find({ type: 'Text', text: '오늘 마감 1' })
  expect(today?.props.color).toBe('yellow')
  const late = await ui.find({ type: 'Text', text: '기한 지남 2' })
  expect(late?.props.color).toBe('red')
  // 취소한 할 일은 끝낸 수에 넣지 않음.
  // 끝낸 일 1개와 남은 일 4개: 막대 16칸 가운데 3칸을 채움.
  expect(await ui.find({ type: 'Text', text: ' 최근 3일 1개 끝냄' })).toBeDefined()
  const bar = await ui.findAll({ type: 'Text', text: /^━+$/ })
  expect(bar.map(one => one.text.length)).toEqual([3, 13])
  expect(bar.map(one => one.props.color)).toEqual(['green', undefined])
  await ui.unmount()
})

test('요약 줄: 해당하는 할 일이 없는 항목과 진행 막대는 보여 주지 않음', READY, async ($, on) => {
  world(on, [task(1, 1), cancelled(9, HOUR)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  expect(await ui.find({ type: 'Text', text: '남은 일 1' })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /오늘 마감/ })).toBeUndefined()
  expect(await ui.find({ type: 'Text', text: /기한 지남/ })).toBeUndefined()
  expect(await ui.find({ type: 'Text', text: /끝냄/ })).toBeUndefined()
  await ui.unmount()
})

test('마감: 오늘과 내일은 날짜 대신 이름으로 보여 주고 오늘 마감은 노랗게 그림', READY, async ($, on) => {
  world(on, [
    task(1, 1, { due: '2026-12-06' }),
    task(2, 2, { due: '2026-12-06T18:00:00+09:00' }),
    task(3, 3, { due: '2026-12-07' }),
    task(4, 4, { due: '2026-12-06T09:00:00+09:00', overdue: true }),
  ])

  await $.command.run(OPEN)
  for (const mount of [PLAIN, PANE]) {
    const ui = await $.ui.mount(mount)
    const inside = mount === PANE ? { in: 'table' } : {}
    const dues = await ui.findAll({ type: 'Text', text: /^(오늘|내일)( \d\d:\d\d)?$/, ...inside })
    expect(texts(dues)).toEqual(['오늘', '오늘 18:00', '내일', '오늘 09:00'])
    expect(dues.map(one => one.props.color)).toEqual([
      'yellow',
      'yellow',
      undefined,
      'red',
    ])
    await ui.unmount()
  }
})

test('상태 표시 점: 미분류는 노란색, 진행 중은 파란색, 완료는 초록색, 그 밖은 흐리게 그림', READY, async ($, on) => {
  world(on, [
    task(1, 1, { status: 'inbox' }),
    task(2, 2),
    task(3, 3, { status: 'doing' }),
    done(8, HOUR),
    cancelled(9, 2 * HOUR),
  ])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)

  const dots = await ui.findAll({ type: 'Text', text: '● ' })
  expect(dots.map(one => one.props.color)).toEqual([
    'yellow',
    undefined,
    'blue',
    'green',
    undefined,
  ])
  expect(dots.map(one => one.props.dimColor)).toEqual([
    false,
    true,
    false,
    false,
    true,
  ])
  await ui.unmount()
})

test('카드: 표와 끝난 할 일 영역을 둥근 테두리로 각각 감쌈', READY, async ($, on) => {
  world(on, [task(1, 1), done(8, HOUR)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  const cards = (await ui.findAll({ type: 'Box' })).filter(
    box => box.props.borderStyle === 'round',
  )
  expect(cards).toHaveLength(2)
  // 끝난 할 일 영역에도 번호와 생성일을 보여 줌.
  expect(await ui.find({ type: 'Text', text: '#8' })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: '끝난 날' })).toBeDefined()
  await ui.unmount()
})

test('상세 보기: 항목을 카드로 묶고 오늘 마감과 끝난 할 일을 구분해서 그림', READY, async ($, on) => {
  const seen = world(on, [
    task(3, 1, {
      title: '치과 예약',
      due: '2026-12-06',
      detail: '오전 시간으로 요청\n',
      links: ['https://example.com/a', 'https://example.com/b'],
      attachments: [{ path: 'attachments/0003/a.png', exists: true }],
      source_text: '원문',
    }),
    done(8, HOUR, { title: '끝낸 일' }),
  ])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)
  await ui.press({ key: 'open-3' })

  // 기본 정보, 상세, 원문 링크, 첨부 파일, 원문 텍스트.
  const cards = (await ui.findAll({ type: 'Box' })).filter(
    box => box.props.borderStyle === 'round',
  )
  expect(cards).toHaveLength(5)
  for (const name of ['상태', '마감', '순서', '생성', '수정']) {
    expect(await ui.find({ type: 'Text', text: name })).toBeDefined()
  }
  expect(await ui.find({ type: 'Text', text: '완료' })).toBeUndefined()
  const due = await ui.find({ type: 'Text', text: '2026-12-06 · 오늘' })
  expect(due?.props.color).toBe('yellow')
  expect(await ui.find({ type: 'Text', text: '원문 링크 2' })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: '첨부 파일 1' })).toBeDefined()
  const title = await ui.find({ type: 'Text', text: '#3 치과 예약' })
  expect(title?.props.strikethrough).toBeFalsy()

  await ui.press({ key: 'back' })
  seen.runs.length = 0
  await ui.press({ key: 'open-8' })
  const ended = await ui.find({ type: 'Text', text: '#8 끝낸 일' })
  expect(ended?.props.strikethrough).toBe(true)
  // 완료한 할 일에는 완료 시각을 보여 줌.
  expect(await ui.find({ type: 'Text', text: '완료' })).toBeDefined()
  await ui.unmount()
})

// ---------------------------------------------------------------------------
// 동기화 (기능 004)
// ---------------------------------------------------------------------------

const CONNECTED = { connected: true, conflicts: 0, last_error: null }

test('동기화: 충돌 보관함에 사본이 있으면 개수를 보여 줌', READY, async ($, on) => {
  const seen = world(on, [task(1, 1)])
  seen.sync = { ...CONNECTED, conflicts: 2 }

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  expect(await ui.find({ type: 'Text', text: /^충돌 보관함 2/ })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /^동기화 실패/ })).toBeUndefined()
  await ui.unmount()
})

test('동기화: 마지막 동기화가 실패했으면 원인을 한 줄로 보여 줌', READY, async ($, on) => {
  const seen = world(on, [task(1, 1)])
  seen.sync = {
    ...CONNECTED,
    last_error: { kind: 'Offline', message: 'Google Drive에 닿지 못함', at: '2026-12-06T11:00:00+09:00' },
  }

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  expect(
    await ui.find({ type: 'Text', text: '동기화 실패: Google Drive에 닿지 못함' }),
  ).toBeDefined()
  await ui.unmount()
})

test('동기화: 사본도 오류도 없으면 줄을 보여 주지 않음', READY, async ($, on) => {
  const seen = world(on, [task(1, 1)])
  seen.sync = CONNECTED

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  expect(await ui.find({ type: 'Text', text: /충돌 보관함/ })).toBeUndefined()
  expect(await ui.find({ type: 'Text', text: /동기화 실패/ })).toBeUndefined()
  await ui.unmount()
})

test('동기화: 연결하지 않은 저장 폴더에서도 충돌 보관함의 개수는 보여 줌', READY, async ($, on) => {
  const seen = world(on, [task(1, 1)])
  seen.sync = { connected: false, conflicts: 1 }

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  expect(await ui.find({ type: 'Text', text: /^충돌 보관함 1/ })).toBeDefined()
  await ui.unmount()
})

test('자동 동기화: 세션을 시작한 뒤와 5분마다 sync를 실행함', READY, async ($, on) => {
  const seen = world(on, [task(1, 1)])
  seen.sync = CONNECTED

  await $.session.start(START)
  expect(seen.syncs).toEqual([])
  await seen.clock.advance(1000)
  expect(seen.syncs).toEqual([['sync', 'status'], ['sync']])

  await seen.clock.advance(5 * 60 * 1000)
  expect(seen.syncs.filter(args => args.length === 1)).toHaveLength(2)
  // 패널을 열지 않았으면 목록을 읽지 않음.
  expect(seen.runs).toEqual([])
})

test('자동 동기화: 연결하지 않은 저장 폴더에서는 sync를 실행하지 않음', READY, async ($, on) => {
  const seen = world(on, [task(1, 1)])

  await $.session.start(START)
  await seen.clock.advance(1000 + 5 * 60 * 1000)

  expect(seen.syncs.every(args => args[1] === 'status')).toBe(true)
  expect(seen.syncs.length).toBeGreaterThan(0)
})

test('자동 동기화: 실패해도 패널이 동작하고 받은 내용은 패널에 반영함', READY, async ($, on) => {
  const seen = world(on, [task(1, 1)])
  seen.sync = CONNECTED
  seen.failSync = { kind: 'Offline', message: 'Google Drive에 닿지 못함' }

  await $.session.start(START)
  await $.command.run(OPEN)
  const ui = await $.ui.mount(PLAIN)
  seen.tasks = [task(1, 1), task(2, 2)]
  await seen.clock.advance(1000)

  expect(seen.syncs).toContainEqual(['sync'])
  const rows = await ui.findAll({ type: 'Button', text: /^할 일 \d+$/ })
  expect(texts(rows)).toEqual(['할 일 1', '할 일 2'])
  await ui.unmount()
})
