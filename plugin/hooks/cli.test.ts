import { expect, test } from 'claude-code/testing'

import { connection, readConfig, run } from './cli'
import type { CliHost } from './cli'

type Call = { argv: readonly string[]; stdin?: string }

type Fake = {
  host: CliHost
  calls: Call[]
}

const fake = (answer: {
  exists?: boolean
  stdout?: string
  stderr?: string
  exitCode?: number
  throws?: string
}): Fake => {
  const calls: Call[] = []

  return {
    calls,
    host: {
      fs: { exists: async () => answer.exists ?? true },
      process: {
        run: async (argv, init) => {
          calls.push(
            init?.stdin === undefined ? { argv } : { argv, stdin: init.stdin },
          )
          if (answer.throws !== undefined) throw new Error(answer.throws)

          return {
            exitCode: answer.exitCode ?? 0,
            stdout: answer.stdout ?? '',
            stderr: answer.stderr ?? '',
          }
        },
      },
    },
  }
}

const CONFIG = { store: '/data/tooktak', bin: 'tooktak' }

test('readConfig: 빈 값은 기본값으로 채움', () => {
  expect(readConfig({})).toEqual({ store: '', bin: 'tooktak' })
  expect(readConfig({ store: ' /s ', bin: ' /usr/local/bin/tooktak ' })).toEqual(
    { store: '/s', bin: '/usr/local/bin/tooktak' },
  )
  expect(readConfig({ store: '/s', bin: '  ' })).toEqual({
    store: '/s',
    bin: 'tooktak',
  })
})

test('run: --store와 --json을 항상 붙임', async () => {
  const { host, calls } = fake({ stdout: '{"ok":true,"tasks":[],"problems":[]}' })

  await run(host, CONFIG, ['list', '--all'])

  expect(calls).toEqual([
    { argv: ['tooktak', '--store', '/data/tooktak', '--json', 'list', '--all'] },
  ])
})

test('run: 성공 JSON에서 ok를 뺀 나머지를 돌려줌', async () => {
  const { host } = fake({
    stdout: '{"ok":true,"tasks":[{"id":1,"title":"우유"}],"problems":[]}\n',
  })

  expect(await run(host, CONFIG, ['list'])).toEqual({
    ok: true,
    data: { tasks: [{ id: 1, title: '우유' }], problems: [] },
  })
})

test('run: 실패 JSON의 kind와 message를 그대로 전달함', async () => {
  const { host } = fake({
    exitCode: 1,
    stdout:
      '{"ok":false,"error":{"kind":"TaskNotFound","message":"번호 7인 할 일이 없음"}}',
  })

  expect(await run(host, CONFIG, ['show', '7'])).toEqual({
    ok: false,
    error: { kind: 'TaskNotFound', message: '번호 7인 할 일이 없음' },
  })
})

test('run: 표준 입력을 바이트 그대로 넘김', async () => {
  const { host, calls } = fake({ stdout: '{"ok":true,"task":{"id":1}}' })
  const text = '[Web발신]\n  반품 접수 완료 \n'

  await run(host, CONFIG, ['add', '--source-file=-', '--', '택배 반품'], text)

  expect(calls[0]?.stdin).toBe(text)
})

test('run: store가 비어 있으면 명령을 실행하지 않음', async () => {
  const { host, calls } = fake({})
  const out = await run(host, { store: '', bin: 'tooktak' }, ['list'])

  expect(out.ok).toBe(false)
  expect(out.ok ? '' : out.error.kind).toBe('StoreNotSet')
  expect(calls).toEqual([])
})

test('run: 저장 폴더가 없으면 명령을 실행하지 않음', async () => {
  const { host, calls } = fake({ exists: false })
  const out = await run(host, CONFIG, ['list'])

  expect(out.ok ? '' : out.error.kind).toBe('StoreUnavailable')
  expect(calls).toEqual([])
})

test('run: 실행 파일을 실행할 수 없으면 CliUnavailable', async () => {
  const { host } = fake({ throws: 'ENOENT: Executable not found in $PATH' })
  const out = await run(host, CONFIG, ['list'])

  expect(out.ok ? '' : out.error.kind).toBe('CliUnavailable')
  expect(out.ok ? '' : out.error.message).toContain('ENOENT')
})

test('run: JSON이 아닌 출력은 UnexpectedOutput', async () => {
  const { host } = fake({
    exitCode: 2,
    stdout: '',
    stderr: "error: unexpected argument '--nope' found",
  })
  const out = await run(host, CONFIG, ['list', '--nope'])

  expect(out.ok ? '' : out.error.kind).toBe('UnexpectedOutput')
  expect(out.ok ? '' : out.error.message).toContain('--nope')
})

test('connection: 네 값을 조건대로 판단함', async () => {
  expect(await connection(fake({}).host, { store: '', bin: 'tooktak' })).toBe(
    'not_set',
  )
  expect(await connection(fake({ exists: false }).host, CONFIG)).toBe('missing')
  expect(await connection(fake({ throws: 'ENOENT' }).host, CONFIG)).toBe(
    'no_cli',
  )
  expect(await connection(fake({ exitCode: 127 }).host, CONFIG)).toBe('no_cli')

  const ready = fake({ stdout: 'tooktak 0.1.0\n' })
  expect(await connection(ready.host, CONFIG)).toBe('ready')
  expect(ready.calls).toEqual([{ argv: ['tooktak', '--version'] }])
})
