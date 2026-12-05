import { expect, mock, test } from 'claude-code/testing'
import type { On } from 'claude-code'

import {
  clearInbox,
  collect,
  createVault,
  findImage,
  findPrompt,
  keepImage,
  keepPrompt,
} from './pasted'
import type { PastedHost } from './pasted'
import { runTool } from './tools'

const CONFIG = { store: '/s', bin: 'tooktak' }
const READY = { options: CONFIG }
const BASE = ['tooktak', '--store', '/s', '--json']

// 사람이 입력란에 써서 보낸 프롬프트.
const prompt = (text: string) =>
  ({ text, wait: true, origin: { kind: 'composer' } }) as const
const PNG = 'iVBORw0KGgo='

type Entry = { name: string; kind: 'file' | 'dir' | 'other' }

type Fake = {
  host: PastedHost
  runs: (readonly string[])[]
  writes: { path: string; base64: string }[]
  removes: string[]
}

// `$.prompt.media`는 엔진이 직접 답하고 테스트의 훅이 대신할 수 없으므로,
// 이미지가 지나는 경로는 `$` 모양의 가짜로 확인함.
const fake = (
  answer: {
    cliOk?: boolean
    /** `$.fs.write`가 바이트 대신 글을 쓰는 이전 엔진처럼 동작함. */
    isOldEngine?: boolean
    dirs?: Record<string, Entry[]>
    media?: Record<string, { base64?: string; next?: number }[]>
    date?: string
  } = {},
): Fake => {
  const seen: Omit<Fake, 'host'> = { runs: [], writes: [], removes: [] }

  return {
    ...seen,
    host: {
      fs: {
        exists: async path =>
          path === '/s' || answer.dirs?.[path] !== undefined,
        list: async path => answer.dirs?.[path] ?? [],
        write: async (path, data) => {
          seen.writes.push({ path, base64: data.base64 })
        },
        remove: async path => {
          if (answer.isOldEngine === true) throw new TypeError('not a function')
          seen.removes.push(path)
        },
        stat: async () => ({ size: answer.isOldEngine === true ? 15 : 8 }),
      },
      prompt: {
        media: async ({ id, offset }) => {
          const slices = answer.media?.[id] ?? [{ base64: PNG }]
          const slice =
            offset === undefined
              ? slices[0]
              : slices[slices.findIndex(one => one.next === offset) + 1]

          return { mediaType: 'image/png', ...slice }
        },
      },
      process: {
        run: async argv => {
          if (argv[0] === 'date') {
            if (answer.date === undefined) throw new Error('ENOENT')

            return { exitCode: 0, stdout: answer.date, stderr: '' }
          }
          seen.runs.push(argv)

          return answer.cliOk === false
            ? {
                exitCode: 1,
                stdout:
                  '{"ok":false,"error":{"kind":"InvalidDue","message":"마감일을 읽을 수 없음"}}',
                stderr: '',
              }
            : {
                exitCode: 0,
                stdout: '{"ok":true,"task":{"id":1,"title":"우유"}}',
                stderr: '',
              }
        },
      },
    },
  }
}

const image = (id: string, filename?: string) =>
  filename === undefined
    ? { type: 'image', mediaType: 'image/png', id }
    : { type: 'image', mediaType: 'image/png', id, filename }

test('keepPrompt: 핸들이 prompt:1부터 증가하고 글을 그대로 보관함', () => {
  const vault = createVault()
  const text = '  내일까지 관리비 \n납부\n'

  expect(keepPrompt(vault, text)).toBe('prompt:1')
  expect(keepPrompt(vault, '둘째')).toBe('prompt:2')
  expect(findPrompt(vault, 'prompt:1')?.text).toBe(text)
  expect(findPrompt(vault, 'prompt:3')).toBeUndefined()
})

test('keepPrompt: 최근 10개만 보관함', () => {
  const vault = createVault()
  for (let n = 1; n <= 12; n++) keepPrompt(vault, `글 ${n}`)

  expect(findPrompt(vault, 'prompt:2')).toBeUndefined()
  expect(findPrompt(vault, 'prompt:3')?.text).toBe('글 3')
  expect(findPrompt(vault, 'prompt:12')?.text).toBe('글 12')
  expect(keepPrompt(vault, '다음')).toBe('prompt:13')
})

test('keepImage: 핸들이 pasted:1부터 증가하고 이름이 없으면 capture-<n>으로 지음', () => {
  const vault = createVault()

  expect(keepImage(vault, { mediaType: 'image/png', base64: PNG })).toBe(
    'pasted:1',
  )
  expect(
    keepImage(vault, {
      mediaType: 'image/jpeg',
      base64: PNG,
      filename: '../영수증.jpg',
    }),
  ).toBe('pasted:2')
  expect(findImage(vault, 'pasted:1')).toEqual({
    handle: 'pasted:1',
    filename: 'capture-1.png',
    mediaType: 'image/png',
    base64: PNG,
  })
  expect(findImage(vault, 'pasted:2')?.filename).toBe('영수증.jpg')
})

test('keepImage: 최근 10개만 보관함', () => {
  const vault = createVault()
  for (let n = 1; n <= 11; n++) {
    keepImage(vault, { mediaType: 'image/png', base64: PNG })
  }

  expect(findImage(vault, 'pasted:1')).toBeUndefined()
  expect(findImage(vault, 'pasted:11')?.filename).toBe('capture-11.png')
})

test('collect: 글과 이미지를 보관하고 핸들과 오늘 날짜와 요일을 안내함', async () => {
  const vault = createVault()
  const { host } = fake({
    date: '2026-12-06 7\n',
    media: { m1: [{ base64: 'AAAA', next: 3 }, { base64: 'BBBB' }] },
  })

  const note = await collect(host, vault, CONFIG, {
    text: '이거 등록해 줘',
    attachments: [image('m1', '영수증.png'), { type: 'document', id: 'd1' }],
  })

  expect(note).toContain('prompt:1')
  expect(note).toContain('pasted:1 (image/png)')
  expect(note).toContain('2026-12-06 (일요일)')
  expect(findPrompt(vault, 'prompt:1')?.text).toBe('이거 등록해 줘')
  expect(findImage(vault, 'pasted:1')).toEqual({
    handle: 'pasted:1',
    filename: '영수증.png',
    mediaType: 'image/png',
    base64: 'AAAABBBB',
  })
  expect(findImage(vault, 'pasted:2')).toBeUndefined()
})

test('collect: 날짜를 알 수 없거나 이미지를 읽을 수 없어도 글은 보관함', async () => {
  const vault = createVault()
  const { host } = fake({ media: { m1: [{}] } })

  const note = await collect(host, vault, CONFIG, {
    text: '등록',
    attachments: [image('m1')],
  })

  expect(note).toContain('prompt:1')
  expect(note).not.toContain('pasted:')
  expect(note).not.toContain('오늘 날짜')
})

test('collect: 슬래시 명령은 보관하지 않음', async () => {
  const vault = createVault()
  const { host } = fake()

  expect(
    await collect(host, vault, CONFIG, {
      text: '/tooktak',
      command: { name: 'tooktak' },
    }),
  ).toBeUndefined()
  expect(vault.prompts).toEqual([])
})

test('collect: store가 비어 있으면 아무것도 하지 않음', async () => {
  const vault = createVault()
  const { host, runs } = fake({ date: '2026-12-06 7\n' })

  expect(
    await collect(host, vault, { store: '', bin: 'tooktak' }, {
      text: '등록해 줘',
      attachments: [image('m1')],
    }),
  ).toBeUndefined()
  expect(vault.prompts).toEqual([])
  expect(vault.images).toEqual([])
  expect(runs).toEqual([])
})

test('add: pasted:<n>을 .tooktak-inbox에 쓰고 --attach로 넘긴 뒤 지움', async () => {
  const vault = createVault()
  keepImage(vault, { mediaType: 'image/png', base64: PNG, filename: '영수증.png' })
  const { host, runs, writes, removes } = fake()

  const ran = await runTool(host, CONFIG, vault, 'add', {
    title: '영수증 정리',
    attach: ['pasted:1', '/tmp/b.png'],
  })

  const path = '/s/.tooktak-inbox/1/영수증.png'
  expect(writes).toEqual([{ path, base64: PNG }])
  expect(runs).toEqual([
    [
      ...BASE,
      'add',
      `--attach=${path}`,
      '--attach=/tmp/b.png',
      '--',
      '영수증 정리',
    ],
  ])
  expect(removes).toEqual([path, '/s/.tooktak-inbox/1', '/s/.tooktak-inbox'])
  expect(ran).toEqual({ result: { task: { id: 1, title: '우유' } } })
})

test('edit: pasted:<n>도 파일로 바꿔 넘긴 뒤 지움', async () => {
  const vault = createVault()
  keepImage(vault, { mediaType: 'image/png', base64: PNG })
  const { host, runs, removes } = fake()

  await runTool(host, CONFIG, vault, 'edit', { id: 2, attach: ['pasted:1'] })

  const path = '/s/.tooktak-inbox/1/capture-1.png'
  expect(runs).toEqual([[...BASE, 'edit', '2', `--attach=${path}`]])
  expect(removes).toEqual([path, '/s/.tooktak-inbox/1', '/s/.tooktak-inbox'])
})

test('add: 명령이 실패해도 임시 파일을 지움', async () => {
  const vault = createVault()
  keepImage(vault, { mediaType: 'image/png', base64: PNG })
  const { host, removes } = fake({ cliOk: false })

  const ran = await runTool(host, CONFIG, vault, 'add', {
    title: '영수증 정리',
    due: '모레쯤',
    attach: ['pasted:1'],
  })

  expect(ran).toEqual({
    deny: JSON.stringify({ kind: 'InvalidDue', message: '마감일을 읽을 수 없음' }),
  })
  expect(removes).toEqual([
    '/s/.tooktak-inbox/1/capture-1.png',
    '/s/.tooktak-inbox/1',
    '/s/.tooktak-inbox',
  ])
})

test('add: 이미지를 바이트로 쓰지 못하면 명령을 실행하지 않음', async () => {
  const vault = createVault()
  keepImage(vault, { mediaType: 'image/png', base64: PNG })
  const { host, runs } = fake({ isOldEngine: true })

  const ran = await runTool(host, CONFIG, vault, 'add', {
    title: '영수증 정리',
    attach: ['pasted:1'],
  })

  expect(JSON.parse('deny' in ran ? ran.deny : '{}')).toEqual({
    kind: 'InboxUnwritable',
    message: expect.any(String),
  })
  expect(runs).toEqual([])
})

test('add: 없는 이미지 핸들은 UnknownPastedImage', async () => {
  const { host, runs, writes } = fake()

  const ran = await runTool(host, CONFIG, createVault(), 'add', {
    title: '영수증 정리',
    attach: ['pasted:4'],
  })

  expect(JSON.parse('deny' in ran ? ran.deny : '{}')).toEqual({
    kind: 'UnknownPastedImage',
    message: expect.any(String),
  })
  expect(writes).toEqual([])
  expect(runs).toEqual([])
})

test('clearInbox: .tooktak-inbox에 남은 파일을 지움', async () => {
  const { host, removes } = fake({
    dirs: {
      '/s/.tooktak-inbox': [
        { name: '3', kind: 'dir' },
        { name: 'stray.png', kind: 'file' },
      ],
      '/s/.tooktak-inbox/3': [{ name: 'capture-3.png', kind: 'file' }],
    },
  })

  await clearInbox(host, CONFIG)

  expect(removes).toEqual([
    '/s/.tooktak-inbox/3/capture-3.png',
    '/s/.tooktak-inbox/3',
    '/s/.tooktak-inbox',
    '/s/.tooktak-inbox/stray.png',
  ])
})

// 아래는 엔진을 거치는 확인: 플러그인 아래의 훅이 엔진 역할을 대신함.
const engine = (on: On) => {
  const seen: { submitted: (readonly string[] | undefined)[] } = { submitted: [] }

  mock.clock(on)
  on('session.start', (_, e) => ({ cwd: e.cwd }))
  on('tool.register', (_, e) => ({ value: { tool: `mcp__tooktak__${e.name}` } }))
  on('prompt.submit', (_, e) => {
    seen.submitted.push(e.context)

    return { text: e.text }
  })
  on('fs.exists', () => ({ value: true }))
  on('process.run', () => ({
    value: {
      exitCode: 0,
      stdout: '2026-12-06 7\n',
      stderr: '',
      isStdoutTruncated: false,
      isStderrTruncated: false,
    },
  }))

  return seen
}

test('프롬프트를 보내면 이미 있던 context 뒤에 안내를 붙임', READY, async ($, on) => {
  const seen = engine(on)

  await $.prompt.submit({ ...prompt('이거 등록해 줘'), context: ['이미 있던 것'] })
  await $.prompt.submit({
    ...prompt('/tooktak'),
    command: { name: 'tooktak', args: '' },
  })

  expect(seen.submitted[0]?.[0]).toBe('이미 있던 것')
  expect(seen.submitted[0]).toHaveLength(2)
  expect(seen.submitted[0]?.[1]).toContain('prompt:1')
  expect(seen.submitted[0]?.[1]).toContain('2026-12-06 (일요일)')
  expect(seen.submitted[1]).toBeUndefined()
})

test('store가 비어 있으면 프롬프트를 그대로 보냄', async ($, on) => {
  const seen = engine(on)

  await $.prompt.submit(prompt('등록해 줘'))

  expect(seen.submitted).toEqual([undefined])
})
