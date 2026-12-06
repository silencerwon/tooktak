import { expect, mock, test } from 'claude-code/testing'
import type { On } from 'claude-code'

import { guide } from './cli'
import { TOOLS } from './tools'

const READY = { options: { store: '/s', bin: 'tooktak' } }
const BASE = ['tooktak', '--store', '/s', '--json']

// 사람이 입력란에 써서 보낸 프롬프트.
const prompt = (text: string) =>
  ({ text, wait: true, origin: { kind: 'composer' } }) as const

type Run = { argv: readonly string[]; stdin?: string }

type World = {
  runs: Run[]
  registered: Record<string, unknown>[]
  /** `$.fs.write`가 받은 경로. */
  writes: string[]
}

// 플러그인 아래에는 아무것도 없으므로 여기의 훅이 엔진 역할을 대신함.
const world = (
  on: On,
  answer: { stdout?: string; exists?: boolean; throws?: string } = {},
): World => {
  const seen: World = { runs: [], registered: [], writes: [] }

  mock.clock(on)
  on('session.start', (_, e) => ({ cwd: e.cwd }))
  on('tool.register', (_, e) => {
    seen.registered.push(e as unknown as Record<string, unknown>)

    return { value: { tool: `mcp__tooktak__${e.name}` } }
  })
  on('fs.exists', () => ({ value: answer.exists ?? true }))
  on('fs.list', () => ({ value: [] }))
  on('fs.write', (_, e) => {
    seen.writes.push(e.path)

    return { value: undefined }
  })
  on('process.run', (_, e) => {
    const stdin = e.init?.stdin
    seen.runs.push(
      typeof stdin === 'string' ? { argv: e.argv, stdin } : { argv: e.argv },
    )
    if (answer.throws !== undefined) throw new Error(answer.throws)

    return {
      value: {
        exitCode: 0,
        stdout: answer.stdout ?? '{"ok":true,"task":{"id":1,"title":"우유"}}',
        stderr: '',
        isStdoutTruncated: false,
        isStderrTruncated: false,
      },
    }
  })

  return seen
}

const START = { cwd: '/', surface: 'desktop', isInteractive: true } as const

// 도구의 결과는 JSON 글로 돌아옴.
const data = (ran: { result?: unknown }): unknown =>
  typeof ran.result === 'string' ? JSON.parse(ran.result) : ran.result

const failure = (ran: { deny?: string }): unknown =>
  ran.deny === undefined ? undefined : JSON.parse(ran.deny)

test('세션을 시작하면 일곱 도구를 등록하고 영구 삭제 도구는 등록하지 않음', READY, async ($, on) => {
  const seen = world(on)

  await $.session.start(START)

  const byName = Object.fromEntries(seen.registered.map(t => [t.name, t]))
  expect(Object.keys(byName).sort()).toEqual([
    'add',
    'edit',
    'list',
    'remove',
    'restore',
    'show',
    'trash',
  ])
  expect(Object.keys(byName)).not.toContain('purge')
  expect(byName.list?.isDeferred).toBe(false)
  expect(byName.add?.isDeferred).toBe(false)
})

// 설치된 엔진 버전에 따라 등록 이벤트에 `isReadOnly`가 실리지 않으므로 규격에서 확인함.
test('list, show, trash만 읽기 전용으로 선언함', () => {
  const readOnly = TOOLS.filter(spec => spec.isReadOnly === true)

  expect(readOnly.map(spec => spec.name).sort()).toEqual(['list', 'show', 'trash'])
  expect(TOOLS.map(spec => spec.name)).not.toContain('purge')
})

test('list: 입력이 없으면 기본 목록을 읽음', READY, async ($, on) => {
  const seen = world(on, {
    stdout: '{"ok":true,"tasks":[{"id":1,"title":"우유"}],"problems":[]}',
  })

  const ran = await $.tool.run({ tool: 'mcp__tooktak__list', tool_use_id: 't' })

  expect(seen.runs).toEqual([{ argv: [...BASE, 'list'] }])
  expect(data(ran)).toEqual({
    tasks: [{ id: 1, title: '우유' }],
    problems: [],
  })
})

test('결과를 글로 돌려줌', READY, async ($, on) => {
  world(on, { stdout: '{"ok":true,"tasks":[],"problems":[]}' })

  const ran = await $.tool.run({ tool: 'mcp__tooktak__list', tool_use_id: 't' })

  expect(ran.result).toBe('{"tasks":[],"problems":[]}')
})

test('list: 입력을 명령 인자로 바꿈', READY, async ($, on) => {
  const seen = world(on, { stdout: '{"ok":true,"tasks":[],"problems":[]}' })

  await $.tool.run({
    tool: 'mcp__tooktak__list',
    tool_use_id: 't',
    status: ['todo', 'doing'],
    due: 'week',
    all: true,
  })

  expect(seen.runs[0]?.argv).toEqual([
    ...BASE,
    'list',
    '--status=todo',
    '--status=doing',
    '--due=week',
    '--all',
  ])
})

test('list: problems를 결과에 포함함', READY, async ($, on) => {
  const problem = { kind: 'unreadable', file: 'tasks/x.md', message: '깨짐' }
  world(on, {
    stdout: JSON.stringify({ ok: true, tasks: [], problems: [problem] }),
  })

  const ran = await $.tool.run({ tool: 'mcp__tooktak__list', tool_use_id: 't' })

  expect(data(ran)).toEqual({ tasks: [], problems: [problem] })
})

test('add: 입력을 명령 인자로 바꾸고 제목을 맨 뒤에 둠', READY, async ($, on) => {
  const seen = world(on)

  const ran = await $.tool.run({
    tool: 'mcp__tooktak__add',
    tool_use_id: 't',
    title: '-관리비 납부',
    detail: '- 12만 원',
    due: '2026-12-10',
    order: 1,
    status: 'todo',
    links: ['https://example.com/a', 'https://example.com/b'],
    attach: ['/tmp/a.png'],
  })

  expect(seen.runs).toEqual([
    {
      argv: [
        ...BASE,
        'add',
        '--detail=- 12만 원',
        '--due=2026-12-10',
        '--order=1',
        '--status=todo',
        '--link=https://example.com/a',
        '--link=https://example.com/b',
        '--attach=/tmp/a.png',
        '--',
        '-관리비 납부',
      ],
    },
  ])
  expect(data(ran)).toEqual({ task: { id: 1, title: '우유' } })
})

test('add: source_text를 표준 입력으로 고치지 않고 넘김', READY, async ($, on) => {
  const seen = world(on)
  const text = '[Web발신]\n  반품 접수 완료 \n\n'

  await $.tool.run({
    tool: 'mcp__tooktak__add',
    tool_use_id: 't',
    title: '택배 반품',
    source_text: text,
  })

  expect(seen.runs).toEqual([
    {
      argv: [...BASE, 'add', '--source-file=-', '--', '택배 반품'],
      stdin: text,
    },
  ])
})

test('add: source_text가 prompt:<n>이면 보관한 글 전체를 넘김', READY, async ($, on) => {
  const seen = world(on)
  on('prompt.submit', (_, e) => ({ text: e.text }))
  const text = '내일까지 관리비 12만 원 내야 함\n계좌는 문자 참고'

  await $.prompt.submit(prompt(text))
  seen.runs.length = 0
  await $.tool.run({
    tool: 'mcp__tooktak__add',
    tool_use_id: 't',
    title: '관리비 납부',
    source_text: 'prompt:1',
  })

  expect(seen.runs[0]?.stdin).toBe(text)
})

test('add: 없는 prompt 핸들은 UnknownPrompt', READY, async ($, on) => {
  const seen = world(on)

  const ran = await $.tool.run({
    tool: 'mcp__tooktak__add',
    tool_use_id: 't',
    title: '관리비 납부',
    source_text: 'prompt:9',
  })

  expect(failure(ran)).toEqual({
    kind: 'UnknownPrompt',
    message: expect.any(String),
  })
  expect(seen.runs).toEqual([])
})

test('add: 제목이 없으면 명령을 실행하지 않음', READY, async ($, on) => {
  const seen = world(on)

  const ran = await $.tool.run({ tool: 'mcp__tooktak__add', tool_use_id: 't' })

  expect(failure(ran)).toEqual({
    kind: 'InvalidInput',
    message: expect.any(String),
  })
  expect(seen.runs).toEqual([])
})

test('edit: 지정한 항목만 명령 인자로 바꿈', READY, async ($, on) => {
  const seen = world(on)

  await $.tool.run({
    tool: 'mcp__tooktak__edit',
    tool_use_id: 't',
    id: 3,
    title: '치과 예약',
    order: 2,
    status: 'done',
    due: '2026-12-11 14:00',
    add_links: ['https://example.com/a'],
    remove_links: ['https://example.com/b'],
    attach: ['/tmp/a.png'],
    detach: ['old.png'],
  })

  expect(seen.runs[0]?.argv).toEqual([
    ...BASE,
    'edit',
    '3',
    '--title=치과 예약',
    '--order=2',
    '--status=done',
    '--due=2026-12-11 14:00',
    '--link=https://example.com/a',
    '--remove-link=https://example.com/b',
    '--attach=/tmp/a.png',
    '--detach=old.png',
  ])
})

test('edit: due가 null이면 --no-due, source_text가 null이면 --no-source-text', READY, async ($, on) => {
  const seen = world(on)

  await $.tool.run({
    tool: 'mcp__tooktak__edit',
    tool_use_id: 't',
    id: 3,
    due: null,
    source_text: null,
  })

  expect(seen.runs).toEqual([
    { argv: [...BASE, 'edit', '3', '--no-due', '--no-source-text'] },
  ])
})

test('edit: source_text 글은 표준 입력으로 넘김', READY, async ($, on) => {
  const seen = world(on)

  await $.tool.run({
    tool: 'mcp__tooktak__edit',
    tool_use_id: 't',
    id: 3,
    source_text: '원문 그대로',
  })

  expect(seen.runs).toEqual([
    { argv: [...BASE, 'edit', '3', '--source-file=-'], stdin: '원문 그대로' },
  ])
})

test('list: search를 --search 한 덩어리로 넘김', READY, async ($, on) => {
  const seen = world(on, { stdout: '{"ok":true,"tasks":[],"problems":[]}' })

  await $.tool.run({
    tool: 'mcp__tooktak__list',
    tool_use_id: 't',
    search: '-관리비 납부',
    all: true,
  })

  expect(seen.runs[0]?.argv).toEqual([
    ...BASE,
    'list',
    '--all',
    '--search=-관리비 납부',
  ])
})

test('show: 번호로 show를 실행하고 task를 돌려줌', READY, async ($, on) => {
  const seen = world(on, {
    stdout:
      '{"ok":true,"task":{"id":3,"title":"정산","detail":"상세","source_text":"원문"},"problems":[]}',
  })

  const ran = await $.tool.run({ tool: 'mcp__tooktak__show', tool_use_id: 't', id: 3 })

  expect(seen.runs).toEqual([{ argv: [...BASE, 'show', '3'] }])
  expect(data(ran)).toEqual({
    task: { id: 3, title: '정산', detail: '상세', source_text: '원문' },
    problems: [],
  })
})

test('remove: rm을 실행함', READY, async ($, on) => {
  const seen = world(on)

  const ran = await $.tool.run({ tool: 'mcp__tooktak__remove', tool_use_id: 't', id: 1 })

  expect(seen.runs).toEqual([{ argv: [...BASE, 'rm', '1'] }])
  expect(data(ran)).toEqual({ task: { id: 1, title: '우유' } })
})

test('restore: restore를 실행함', READY, async ($, on) => {
  const seen = world(on)

  await $.tool.run({ tool: 'mcp__tooktak__restore', tool_use_id: 't', id: 1 })

  expect(seen.runs).toEqual([{ argv: [...BASE, 'restore', '1'] }])
})

test('trash: 입력이 없으면 trash를, search가 있으면 --search를 붙여 실행함', READY, async ($, on) => {
  const seen = world(on, { stdout: '{"ok":true,"tasks":[],"problems":[]}' })

  await $.tool.run({ tool: 'mcp__tooktak__trash', tool_use_id: 't' })
  await $.tool.run({ tool: 'mcp__tooktak__trash', tool_use_id: 't', search: '치과' })

  expect(seen.runs.map(ran => ran.argv)).toEqual([
    [...BASE, 'trash'],
    [...BASE, 'trash', '--search=치과'],
  ])
})

test('show, remove, restore: 번호가 없거나 정수가 아니면 명령을 실행하지 않음', READY, async ($, on) => {
  const seen = world(on)

  for (const tool of ['show', 'remove', 'restore'] as const) {
    const none = await $.tool.run({ tool: `mcp__tooktak__${tool}`, tool_use_id: 't' })
    const text = await $.tool.run({
      tool: `mcp__tooktak__${tool}`,
      tool_use_id: 't',
      id: '1 --yes',
    })

    expect((failure(none) as { kind: string }).kind).toBe('InvalidInput')
    expect((failure(text) as { kind: string }).kind).toBe('InvalidInput')
  }
  expect(seen.runs).toEqual([])
})

test('명령이 실패하면 kind와 message를 오류로 돌려줌', READY, async ($, on) => {
  world(on, {
    stdout:
      '{"ok":false,"error":{"kind":"TaskNotFound","message":"번호 7인 할 일이 없음"}}',
  })

  const ran = await $.tool.run({
    tool: 'mcp__tooktak__edit',
    tool_use_id: 't',
    id: 7,
    title: '없는 할 일',
  })

  expect(ran.result).toBeUndefined()
  expect(failure(ran)).toEqual({
    kind: 'TaskNotFound',
    message: '번호 7인 할 일이 없음',
  })
})

test('remove, edit: 번호가 중복이면 DuplicateId를 그대로 돌려줌', READY, async ($, on) => {
  const error = {
    kind: 'DuplicateId',
    message: '번호 2인 할 일이 여러 개여서 처리할 수 없음',
  }
  world(on, { stdout: JSON.stringify({ ok: false, error }) })

  const removed = await $.tool.run({
    tool: 'mcp__tooktak__remove',
    tool_use_id: 't',
    id: 2,
  })
  const edited = await $.tool.run({
    tool: 'mcp__tooktak__edit',
    tool_use_id: 'u',
    id: 2,
    status: 'done',
  })

  expect(removed.result).toBeUndefined()
  expect(failure(removed)).toEqual(error)
  expect(failure(edited)).toEqual(error)
})

test('show: 없는 첨부 파일의 표시와 problems를 고치지 않고 돌려줌', READY, async ($, on) => {
  const task = {
    id: 3,
    title: '치과 예약',
    attachments: [
      { path: 'attachments/0003/a.png', exists: true },
      { path: 'attachments/0003/lost.png', exists: false },
    ],
  }
  const problems = [
    { kind: 'missing_attachment', file: 'tasks/0003.md', message: '첨부 파일이 없음' },
    { kind: 'duplicate_id', file: 'tasks/copy.md', message: '번호 2인 할 일이 여러 개임' },
  ]
  world(on, { stdout: JSON.stringify({ ok: true, task, problems }) })

  const ran = await $.tool.run({ tool: 'mcp__tooktak__show', tool_use_id: 't', id: 3 })

  expect(data(ran)).toEqual({ task, problems })
})

test('add, edit: 명령이 알린 problems를 결과에 포함함', READY, async ($, on) => {
  const problems = [{ kind: 'unreadable', file: 'tasks/x.md', message: '깨짐' }]
  world(on, {
    stdout: JSON.stringify({ ok: true, task: { id: 1, title: '우유' }, problems }),
  })

  const added = await $.tool.run({
    tool: 'mcp__tooktak__add',
    tool_use_id: 't',
    title: '우유',
  })
  const edited = await $.tool.run({
    tool: 'mcp__tooktak__edit',
    tool_use_id: 'u',
    id: 1,
    title: '두유',
  })

  expect(data(added)).toEqual({ task: { id: 1, title: '우유' }, problems })
  expect(data(edited)).toEqual({ task: { id: 1, title: '우유' }, problems })
})

const said = ({ cause, fix }: { cause: string; fix: string }) => `${cause}. ${fix}`

test('저장 폴더를 지정하지 않았으면 StoreNotSet과 지정하는 방법을 돌려줌', async ($, on) => {
  const seen = world(on)

  const ran = await $.tool.run({ tool: 'mcp__tooktak__list', tool_use_id: 't' })

  expect(failure(ran)).toEqual({
    kind: 'StoreNotSet',
    message: said(guide('not_set', { store: '', bin: 'tooktak' })),
  })
  expect(JSON.stringify(failure(ran))).toContain('/tooktak store <경로>')
  expect(seen.runs).toEqual([])
})

test('저장 폴더가 없으면 StoreUnavailable과 그 경로를 돌려줌', READY, async ($, on) => {
  const seen = world(on, { exists: false })

  const ran = await $.tool.run({ tool: 'mcp__tooktak__list', tool_use_id: 't' })

  expect(failure(ran)).toEqual({
    kind: 'StoreUnavailable',
    message: said(guide('missing', READY.options)),
  })
  expect(JSON.stringify(failure(ran))).toContain('/s')
  expect(seen.runs).toEqual([])
})

test('실행 파일을 실행할 수 없으면 CliUnavailable과 설치 안내를 돌려줌', READY, async ($, on) => {
  world(on, { throws: 'ENOENT: Executable not found' })

  const ran = await $.tool.run({ tool: 'mcp__tooktak__list', tool_use_id: 't' })
  const { cause, fix } = guide('no_cli', READY.options)

  const failed = failure(ran) as { kind: string; message: string }

  expect(failed.kind).toBe('CliUnavailable')
  expect(failed.message).toContain(cause)
  expect(failed.message).toContain(fix)
})

test('연결되지 않았으면 add가 저장 폴더와 파일을 만들지 않음', async ($, on) => {
  const unset = world(on)

  const ran = await $.tool.run({
    tool: 'mcp__tooktak__add',
    tool_use_id: 't',
    title: '우유 사기',
    source_text: '우유 사야 함',
  })

  expect(failure(ran)).toEqual({
    kind: 'StoreNotSet',
    message: expect.any(String),
  })
  expect(unset.runs).toEqual([])
  expect(unset.writes).toEqual([])
})

test('저장 폴더가 없으면 add가 폴더를 만들지 않음', READY, async ($, on) => {
  const seen = world(on, { exists: false })

  const ran = await $.tool.run({
    tool: 'mcp__tooktak__add',
    tool_use_id: 't',
    title: '우유 사기',
  })

  expect(failure(ran)).toEqual({
    kind: 'StoreUnavailable',
    message: expect.any(String),
  })
  expect(seen.runs).toEqual([])
  expect(seen.writes).toEqual([])
})

test('list: 정리 결과(reconciled)와 동기화 상태(sync)를 결과에 포함함', READY, async ($, on) => {
  const reconciled = [
    { kind: 'renumbered', uid: 'u-1', title: '우유', prev_id: 2, id: 3 },
  ]
  const sync = { connected: true, conflicts: 1, last_error: null }
  world(on, {
    stdout: JSON.stringify({ ok: true, tasks: [], problems: [], reconciled, sync }),
  })

  const ran = await $.tool.run({ tool: 'mcp__tooktak__list', tool_use_id: 't' })

  expect(data(ran)).toEqual({ tasks: [], problems: [], reconciled, sync })
})

test('edit: 번호가 바뀐 할 일을 가리키면 새 번호를 알리는 메시지를 그대로 돌려줌', READY, async ($, on) => {
  const error = { kind: 'TaskRenumbered', message: '2번은 3번 "우유"(으)로 바뀜' }
  world(on, { stdout: JSON.stringify({ ok: false, error }) })

  const ran = await $.tool.run({
    tool: 'mcp__tooktak__edit',
    tool_use_id: 't',
    id: 2,
    status: 'done',
  })

  expect(ran).toEqual({ deny: JSON.stringify(error) })
})
