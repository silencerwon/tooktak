import type { EngineInterface } from 'claude-code'

import { run, storeProblem } from './cli'
import type { CliError, Config } from './cli'
import {
  findImage,
  findPrompt,
  isImageHandle,
  isPromptHandle,
  removeInbox,
  writeInbox,
} from './pasted'
import type { PastedHost, PastedImage, Vault } from './pasted'

type Input = Readonly<Record<string, unknown>>

type Spec = {
  name: string
  description: string
  inputSchema: Record<string, unknown>
  isDeferred?: boolean
  isReadOnly?: true
}

const STATUS = {
  type: 'string',
  enum: ['inbox', 'todo', 'doing', 'done', 'cancelled'],
}
const STRINGS = { type: 'array', items: { type: 'string' } }
const SOURCE_TEXT =
  '원문 텍스트. 대화에 주어진 "prompt:<n>"을 넣으면 그 프롬프트의 글 전체를 고치지 않고 보관함. 그 밖의 글은 넣은 그대로 보관함'
const SEARCH =
  '제목에 이 글이 들어 있는 할 일만. 대소문자는 구분하지 않음. 사용자가 제목의 일부로 할 일을 가리키면 이 입력으로 찾음. 결과가 둘 이상이면 아무것도 바꾸지 않고 후보마다 실제 번호(id)와 제목을 보여 주며 어느 것인지 물음'
const NO_PURGE =
  '영구 삭제와 휴지통 비우기는 도구로 제공하지 않음. 요청받으면 실행하지 않고 터미널에서 `tooktak purge <번호>`를 실행하는 방법을 안내함'
const ID = { type: 'integer', minimum: 1, description: '할 일의 번호' }
const ID_ONLY = {
  type: 'object',
  properties: { id: ID },
  required: ['id'],
  additionalProperties: false,
}
const ATTACH = '첨부할 파일의 절대 경로 또는 대화에 주어진 "pasted:<n>"'

export const TOOLS: readonly Spec[] = [
  {
    name: 'list',
    description:
      'Tooktak 저장 폴더의 할 일 목록을 순서대로 읽음. 입력이 없으면 끝나지 않은 할 일만 돌려줌. 할 일에 대해 답하거나 등록하기 전에 호출함',
    isDeferred: false,
    isReadOnly: true,
    inputSchema: {
      type: 'object',
      properties: {
        status: { ...STRINGS, items: STATUS, description: '이 상태의 할 일만' },
        due: {
          type: 'string',
          enum: ['today', 'week', 'overdue'],
          description: '마감 기한으로 거름',
        },
        all: { type: 'boolean', description: '끝난 할 일까지 포함' },
        search: { type: 'string', description: SEARCH },
      },
      additionalProperties: false,
    },
  },
  {
    name: 'add',
    description:
      'Tooktak 저장 폴더에 할 일 하나를 등록함. 던진 내용에 할 일이 여러 개면 할 일마다 한 번씩 호출함',
    isDeferred: false,
    inputSchema: {
      type: 'object',
      properties: {
        title: { type: 'string', description: '제목, 1~200자' },
        detail: { type: 'string', description: '상세' },
        due: {
          type: 'string',
          description: '마감일, YYYY-MM-DD 또는 YYYY-MM-DD HH:MM',
        },
        order: {
          type: 'integer',
          minimum: 1,
          description: '순서, 넣지 않으면 맨 뒤',
        },
        status: {
          ...STATUS,
          description: '넣지 않으면 todo, 정리하지 못한 내용은 inbox',
        },
        links: { ...STRINGS, description: '원문 링크' },
        attach: { ...STRINGS, description: ATTACH },
        source_text: { type: 'string', description: SOURCE_TEXT },
      },
      required: ['title'],
      additionalProperties: false,
    },
  },
  {
    name: 'edit',
    description:
      'Tooktak 저장 폴더의 할 일 하나를 수정함. 지정한 항목만 바뀜. 완료 처리는 status를 done으로 바꿈',
    inputSchema: {
      type: 'object',
      properties: {
        id: ID,
        title: { type: 'string', description: '제목, 1~200자' },
        detail: { type: 'string', description: '상세' },
        order: { type: 'integer', minimum: 1, description: '순서' },
        status: STATUS,
        due: {
          type: ['string', 'null'],
          description: '마감일, null이면 마감일을 지움',
        },
        add_links: { ...STRINGS, description: '추가할 원문 링크' },
        remove_links: { ...STRINGS, description: '제거할 원문 링크' },
        attach: { ...STRINGS, description: ATTACH },
        detach: { ...STRINGS, description: '제거할 첨부 파일의 이름' },
        source_text: {
          type: ['string', 'null'],
          description: `${SOURCE_TEXT}. null이면 원문 텍스트를 지움`,
        },
      },
      required: ['id'],
      additionalProperties: false,
    },
  },
  {
    name: 'show',
    description:
      'Tooktak 저장 폴더의 할 일 하나의 모든 항목(상세, 원문 링크, 첨부 파일, 원문 텍스트)을 읽음',
    isReadOnly: true,
    inputSchema: ID_ONLY,
  },
  {
    name: 'remove',
    description:
      `Tooktak 저장 폴더의 할 일 하나와 그 첨부 파일을 휴지통으로 옮김. 옮긴 뒤에는 "<번호>번 되살려 줘"라고 말하면 복구된다고 알려 줌. ${NO_PURGE}`,
    inputSchema: ID_ONLY,
  },
  {
    name: 'restore',
    description: '휴지통의 할 일 하나를 삭제하기 전 그대로 복구함',
    inputSchema: ID_ONLY,
  },
  {
    name: 'trash',
    description: `Tooktak 휴지통에 있는 할 일 목록을 읽음. ${NO_PURGE}`,
    isReadOnly: true,
    inputSchema: {
      type: 'object',
      properties: { search: { type: 'string', description: SEARCH } },
      additionalProperties: false,
    },
  },
]

export async function registerTools($: EngineInterface): Promise<void> {
  for (const spec of TOOLS) await $.tool.register(spec)
}

class InputError extends Error {}

const has = (input: Input, key: string): boolean => input[key] !== undefined

const str = (input: Input, key: string): string | undefined => {
  const value = input[key]
  if (value === undefined) return undefined
  if (typeof value !== 'string') {
    throw new InputError(`${key}는 문자열이어야 함`)
  }

  return value
}

const int = (input: Input, key: string): number | undefined => {
  const value = input[key]
  if (value === undefined) return undefined
  if (typeof value !== 'number' || !Number.isInteger(value)) {
    throw new InputError(`${key}는 정수여야 함`)
  }

  return value
}

const strs = (input: Input, key: string): string[] => {
  const value = input[key]
  if (value === undefined) return []
  if (!Array.isArray(value) || value.some(one => typeof one !== 'string')) {
    throw new InputError(`${key}는 문자열 목록이어야 함`)
  }

  return value as string[]
}

// 값이 `-`로 시작해도 옵션으로 읽히지 않도록 `--이름=값` 한 덩어리로 넘김.
const opt = (name: string, value: string | number | undefined): string[] =>
  value === undefined ? [] : [`--${name}=${value}`]

const opts = (name: string, values: readonly string[]): string[] =>
  values.map(value => `--${name}=${value}`)

type Plan = {
  args: string[]
  /** `--attach`로 넘길 값. 핸들은 실행 직전에 파일 경로로 바뀜. */
  attach: string[]
  /** 원문 텍스트로 넘길 글 또는 `prompt:<n>` 핸들. */
  source?: string
  /** 명령의 맨 뒤에 붙일 위치 인자. */
  tail: string[]
}

const listPlan = (input: Input): Plan => ({
  args: [
    'list',
    ...opts('status', strs(input, 'status')),
    ...opt('due', str(input, 'due')),
    ...(input.all === true ? ['--all'] : []),
    ...opt('search', str(input, 'search')),
  ],
  attach: [],
  tail: [],
})

/** 번호 하나만 받는 명령. */
const idPlan =
  (command: string) =>
  (input: Input): Plan => {
    const id = int(input, 'id')
    if (id === undefined) throw new InputError('id가 필요함')

    return { args: [command, String(id)], attach: [], tail: [] }
  }

const trashPlan = (input: Input): Plan => ({
  args: ['trash', ...opt('search', str(input, 'search'))],
  attach: [],
  tail: [],
})

const addPlan = (input: Input): Plan => {
  const title = str(input, 'title')
  if (title === undefined) throw new InputError('title이 필요함')
  const source = str(input, 'source_text')

  return {
    args: [
      'add',
      ...opt('detail', str(input, 'detail')),
      ...opt('due', str(input, 'due')),
      ...opt('order', int(input, 'order')),
      ...opt('status', str(input, 'status')),
      ...opts('link', strs(input, 'links')),
    ],
    attach: strs(input, 'attach'),
    ...(source === undefined ? {} : { source }),
    tail: ['--', title],
  }
}

const editPlan = (input: Input): Plan => {
  const id = int(input, 'id')
  if (id === undefined) throw new InputError('id가 필요함')
  const source = input.source_text === null ? undefined : str(input, 'source_text')

  return {
    args: [
      'edit',
      String(id),
      ...opt('title', str(input, 'title')),
      ...opt('detail', str(input, 'detail')),
      ...opt('order', int(input, 'order')),
      ...opt('status', str(input, 'status')),
      ...(input.due === null ? ['--no-due'] : opt('due', str(input, 'due'))),
      ...opts('link', strs(input, 'add_links')),
      ...opts('remove-link', strs(input, 'remove_links')),
    ],
    attach: strs(input, 'attach'),
    ...(source === undefined ? {} : { source }),
    tail: [
      ...opts('detach', strs(input, 'detach')),
      ...(input.source_text === null && has(input, 'source_text')
        ? ['--no-source-text']
        : []),
    ],
  }
}

const PLANS: Readonly<Record<string, (input: Input) => Plan>> = {
  list: listPlan,
  add: addPlan,
  edit: editPlan,
  show: idPlan('show'),
  remove: idPlan('rm'),
  restore: idPlan('restore'),
  trash: trashPlan,
}

export type Answer = { result: Record<string, unknown> } | { deny: string }

const deny = (error: CliError): Answer => ({ deny: JSON.stringify(error) })

/**
 * 도구 하나를 실행함: 입력을 명령 인자로 바꾸고, 핸들을 글과 파일로 바꾸고,
 * `tooktak`을 실행한 뒤 임시 파일을 지움.
 */
export async function runTool(
  $: PastedHost,
  config: Config,
  vault: Vault,
  name: string,
  input: Input,
): Promise<Answer> {
  let plan: Plan
  try {
    const make = PLANS[name]
    if (make === undefined) throw new InputError(`모르는 도구: ${name}`)
    plan = make(input)
  } catch (err) {
    if (!(err instanceof InputError)) throw err

    return deny({ kind: 'InvalidInput', message: err.message })
  }

  let stdin: string | undefined
  if (plan.source !== undefined) {
    stdin = plan.source
    if (isPromptHandle(plan.source)) {
      const kept = findPrompt(vault, plan.source)
      if (kept === undefined) {
        return deny({
          kind: 'UnknownPrompt',
          message: `${plan.source}에 해당하는 글이 없음. 원문 글을 source_text에 직접 넣어야 함`,
        })
      }
      stdin = kept.text
    }
  }

  const images = new Map<string, PastedImage>()
  for (const item of plan.attach.filter(isImageHandle)) {
    const kept = findImage(vault, item)
    if (kept === undefined) {
      return deny({
        kind: 'UnknownPastedImage',
        message: `${item}에 해당하는 이미지가 없음. 사용자에게 이미지를 다시 붙여 달라고 해야 함`,
      })
    }
    images.set(item, kept)
  }

  if (images.size > 0) {
    const problem = await storeProblem($, config)
    if (problem !== undefined) return deny(problem)
  }

  const written: string[] = []
  try {
    const files: string[] = []
    for (const item of plan.attach) {
      const image = images.get(item)
      if (image === undefined) {
        files.push(item)
        continue
      }
      const path = `${image.handle} → ${image.filename}`
      try {
        const wrote = await writeInbox($, config, image)
        written.push(wrote)
        files.push(wrote)
      } catch (err) {
        return deny({
          kind: 'InboxUnwritable',
          message: `붙여 넣은 이미지를 파일로 쓸 수 없음 (${path}): ${
            err instanceof Error ? err.message : String(err)
          }. Claude Code 2.1.335 이상이 필요함`,
        })
      }
    }

    const out = await run(
      $,
      config,
      [
        ...plan.args,
        ...files.map(file => `--attach=${file}`),
        ...(stdin === undefined ? [] : ['--source-file=-']),
        ...plan.tail,
      ],
      stdin,
    )

    return out.ok ? { result: out.data } : deny(out.error)
  } finally {
    await removeInbox($, written)
  }
}

/**
 * `tool.run` 훅의 답: 호출에서 도구 자신의 입력만 골라 실행함.
 * 플러그인이 등록한 도구의 결과는 글이어야 하므로 JSON 글로 돌려줌.
 */
export async function answer(
  $: PastedHost,
  config: Config,
  vault: Vault,
  name: string,
  e: Input,
): Promise<{ result: string } | { deny: string }> {
  const { tool: _tool, tool_use_id: _id, ...input } = e
  const ran = await runTool($, config, vault, name, input)

  return 'deny' in ran ? ran : { result: JSON.stringify(ran.result) }
}
