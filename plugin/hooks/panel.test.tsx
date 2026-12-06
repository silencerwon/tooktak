import { expect, mock, test } from 'claude-code/testing'
import type { On } from 'claude-code'

const READY = { options: { store: '/s', bin: 'tooktak' } }
const BASE = ['tooktak', '--store', '/s', '--json']
const START = { cwd: '/', surface: 'desktop', isInteractive: true } as const
const PANE = {
  plugin: 'tooktak',
  component: 'Pane',
  requestId: 'tooktak',
  surface: 'desktop',
  props: {
    title: 'Tooktak',
    isFocused: false,
    bodyColumns: 40,
    placement: 'dock',
    scroll: { offset: 0, bodyRows: 20 },
    view: {},
  },
} as const

// 사람이 입력란에 `/tooktak`을 쳐서 보낸 명령.
const OPEN = {
  command: 'tooktak',
  args: '',
  origin: { kind: 'composer' },
  presentation: { isFullscreen: false, columns: 80 },
} as const

type Task = Record<string, unknown> & { id: number; order: number | null }

const task = (id: number, order: number, more: Record<string, unknown> = {}): Task => ({
  id,
  title: `할 일 ${id}`,
  status: 'todo',
  order,
  due: null,
  overdue: false,
  created: '2026-12-05T10:00:00+09:00',
  updated: '2026-12-05T10:30:00+09:00',
  completed: null,
  links: [],
  attachments: [],
  file: `tasks/000${id}.md`,
  ...more,
})

type World = {
  /** `tooktak`에 넘긴 인자에서 공통 부분을 뺀 나머지. */
  runs: string[][]
  tasks: Task[]
  problems: Record<string, unknown>[]
  /** 다음 `edit`가 이 오류로 실패함. */
  failEdit?: { kind: string; message: string }
  exists: boolean
  /** `tooktak` 실행 파일이 없는 것처럼 실행에 실패함. */
  noCli: boolean
  prompts: number
  /** `tooktak`이 아닌 명령의 인자. */
  opened: string[][]
  clock: ReturnType<typeof mock.clock>
}

const ok = (stdout: string) => ({
  value: {
    exitCode: 0,
    stdout,
    stderr: '',
    isStdoutTruncated: false,
    isStderrTruncated: false,
  },
})

// 플러그인 아래에는 아무것도 없으므로 여기의 훅이 엔진과 `tooktak`의 역할을 대신함.
const world = (on: On, tasks: Task[] = []): World => {
  const seen: World = {
    runs: [],
    tasks,
    problems: [],
    exists: true,
    noCli: false,
    prompts: 0,
    opened: [],
    clock: mock.clock(on, { now: 1_000_000 }),
  }

  on('session.start', (_, e) => ({ cwd: e.cwd }))
  on('command.register', () => ({ value: { command: 'tooktak' } }))
  on('tool.register', (_, e) => ({ value: { tool: `mcp__tooktak__${e.name}` } }))
  on('ui.open', () => ({ value: { isPlaced: true } }))
  on('command.run', () => ({ text: '' }))
  on('prompt.submit', (_, e) => {
    seen.prompts += 1

    return { text: e.text }
  })
  on('fs.exists', () => ({ value: seen.exists }))
  on('fs.list', () => ({ value: [] }))
  on('process.run', (_, e) => {
    if (e.argv[0] !== 'tooktak') {
      seen.opened.push([...e.argv])

      return ok('')
    }
    if (seen.noCli) throw new Error('ENOENT: Executable not found')
    const args = e.argv.slice(BASE.length)
    seen.runs.push([...args])
    if (args[0] === 'list') {
      return ok(
        JSON.stringify({ ok: true, tasks: seen.tasks, problems: seen.problems }),
      )
    }
    if (args[0] === 'show') {
      const found = seen.tasks.find(one => String(one.id) === args[1])

      return ok(
        found === undefined
          ? '{"ok":false,"error":{"kind":"TaskNotFound","message":"없음"}}'
          : JSON.stringify({
              ok: true,
              task: { detail: '', source_text: null, ...found },
              problems: [],
            }),
      )
    }
    if (seen.failEdit !== undefined) {
      const error = seen.failEdit
      delete seen.failEdit

      return ok(JSON.stringify({ ok: false, error }))
    }

    return ok('{"ok":true,"task":{"id":1},"problems":[]}')
  })

  return seen
}

type Shown = { text?: string } | undefined

const edits = (seen: World): string[][] =>
  seen.runs.filter(args => args[0] === 'edit')

const texts = (found: readonly Shown[]): string[] =>
  found.map(one => one?.text ?? '')

test('/tooktak이 패널을 열고 목록을 명령이 돌려준 순서대로 보여 줌', READY, async ($, on) => {
  const seen = world(on, [task(3, 1), task(1, 2), task(2, 3)])

  await $.session.start(START)
  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  expect(seen.runs).toEqual([['list']])
  const rows = await ui.findAll({ type: 'Button', text: /^#\d+ / })
  expect(texts(rows)).toEqual(['#3 할 일 3', '#1 할 일 1', '#2 할 일 2'])
  await ui.unmount()
})

test('한 줄에 마감일, 기한 지남, 상태를 보여 주고 todo는 생략함', READY, async ($, on) => {
  world(on, [
    task(1, 1, { due: '2026-12-01', overdue: true, status: 'doing' }),
    task(2, 2, { due: '2026-12-11T14:00:00+09:00' }),
    task(3, 3),
  ])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  const notes = texts(await ui.findAll({ type: 'Text', text: /마감|진행 중/ }))
  expect(notes).toEqual([
    '마감 2026-12-01 · 기한 지남 · 진행 중',
    '마감 2026-12-11 14:00',
  ])
  await ui.unmount()
})

test('50개를 보여 주고 더 보기로 50개씩 늘림', READY, async ($, on) => {
  world(
    on,
    Array.from({ length: 120 }, (_, i) => task(i + 1, i + 1)),
  )

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  expect(await ui.findAll({ type: 'Button', text: /^#\d+ / })).toHaveLength(50)
  expect((await ui.find({ key: 'more' }))?.text).toContain('70')
  await ui.press({ key: 'more' })
  expect(await ui.findAll({ type: 'Button', text: /^#\d+ / })).toHaveLength(100)
  await ui.press({ key: 'more' })
  expect(await ui.findAll({ type: 'Button', text: /^#\d+ / })).toHaveLength(120)
  expect(await ui.find({ key: 'more' })).toBeUndefined()
  await ui.unmount()
})

test('할 일 500개: 50개만 먼저 그리고 더 보기로 전부 봄', READY, async ($, on) => {
  const seen = world(
    on,
    Array.from({ length: 500 }, (_, i) => task(i + 1, i + 1)),
  )

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  // 패널을 여는 데 드는 명령은 list 한 번뿐임.
  expect(seen.runs).toEqual([['list']])
  expect(await ui.findAll({ type: 'Button', text: /^#\d+ / })).toHaveLength(50)
  for (let page = 0; page < 9; page += 1) await ui.press({ key: 'more' })
  expect(await ui.findAll({ type: 'Button', text: /^#\d+ / })).toHaveLength(500)
  expect(await ui.find({ key: 'done-500' })).toBeDefined()
  expect(await ui.find({ key: 'more' })).toBeUndefined()
  await ui.unmount()
})

test('목록이 비면 안내를 보여 줌', READY, async ($, on) => {
  world(on)

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  expect(await ui.find({ type: 'Text', text: '할 일이 없음' })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /던지면/ })).toBeDefined()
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
    task(2, 2, { title: '원본', file: 'tasks/0002.md' }),
    task(2, 3, { title: '사본', file: 'tasks/copy.md' }),
    task(4, 4),
  ])
  seen.problems = [
    { kind: 'duplicate_id', file: 'tasks/0002.md', message: '번호 2인 할 일이 여러 개임' },
    { kind: 'duplicate_id', file: 'tasks/copy.md', message: '번호 2인 할 일이 여러 개임' },
  ]

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  expect(await ui.find({ type: 'Text', text: '#2 원본 (번호 중복)' })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: '#2 사본 (번호 중복)' })).toBeDefined()
  expect(await ui.find({ key: 'done-2' })).toBeUndefined()
  expect(await ui.find({ key: 'open-2' })).toBeUndefined()
  expect(await ui.find({ key: 'up-2' })).toBeUndefined()
  expect(await ui.find({ key: 'down-2' })).toBeUndefined()
  expect(await ui.find({ key: 'first-2' })).toBeUndefined()
  // 번호가 하나뿐인 할 일의 동작은 그대로 둠.
  expect(await ui.find({ key: 'done-1' })).toBeDefined()
  expect(await ui.find({ key: 'done-4' })).toBeDefined()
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
  const ui = await $.ui.mount(PANE)

  expect(await ui.find({ type: 'Text', text: /문제가 있는 파일 2개/ })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /첨부 파일이 없음: a\.png/ })).toBeDefined()
  expect(await ui.find({ key: 'done-1' })).toBeDefined()
  await ui.unmount()
})

test('동작 도중에 바깥에서 목록이 바뀌면 명령을 그대로 실행하고 최신 상태를 보여 줌', READY, async ($, on) => {
  const seen = world(on, [task(5, 1), task(6, 2), task(7, 3)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  seen.runs.length = 0
  // 패널이 다시 읽기 전에 터미널에서 5번을 지우고 8번을 맨 앞에 넣음.
  seen.tasks = [task(8, 1, { title: '밖에서 추가' }), task(7, 2), task(6, 3)]
  await ui.press({ key: 'up-7' })

  // 순서를 다시 계산하는 것은 코어이고, 패널은 결과를 다시 읽기만 함.
  expect(seen.runs).toEqual([['edit', '7', '--order=2'], ['list']])
  expect(await ui.find({ type: 'Button', text: '#8 밖에서 추가' })).toBeDefined()
  expect(await ui.find({ key: 'done-5' })).toBeUndefined()
  expect(await ui.find({ key: 'up-8' })).toBeUndefined()
  expect(await ui.find({ key: 'up-7' })).toBeDefined()
  await ui.unmount()
})

test('번호가 중복된 할 일의 동작이 거부되면 원인을 보여 줌', READY, async ($, on) => {
  const seen = world(on, [task(1, 1), task(2, 2)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  // 패널이 다시 읽기 전에 바깥에서 2번의 사본이 생김.
  seen.failEdit = {
    kind: 'DuplicateId',
    message: '번호 2인 할 일이 여러 개여서 처리할 수 없음',
  }
  seen.tasks = [task(1, 1), task(2, 2), task(2, 3, { file: 'tasks/copy.md' })]
  await ui.press({ key: 'done-2' })

  expect(await ui.find({ type: 'Text', text: /여러 개여서 처리할 수 없음/ })).toBeDefined()
  expect(await ui.find({ key: 'undo' })).toBeUndefined()
  expect(await ui.find({ key: 'done-2' })).toBeUndefined()
  await ui.unmount()
})

test('저장 폴더를 지정하지 않았으면 원인과 지정하는 방법만 보여 줌', async ($, on) => {
  const seen = world(on, [task(1, 1)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)

  expect(await ui.find({ type: 'Text', text: /저장 폴더를 지정하지 않음/ })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /\/tooktak store <경로>/ })).toBeDefined()
  expect(await ui.findAll({ type: 'Button' })).toEqual([])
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
  const ui = await $.ui.mount(PANE)
  expect(await ui.findAll({ type: 'Button' })).toEqual([])

  seen.exists = true
  await seen.clock.advance(2000)

  expect(await ui.find({ type: 'Button', key: 'done-1' })).toBeDefined()
  await ui.unmount()
})

test('완료: status를 done으로 바꾸고 목록을 다시 읽음', READY, async ($, on) => {
  const seen = world(on, [task(1, 1), task(2, 2)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  seen.runs.length = 0
  await ui.press({ key: 'done-2' })

  expect(seen.runs).toEqual([['edit', '2', '--status=done'], ['list']])
  expect(seen.prompts).toBe(0)
  await ui.unmount()
})

test('위로, 아래로, 맨 앞으로: 표의 명령을 실행함', READY, async ($, on) => {
  const seen = world(on, [task(5, 1), task(6, 2), task(7, 4)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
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
  const ui = await $.ui.mount(PANE)

  expect(await ui.find({ key: 'up-5' })).toBeUndefined()
  expect(await ui.find({ key: 'first-5' })).toBeUndefined()
  expect(await ui.find({ key: 'down-5' })).toBeDefined()
  expect(await ui.find({ key: 'up-6' })).toBeDefined()
  expect(await ui.find({ key: 'down-7' })).toBeUndefined()
  expect(await ui.find({ key: 'first-7' })).toBeDefined()
  await ui.unmount()
})

test('이웃과 순서가 같을 때: 위로는 같은 값을 다시 지정하고 아래로는 한 칸 뒤를 지정함', READY, async ($, on) => {
  const seen = world(on, [task(5, 2), task(6, 2), task(7, 2)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  await ui.press({ key: 'up-6' })
  await ui.press({ key: 'down-6' })

  expect(edits(seen)).toEqual([
    ['edit', '6', '--order=2'],
    ['edit', '6', '--order=3'],
  ])
  await ui.unmount()
})

test('동작이 실패하면 목록을 다시 읽고 원인을 보여 줌', READY, async ($, on) => {
  const seen = world(on, [task(1, 1), task(2, 2)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  seen.runs.length = 0
  seen.failEdit = { kind: 'TaskNotFound', message: '번호 2인 할 일이 없음' }
  seen.tasks = [task(1, 1)]
  await ui.press({ key: 'done-2' })

  expect(seen.runs).toEqual([['edit', '2', '--status=done'], ['list']])
  expect(await ui.find({ type: 'Text', text: /번호 2인 할 일이 없음/ })).toBeDefined()
  expect(await ui.find({ key: 'done-2' })).toBeUndefined()
  expect(await ui.find({ key: 'undo' })).toBeUndefined()

  await ui.press({ key: 'done-1' })
  expect(await ui.find({ type: 'Text', text: /번호 2인 할 일이 없음/ })).toBeUndefined()
  await ui.unmount()
})

test('완료 되돌리기: 이전 상태와 순서로 되돌림', READY, async ($, on) => {
  const seen = world(on, [task(1, 1), task(2, 2, { status: 'doing' })])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  await ui.press({ key: 'done-2' })
  seen.tasks = [task(1, 1)]

  expect(await ui.find({ type: 'Text', text: '#2 할 일 2 완료함' })).toBeDefined()
  await ui.press({ key: 'undo' })

  expect(edits(seen)).toEqual([
    ['edit', '2', '--status=done'],
    ['edit', '2', '--status=doing', '--order=2'],
  ])
  expect(await ui.find({ key: 'undo' })).toBeUndefined()
  await ui.unmount()
})

test('완료 되돌리기: 다른 할 일을 완료하면 새 항목으로 바뀜', READY, async ($, on) => {
  world(on, [task(1, 1), task(2, 2)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  await ui.press({ key: 'done-1' })
  await ui.press({ key: 'done-2' })

  expect(await ui.find({ type: 'Text', text: /#1 .*완료함/ })).toBeUndefined()
  expect(await ui.find({ type: 'Text', text: '#2 할 일 2 완료함' })).toBeDefined()
  await ui.unmount()
})

test('완료 되돌리기: 30초가 지나면 치움', READY, async ($, on) => {
  const { clock } = world(on, [task(1, 1), task(2, 2)])

  await $.session.start(START)
  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  await ui.press({ key: 'done-1' })

  await clock.advance(28_000)
  expect(await ui.find({ key: 'undo' })).toBeDefined()
  await clock.advance(4_000)
  expect(await ui.find({ key: 'undo' })).toBeUndefined()
  await ui.unmount()
})

test('패널을 연 뒤 2초마다 목록을 다시 읽어 바깥의 변경을 반영함', READY, async ($, on) => {
  const seen = world(on, [task(1, 1)])
  const { clock } = seen

  await $.session.start(START)
  await clock.advance(6_000)
  expect(seen.runs).toEqual([])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  seen.runs.length = 0
  seen.tasks = [task(1, 1), task(2, 2, { title: '밖에서 추가' })]
  await clock.advance(4_000)

  expect(seen.runs).toEqual([['list'], ['list']])
  expect(await ui.find({ type: 'Button', text: '#2 밖에서 추가' })).toBeDefined()
  await ui.unmount()
})

test('다시 읽은 내용이 같으면 상태를 쓰지 않음', READY, async ($, on) => {
  const { clock } = world(on, [task(1, 1)])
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
  const ui = await $.ui.mount(PANE)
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
  expect(await ui.find({ key: 'done-1' })).toBeUndefined()
  expect(seen.prompts).toBe(0)

  await ui.press({ key: 'back' })
  expect(await ui.find({ key: 'done-1' })).toBeDefined()
  await ui.unmount()
})

test('상세 보기 중인 할 일이 없어지면 목록으로 돌아감', READY, async ($, on) => {
  const seen = world(on, [task(1, 1), task(3, 2)])
  const { clock } = seen

  await $.session.start(START)
  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  await ui.press({ key: 'open-3' })
  expect(await ui.find({ key: 'back' })).toBeDefined()

  seen.tasks = [task(1, 1)]
  await clock.advance(2_000)

  expect(await ui.find({ key: 'back' })).toBeUndefined()
  expect(await ui.find({ key: 'done-1' })).toBeDefined()
  await ui.unmount()
})

test('add 도구가 끝나면 열린 패널의 목록을 바로 다시 읽음', READY, async ($, on) => {
  const seen = world(on, [task(1, 1)])

  await $.command.run(OPEN)
  const ui = await $.ui.mount(PANE)
  seen.runs.length = 0
  seen.tasks = [task(1, 1), task(2, 2)]
  await $.tool.run({ tool: 'mcp__tooktak__add', tool_use_id: 't', title: '할 일 2' })

  expect(seen.runs).toEqual([['add', '--', '할 일 2'], ['list']])
  expect(await ui.find({ key: 'done-2' })).toBeDefined()
  await ui.unmount()
})

test('목록과 상세 보기가 모든 화면 종류에서 그려짐', READY, async ($, on) => {
  world(on, [
    task(1, 1, { due: '2026-12-01', overdue: true }),
    task(2, 2, {
      links: ['https://example.com/a'],
      attachments: [{ path: 'attachments/0002/a.png', exists: true }],
    }),
  ])

  await $.command.run(OPEN)
  for (const surface of ['terminal', 'desktop', 'vscode', 'mobile'] as const) {
    const ui = await $.ui.mount({ ...PANE, surface })
    expect(await ui.find({ key: 'done-1' })).toBeDefined()
    await ui.press({ key: 'open-2' })
    expect(await ui.find({ key: 'file-0' })).toBeDefined()
    await ui.press({ key: 'back' })
    await ui.unmount()
  }
})
