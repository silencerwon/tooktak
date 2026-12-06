import { atom, read, update } from 'claude-code'
import type { EngineInterface } from 'claude-code'

import type {
  PanelState,
  Problem,
  Status,
  SyncInfo,
  TableMessage,
  TaskDetail,
  TaskSummary,
} from '../types'
import { connectionOf, run } from './cli'
import type { Config } from './cli'
import { repeatedIds, split } from './finished'

export const PAGE = 50
export const TICK_MS = 2000
/** 자동 동기화의 간격과 세션을 시작한 뒤 첫 동기화까지의 시간. */
export const SYNC_MS = 5 * 60 * 1000
export const SYNC_START_MS = 1000

export const STATUSES: readonly Status[] = [
  'inbox',
  'todo',
  'doing',
  'done',
  'cancelled',
]

export const EMPTY: PanelState = {
  isOpen: false,
  connection: 'not_set',
  tasks: [],
  finished: [],
  problems: [],
  sync: null,
  shown: PAGE,
  shownFinished: PAGE,
  selected: null,
  error: null,
}

// 항목의 모양을 바꾸면 이 꼬리표도 바꿈: 다시 불러올 때 이전 값을 버리게 함.
export const panel = atom({ plugin: 'tooktak', key: 'panel' } as const, EMPTY, {
  shape: 'panel-4',
})

/** 패널 상태를 읽음. 그리는 동안 읽으면 값이 바뀔 때 패널이 다시 그려짐. */
export async function readPanel($: EngineInterface): Promise<PanelState> {
  return read($, panel)
}

const list = <T>(value: unknown): T[] =>
  Array.isArray(value) ? (value as T[]) : []

/** 다시 읽기가 바꾸는 항목. 내용이 같으면 상태를 쓰지 않으려고 따로 묶음. */
type Read = Pick<
  PanelState,
  'connection' | 'tasks' | 'finished' | 'problems' | 'sync' | 'selected'
>

const pick = (state: PanelState): Read => ({
  connection: state.connection,
  tasks: state.tasks,
  finished: state.finished,
  problems: state.problems,
  sync: state.sync,
  selected: state.selected,
})

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

/** `list`의 `sync`에서 패널이 쓰는 값을 고름. 모양이 맞지 않으면 null. */
const syncOf = (value: unknown): SyncInfo | null => {
  if (!isObject(value)) return null
  const error = value.last_error

  return {
    connected: value.connected === true,
    conflicts: typeof value.conflicts === 'number' ? value.conflicts : 0,
    lastError:
      isObject(error) && typeof error.message === 'string'
        ? error.message
        : null,
  }
}

/**
 * `tooktak list --all --json`을 다시 읽어 패널 상태를 실제와 맞춤.
 * 결과는 끝나지 않은 할 일과 최근에 끝난 할 일로 나눔.
 * 상세 보기 중이면 그 할 일도 다시 읽고, 없어졌으면 목록으로 돌아감.
 * 내용이 달라졌거나 `patch`가 있을 때만 상태를 씀.
 */
export async function refresh(
  $: EngineInterface,
  config: Config,
  patch: Partial<PanelState> = {},
): Promise<void> {
  const before = { ...(await read($, panel)), ...patch }
  const out = await run($, config, ['list', '--all'])
  const now = await $.clock.now()
  const parts = out.ok ? split(list<TaskSummary>(out.data.tasks), now) : null
  // 연결과 무관한 실패면 이전 목록을 그대로 둠.
  const kept = connectionOf(out) === 'ready'

  let selected = before.selected
  if (out.ok && selected !== null) {
    const shown = await run($, config, ['show', String(selected.id)])
    selected = shown.ok
      ? ((shown.data.task as TaskDetail | undefined) ?? null)
      : null
  }

  const after: Read = {
    connection: connectionOf(out),
    tasks: parts !== null ? parts.tasks : kept ? before.tasks : [],
    finished: parts !== null ? parts.finished : kept ? before.finished : [],
    problems: out.ok ? list<Problem>(out.data.problems) : [],
    sync: out.ok ? syncOf(out.data.sync) : kept ? before.sync : null,
    selected: out.ok ? selected : null,
  }
  const hasPatch = Object.keys(patch).length > 0
  if (!hasPatch && JSON.stringify(after) === JSON.stringify(pick(before))) {
    return
  }

  await update($, panel, (old): PanelState => ({ ...old, ...patch, ...after }))
}

/** 패널을 연 적이 있을 때만 다시 읽음: 열지 않은 세션에서는 명령을 실행하지 않음. */
export async function refreshIfOpen(
  $: EngineInterface,
  config: Config,
): Promise<void> {
  if ((await read($, panel)).isOpen) await refresh($, config)
}

/**
 * 저장 폴더가 Google Drive에 연결되어 있으면 동기화를 한 번 실행함.
 * 연결 여부는 네트워크를 쓰지 않는 `sync status`로 확인함.
 * 동기화가 실패해도 아무것도 던지지 않음: 원인은 다음 `list`의 `sync`에 실림.
 */
export async function syncIfConnected(
  $: EngineInterface,
  config: Config,
): Promise<void> {
  const status = await run($, config, ['sync', 'status'])
  if (!status.ok || syncOf(status.data.sync)?.connected !== true) return

  await run($, config, ['sync'])
  await refreshIfOpen($, config)
}

/** 패널을 여는 순간의 상태를 만듦. */
export async function markOpen(
  $: EngineInterface,
  config: Config,
): Promise<void> {
  await refresh($, config, { isOpen: true, selected: null, error: null })
}

/** 명령 하나를 실행하고 목록을 다시 읽음. 실패하면 원인을 상태에 남김. */
async function act(
  $: EngineInterface,
  config: Config,
  args: readonly string[],
  onOk: Partial<PanelState> = {},
): Promise<void> {
  const out = await run($, config, args)

  await refresh(
    $,
    config,
    out.ok ? { ...onOk, error: null } : { error: out.error.message },
  )
}

/**
 * 할 일의 상태를 바꿈. 지금과 같은 값이면 명령을 실행하지 않음.
 * 완료 시각과 순서는 코어가 상태 전환 규칙에 따라 정함.
 */
export async function setStatus(
  $: EngineInterface,
  config: Config,
  id: number,
  current: Status,
  value: string,
): Promise<void> {
  if (value === current || !STATUSES.includes(value as Status)) return

  await act($, config, ['edit', String(id), `--status=${value}`])
}

/** 할 일의 순서를 `order`로 지정함. 밀어내는 규칙은 코어에 있음. */
export async function reorder(
  $: EngineInterface,
  config: Config,
  id: number,
  order: number,
): Promise<void> {
  await act($, config, ['edit', String(id), `--order=${order}`])
}

export async function select(
  $: EngineInterface,
  config: Config,
  id: number,
): Promise<void> {
  const out = await run($, config, ['show', String(id)])
  const task = out.ok ? (out.data.task as TaskDetail | undefined) : undefined

  if (task === undefined) {
    await refresh($, config, {
      error: out.ok ? '할 일을 읽을 수 없음' : out.error.message,
    })

    return
  }
  await update($, panel, (old): PanelState => ({
    ...old,
    selected: task,
    error: null,
  }))
}

export async function back($: EngineInterface): Promise<void> {
  await update($, panel, (old): PanelState => ({ ...old, selected: null }))
}

export async function more($: EngineInterface): Promise<void> {
  await update($, panel, (old): PanelState => ({
    ...old,
    shown: old.shown + PAGE,
  }))
}

export async function moreFinished($: EngineInterface): Promise<void> {
  await update($, panel, (old): PanelState => ({
    ...old,
    shownFinished: old.shownFinished + PAGE,
  }))
}

/** 화면 모듈이 보낸 값을 읽음. 모양이 맞지 않으면 `null`. */
const parse = (data: unknown): TableMessage | null => {
  if (!isObject(data) || !Number.isInteger(data.id)) return null
  const id = data.id as number
  if (data.kind === 'open') return { kind: 'open', id }
  if (data.kind === 'move' && Number.isInteger(data.to)) {
    return { kind: 'move', id, to: data.to as number }
  }
  if (data.kind === 'status' && STATUSES.includes(data.value as Status)) {
    return { kind: 'status', id, value: data.value as Status }
  }

  return null
}

/**
 * 표를 그리는 화면 모듈이 보낸 값을 처리함.
 * 값은 코드가 보낸 입력이므로 지금의 패널 상태와 맞을 때만 명령을 실행하고,
 * 맞지 않으면 저장 폴더를 다시 읽기만 함.
 */
export async function handleMessage(
  $: EngineInterface,
  config: Config,
  data: unknown,
): Promise<void> {
  const state = await read($, panel)
  const message = parse(data)
  const repeated = repeatedIds(state.tasks)
  // 번호가 같은 할 일은 어느 파일을 바꿀지 정할 수 없으므로 찾지 않음.
  const find = (id: number): TaskSummary | undefined =>
    repeated.has(id) ? undefined : state.tasks.find(task => task.id === id)
  const task = message === null ? undefined : find(message.id)

  if (message === null || task === undefined) {
    await refresh($, config)

    return
  }
  if (message.kind === 'open') {
    await select($, config, task.id)

    return
  }
  if (message.kind === 'status') {
    if (message.value === task.status) return
    await setStatus($, config, task.id, task.status, message.value)

    return
  }
  const target = find(message.to)
  if (target === undefined || target === task || target.order === null) {
    await refresh($, config)

    return
  }
  // 코어는 지정한 자리에 끼워 넣고 뒤를 밀므로, 아래로 옮길 때는 한 칸 뒤를 지정함.
  const isUp = state.tasks.indexOf(task) > state.tasks.indexOf(target)
  await reorder($, config, task.id, isUp ? target.order : target.order + 1)
}

/**
 * 첨부 파일을 운영체제의 기본 앱으로 엶.
 * 데스크톱 화면의 Link는 `file:` 주소를 받지 않으므로 명령으로 엶.
 */
export async function openFile(
  $: EngineInterface,
  config: Config,
  path: string,
): Promise<void> {
  const file = `${config.store.replace(/\/+$/, '')}/${path}`
  let failure = '파일을 여는 명령(open, xdg-open)을 실행할 수 없음'
  for (const opener of ['open', 'xdg-open']) {
    try {
      const ran = await $.process.run([opener, file])
      if (ran.exitCode === 0) {
        await update($, panel, (old): PanelState => ({ ...old, error: null }))

        return
      }
      failure = `파일을 열 수 없음: ${ran.stderr.trim() || path}`
      break
    } catch {
      // 이 운영체제에 없는 명령이면 다음 명령을 시도함.
    }
  }
  await update($, panel, (old): PanelState => ({ ...old, error: failure }))
}
