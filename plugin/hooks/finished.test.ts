import { expect, test } from 'claude-code/testing'

import type { TaskSummary } from '../types'
import { KEEP_MS, endedAt, repeatedIds, split } from './finished'

const NOW = Date.parse('2026-12-06T12:00:00+09:00')
const HOUR = 60 * 60 * 1000

const at = (ms: number): string => new Date(ms).toISOString()

const task = (id: number, more: Partial<TaskSummary> = {}): TaskSummary => ({
  id,
  title: `할 일 ${id}`,
  status: 'todo',
  order: id,
  due: null,
  overdue: false,
  created: at(NOW - 240 * HOUR),
  updated: at(NOW - 240 * HOUR),
  completed: null,
  links: [],
  attachments: [],
  file: `tasks/000${id}.md`,
  ...more,
})

const done = (id: number, agoMs: number): TaskSummary =>
  task(id, { status: 'done', order: null, completed: at(NOW - agoMs) })

const cancelled = (id: number, agoMs: number): TaskSummary =>
  task(id, { status: 'cancelled', order: null, updated: at(NOW - agoMs) })

test('endedAt: 완료 시각이 있으면 그 값, 없으면 수정 시각', () => {
  expect(endedAt(done(1, HOUR))).toBe(at(NOW - HOUR))
  expect(endedAt(cancelled(2, 2 * HOUR))).toBe(at(NOW - 2 * HOUR))
  // 완료인데 완료 시각이 없는 파일.
  expect(
    endedAt(task(3, { status: 'done', updated: at(NOW - 3 * HOUR) })),
  ).toBe(at(NOW - 3 * HOUR))
})

test('split: 끝나지 않은 할 일은 받은 순서를 유지함', () => {
  const { tasks, finished } = split(
    [
      task(3, { status: 'doing' }),
      done(9, HOUR),
      task(1, { status: 'inbox' }),
      task(2),
    ],
    NOW,
  )

  expect(tasks.map(one => one.id)).toEqual([3, 1, 2])
  expect(finished.map(one => one.id)).toEqual([9])
})

test('split: 72시간이 지나지 않은 것만 끝난 할 일로 남김', () => {
  const { tasks, finished } = split(
    [
      done(1, KEEP_MS - 60_000),
      done(2, KEEP_MS),
      done(3, KEEP_MS + 60_000),
      cancelled(4, 48 * HOUR),
      cancelled(5, 96 * HOUR),
    ],
    NOW,
  )

  expect(tasks).toEqual([])
  expect(finished.map(one => one.id)).toEqual([4, 1])
})

test('split: 끝난 시각이 늦은 것부터, 같으면 번호가 큰 것부터', () => {
  const { finished } = split(
    [done(1, 5 * HOUR), cancelled(2, HOUR), done(3, 5 * HOUR), done(4, 30 * HOUR)],
    NOW,
  )

  expect(finished.map(one => one.id)).toEqual([2, 3, 1, 4])
  expect(finished[0]?.endedAt).toBe(at(NOW - HOUR))
})

test('split: 끝난 시각을 읽을 수 없는 할 일은 숨기지 않음', () => {
  const { finished } = split(
    [task(1, { status: 'done', completed: '알 수 없음' })],
    NOW,
  )

  expect(finished.map(one => one.id)).toEqual([1])
})

test('repeatedIds: 두 번 이상 나오는 번호만 돌려줌', () => {
  expect([...repeatedIds([{ id: 1 }, { id: 2 }, { id: 2 }, { id: 3 }])]).toEqual([2])
})
