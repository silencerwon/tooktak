import { atom, update } from 'claude-code'
import type { EngineInterface } from 'claude-code'

import type { PanelState, Problem, TaskSummary } from '../types'
import { connectionOf, run } from './cli'
import type { Config } from './cli'

export const PAGE = 50

export const EMPTY: PanelState = {
  connection: 'not_set',
  tasks: [],
  problems: [],
  shown: PAGE,
  selected: null,
  lastDone: null,
  error: null,
}

// 항목의 모양을 바꾸면 이 꼬리표도 바꿈: 다시 불러올 때 이전 값을 버리게 함.
export const panel = atom({ plugin: 'tooktak', key: 'panel' } as const, EMPTY, {
  shape: 'panel-1',
})

const list = <T>(value: unknown): T[] =>
  Array.isArray(value) ? (value as T[]) : []

/** `tooktak list --json`을 다시 읽어 패널 상태의 목록과 연결 상태를 바꿈. */
export async function refresh(
  $: EngineInterface,
  config: Config,
): Promise<void> {
  const out = await run($, config, ['list'])

  await update($, panel, (old): PanelState =>
    out.ok
      ? {
          ...old,
          connection: 'ready',
          tasks: list<TaskSummary>(out.data.tasks),
          problems: list<Problem>(out.data.problems),
          error: null,
        }
      : {
          ...old,
          connection: connectionOf(out),
          tasks: [],
          problems: [],
          error: out.error.message,
        },
  )
}
