// 패널 테스트가 함께 쓰는 가짜 엔진과 가짜 `tooktak`.
import { mock } from 'claude-code/testing'
import type { On } from 'claude-code'

export const READY = { options: { store: '/s', bin: 'tooktak' } }
export const BASE = ['tooktak', '--store', '/s', '--json']
export const START = { cwd: '/', surface: 'desktop', isInteractive: true } as const
export const PANE = {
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

/** 테스트의 지금: 2026-12-06 12:00 (한국 시각). */
export const NOW = Date.parse('2026-12-06T12:00:00+09:00')

/** 표를 hooks 모듈이 직접 그리는 화면. 순서 버튼이 여기에 나옴. */
export const PLAIN = { ...PANE, surface: 'vscode' } as const

// 사람이 입력란에 `/tooktak`을 쳐서 보낸 명령.
export const OPEN = {
  command: 'tooktak',
  args: '',
  origin: { kind: 'composer' },
  presentation: { isFullscreen: false, columns: 80 },
} as const

export type Task = Record<string, unknown> & { id: number; order: number | null }

export const task = (id: number, order: number, more: Record<string, unknown> = {}): Task => ({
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

export type World = {
  /** `tooktak`에 넘긴 인자에서 공통 부분을 뺀 나머지. */
  runs: string[][]
  tasks: Task[]
  problems: Record<string, unknown>[]
  /** `list`와 `sync status`가 돌려주는 `sync`. 없으면 연결하지 않은 저장 폴더. */
  sync?: Record<string, unknown>
  /** `tooktak sync ...`에 넘긴 인자. `runs`에는 넣지 않음. */
  syncs: string[][]
  /** `tooktak sync`가 이 오류로 실패함. */
  failSync?: { kind: string; message: string }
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
export const world = (on: On, tasks: Task[] = []): World => {
  const seen: World = {
    runs: [],
    tasks,
    problems: [],
    syncs: [],
    exists: true,
    noCli: false,
    prompts: 0,
    opened: [],
    clock: mock.clock(on, { now: NOW }),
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
    const sync = seen.sync ?? { connected: false, conflicts: 0 }
    if (args[0] === 'sync') {
      seen.syncs.push([...args])
      if (args[1] === 'status') return ok(JSON.stringify({ ok: true, sync }))

      return ok(
        JSON.stringify(
          seen.failSync === undefined
            ? { ok: true, sync: {}, reconciled: [], problems: [] }
            : { ok: false, error: seen.failSync },
        ),
      )
    }
    seen.runs.push([...args])
    if (args[0] === 'list') {
      return ok(
        JSON.stringify({
          ok: true,
          tasks: seen.tasks,
          problems: seen.problems,
          sync,
        }),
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

export type Shown = { text?: string } | undefined

export const edits = (seen: World): string[][] =>
  seen.runs.filter(args => args[0] === 'edit')

export const texts = (found: readonly Shown[]): string[] =>
  found.map(one => one?.text ?? '')

