import { expect, mock, test } from 'claude-code/testing'
import type { On } from 'claude-code'

import { resolvePath } from './commands'

const READY = { options: { store: '/s', bin: 'tooktak' } }

// 사람이 입력란에 `/tooktak <args>`를 쳐서 보낸 명령.
const command = (args: string) =>
  ({
    command: 'tooktak',
    args,
    origin: { kind: 'composer' },
    presentation: { isFullscreen: false, columns: 80 },
  }) as const

type World = {
  /** 있는 폴더. `mkdir`이 여기에 더함. */
  dirs: Set<string>
  /** `$.config.set`이 받은 값. */
  sets: { key: string; value: unknown }[]
  /** `tooktak`과 `mkdir`에 넘긴 인자. */
  runs: string[][]
  asked: string[]
  /** 폴더를 만들지 묻는 질문의 답. `undefined`면 질문을 닫음. */
  answer: string | undefined
  denySet?: string
  opened: number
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

// 플러그인 아래에는 아무것도 없으므로 여기의 훅이 엔진의 역할을 대신함.
const world = (on: On, dirs: string[] = ['/s']): World => {
  const seen: World = {
    dirs: new Set(dirs),
    sets: [],
    runs: [],
    asked: [],
    answer: '만들기',
    opened: 0,
  }

  mock.clock(on)
  mock.env(on, { HOME: '/Users/me' })
  on('command.run', () => ({ text: '' }))
  on('ui.open', () => {
    seen.opened += 1

    return { value: { isPlaced: true } }
  })
  on('session.cwd', () => ({ value: '/work/project' }))
  // `$.ui.ask`는 AskUserQuestion 도구 호출로 내려옴.
  on('tool.call', { tool: 'AskUserQuestion' }, (_, e) => {
    const question = e.questions[0]?.question ?? ''
    seen.asked.push(question)
    if (seen.answer === undefined) return { deny: 'dismissed' }

    return {
      result: { questions: e.questions, answers: { [question]: seen.answer } },
    }
  })
  on('config.set', (_, e) => {
    if (seen.denySet !== undefined) return { deny: seen.denySet }
    seen.sets.push({ key: e.key, value: e.value })

    return { value: e.value }
  })
  on('fs.exists', (_, e) => ({ value: seen.dirs.has(e.path) }))
  on('process.run', (_, e) => {
    seen.runs.push([...e.argv])
    if (e.argv[0] === 'mkdir') {
      seen.dirs.add(e.argv[e.argv.length - 1] ?? '')

      return ok('')
    }

    return ok('{"ok":true,"tasks":[],"problems":[]}')
  })

  return seen
}

test('resolvePath: ~와 상대 경로를 절대 경로로 바꿈', () => {
  const at = { home: '/Users/me', cwd: '/work/project' }

  expect(resolvePath('/data/tooktak/', at)).toBe('/data/tooktak')
  expect(resolvePath('~', at)).toBe('/Users/me')
  expect(resolvePath('~/Documents/할 일', at)).toBe('/Users/me/Documents/할 일')
  expect(resolvePath('todo', at)).toBe('/work/project/todo')
  expect(resolvePath('./a/../b//c/', at)).toBe('/work/project/b/c')
  expect(resolvePath('../../../..', at)).toBe('/')
  expect(resolvePath('"~/My Tasks"', at)).toBe('/Users/me/My Tasks')
})

test('resolvePath: 기준을 모르면 바꾸지 못함', () => {
  expect(resolvePath('~/a', { cwd: '/w' })).toBeUndefined()
  expect(resolvePath('a', { home: '/h' })).toBeUndefined()
})

test('/tooktak store: 경로 없이 실행하면 지금 값을 알려 줌', READY, async ($, on) => {
  const seen = world(on)

  const ran = await $.command.run(command('store'))

  expect(ran.text).toContain('/s')
  expect(seen.sets).toEqual([])
  expect(seen.opened).toBe(0)
})

test('/tooktak store: 지정하지 않았으면 지정하는 방법을 알려 줌', async ($, on) => {
  world(on)

  const ran = await $.command.run(command('store'))

  expect(ran.text).toContain('지정하지 않')
  expect(ran.text).toContain('/tooktak store <경로>')
})

test('/tooktak store: 있는 폴더를 지정하면 설정에 저장함', async ($, on) => {
  const seen = world(on, ['/data/tooktak'])

  const ran = await $.command.run(command('store /data/tooktak/'))

  expect(seen.sets).toEqual([{ key: 'tooktak.store', value: '/data/tooktak' }])
  expect(seen.asked).toEqual([])
  expect(seen.runs.filter(args => args[0] === 'mkdir')).toEqual([])
  expect(ran.text).toContain('/data/tooktak')
})

test('/tooktak store: ~와 상대 경로를 절대 경로로 바꿔 저장함', async ($, on) => {
  const seen = world(on, ['/Users/me/Documents/tooktak', '/work/project/todo'])

  await $.command.run(command('store ~/Documents/tooktak'))
  await $.command.run(command('store todo'))

  expect(seen.sets).toEqual([
    { key: 'tooktak.store', value: '/Users/me/Documents/tooktak' },
    { key: 'tooktak.store', value: '/work/project/todo' },
  ])
})

test('/tooktak store: 없는 폴더는 묻고 동의하면 만듦', async ($, on) => {
  const seen = world(on, [])

  const ran = await $.command.run(command('store /data/new'))

  expect(seen.asked).toHaveLength(1)
  expect(seen.asked[0]).toContain('/data/new')
  expect(seen.runs.filter(args => args[0] === 'mkdir')).toEqual([
    ['mkdir', '-p', '/data/new'],
  ])
  expect(seen.sets).toEqual([{ key: 'tooktak.store', value: '/data/new' }])
  expect(ran.text).toContain('/data/new')
})

test('/tooktak store: 거절하면 아무것도 만들지 않고 저장하지 않음', async ($, on) => {
  const seen = world(on, [])
  seen.answer = '취소'

  const ran = await $.command.run(command('store /data/new'))

  expect(seen.runs).toEqual([])
  expect(seen.sets).toEqual([])
  expect(ran.text).toContain('지정하지 않았습니다')
})

test('/tooktak store: 질문을 닫아도 아무것도 만들지 않음', async ($, on) => {
  const seen = world(on, [])
  seen.answer = undefined

  await $.command.run(command('store /data/new'))

  expect(seen.runs).toEqual([])
  expect(seen.sets).toEqual([])
})

test('/tooktak store: 설정을 쓸 수 없으면 이유와 직접 넣는 방법을 알려 줌', async ($, on) => {
  const seen = world(on, ['/data/tooktak'])
  seen.denySet = '조직 정책이 막음'

  const ran = await $.command.run(command('store /data/tooktak'))

  expect(ran.text).toContain('조직 정책이 막음')
  expect(ran.text).toContain('플러그인 설정')
})

test('/tooktak: 모르는 하위 명령에는 사용법을 알려 줌', READY, async ($, on) => {
  const seen = world(on)

  const ran = await $.command.run(command('purge 3'))

  expect(ran.text).toContain('/tooktak store <경로>')
  expect(seen.opened).toBe(0)
})

test('/tooktak: 인자가 없으면 패널을 엶', READY, async ($, on) => {
  const seen = world(on)

  await $.command.run(command(''))

  expect(seen.opened).toBe(1)
})
