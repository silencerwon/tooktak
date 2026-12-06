import type { FinishedTask, TaskSummary } from '../types'

/** 끝난 할 일을 패널에 남겨 두는 시간: 72시간. */
export const KEEP_MS = 72 * 60 * 60 * 1000

const isFinished = (task: TaskSummary): boolean =>
  task.status === 'done' || task.status === 'cancelled'

/** 끝난 시각. 취소한 할 일에는 완료 시각이 없으므로 수정 시각을 씀. */
export const endedAt = (task: TaskSummary): string =>
  task.completed ?? task.updated

/** 목록에 두 번 이상 나오는 번호. */
export const repeatedIds = (
  tasks: readonly { id: number }[],
): Set<number> => {
  const seen = new Set<number>()
  const repeated = new Set<number>()
  for (const task of tasks) {
    if (seen.has(task.id)) repeated.add(task.id)
    seen.add(task.id)
  }

  return repeated
}

/**
 * `list --all`의 결과를 끝나지 않은 할 일과 최근에 끝난 할 일로 나눔.
 * 끝나지 않은 할 일은 받은 순서를 유지하고, 끝난 할 일은 끝난 시각이 늦은 것부터 놓음.
 * 끝난 지 `KEEP_MS`가 지난 할 일은 어느 쪽에도 넣지 않음.
 */
export function split(
  all: readonly TaskSummary[],
  now: number,
): { tasks: TaskSummary[]; finished: FinishedTask[] } {
  const tasks: TaskSummary[] = []
  const finished: { task: FinishedTask; at: number }[] = []
  for (const task of all) {
    if (!isFinished(task)) {
      tasks.push(task)
      continue
    }
    const ended = endedAt(task)
    const at = Date.parse(ended)
    // 시각을 읽을 수 없으면 숨기지 않고 보여 줌: 사용자가 되돌릴 수 있어야 함.
    if (Number.isNaN(at) || now - at < KEEP_MS) {
      finished.push({
        task: { ...task, endedAt: ended },
        at: Number.isNaN(at) ? now : at,
      })
    }
  }
  finished.sort((a, b) => b.at - a.at || b.task.id - a.task.id)

  return { tasks, finished: finished.map(one => one.task) }
}
