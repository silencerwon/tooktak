import type { EngineInterface, EventOf } from 'claude-code'

import type { Status, TaskDetail, TaskSummary } from '../types'
import { guide } from './cli'
import type { Config } from './cli'
import {
  back,
  complete,
  more,
  openFile,
  readPanel,
  reorder,
  select,
  undo,
} from './state'

const STATUS: Readonly<Record<Status, string>> = {
  inbox: '미분류',
  todo: '할 일',
  doing: '진행 중',
  done: '완료',
  cancelled: '취소',
}

const SOURCE_LIMIT = 4000

/** `2026-12-11T14:00:00+09:00`은 `2026-12-11 14:00`으로, 날짜만 있으면 그대로. */
const when = (value: string): string =>
  value.length > 10 ? `${value.slice(0, 10)} ${value.slice(11, 16)}` : value

const note = (task: TaskSummary): string =>
  [
    task.due === null ? '' : `마감 ${when(task.due)}`,
    task.overdue ? '기한 지남' : '',
    task.status === 'todo' ? '' : STATUS[task.status],
  ]
    .filter(part => part !== '')
    .join(' · ')

/** 목록에 두 번 이상 나오는 번호. */
const repeatedIds = (tasks: readonly TaskSummary[]): Set<number> => {
  const seen = new Set<number>()
  const repeated = new Set<number>()
  for (const task of tasks) {
    if (seen.has(task.id)) repeated.add(task.id)
    seen.add(task.id)
  }

  return repeated
}

const fileName = (path: string): string => path.split('/').pop() ?? path

type RenderEvent = EventOf['ui.render']

/** 패널 한 장을 그림. 그리는 동안에는 상태를 읽기만 함. */
export async function renderPanel(
  $: EngineInterface,
  e: RenderEvent,
  config: Config,
) {
  const { Box, Text, Button, Link } = $.ui.resolve(e)
  const state = await readPanel($)

  if (state.connection !== 'ready') {
    const { cause, fix } = guide(state.connection, config)

    return (
      <Box flexDirection="column">
        <Text>{cause}</Text>
        <Text dimColor>{fix}</Text>
      </Box>
    )
  }

  const error =
    state.error === null ? null : <Text color="red">{state.error}</Text>

  if (state.selected !== null) {
    const task: TaskDetail = state.selected
    const source = task.source_text ?? ''

    return (
      <Box flexDirection="column">
        <Button key="back" label="← 목록으로" onPress={() => back($)} />
        {error}
        <Text bold>{`#${task.id} ${task.title}`}</Text>
        <Text>
          {`상태 ${STATUS[task.status]} · 순서 ${task.order ?? '-'} · 마감 ${
            task.due === null ? '-' : when(task.due)
          }${task.overdue ? ' · 기한 지남' : ''}`}
        </Text>
        <Text dimColor>
          {`생성 ${when(task.created)} · 수정 ${when(task.updated)}`}
        </Text>
        {task.detail.trim() !== '' && <Text>{task.detail.trimEnd()}</Text>}
        {task.links.length > 0 && <Text bold>원문 링크</Text>}
        {task.links.map(link => (
          <Link href={link} label={link} />
        ))}
        {task.attachments.length > 0 && <Text bold>첨부 파일</Text>}
        {task.attachments.map((file, index) =>
          file.exists ? (
            <Box>
              <Text>{fileName(file.path)}</Text>
              <Text> </Text>
              <Button
                key={`file-${index}`}
                label="열기"
                onPress={() => openFile($, config, file.path)}
              />
            </Box>
          ) : (
            <Text dimColor>{`${fileName(file.path)} (파일 없음)`}</Text>
          ),
        )}
        {source !== '' && <Text bold>원문 텍스트</Text>}
        {source !== '' && (
          <Text>
            {source.length > SOURCE_LIMIT
              ? `${source.slice(0, SOURCE_LIMIT)}\n… (뒤는 줄임)`
              : source}
          </Text>
        )}
        <Text dimColor>수정과 삭제는 대화에서 말로 요청하십시오.</Text>
      </Box>
    )
  }

  const shown = state.tasks.slice(0, state.shown)
  const rest = state.tasks.length - shown.length
  const repeated = repeatedIds(state.tasks)
  // 순서를 옮길 때 기준으로 삼는 이웃에서 번호가 중복된 할 일을 뺌.
  const movable = state.tasks.filter(task => !repeated.has(task.id))
  const first = state.tasks[0]
  const done = state.lastDone

  return (
    <Box flexDirection="column">
      {done !== null && (
        <Box>
          <Text>{`#${done.id} ${done.title} 완료함`}</Text>
          <Text> </Text>
          <Button
            key="undo"
            label="되돌리기"
            onPress={() => undo($, config, done)}
          />
        </Box>
      )}
      {error}
      {state.tasks.length === 0 && <Text>할 일이 없음</Text>}
      {state.tasks.length === 0 && (
        <Text dimColor>대화에 내용을 던지면 할 일로 등록됩니다.</Text>
      )}
      {shown.map((task, index) => {
        const line = note(task)

        // 번호가 같은 할 일은 어느 파일을 바꿀지 정할 수 없으므로 동작을 주지 않음.
        if (repeated.has(task.id)) {
          return (
            <Box flexDirection="column">
              <Text color="yellow">{`#${task.id} ${task.title} (번호 중복)`}</Text>
              {line !== '' && <Text dimColor>{line}</Text>}
            </Box>
          )
        }
        const prev = movable[movable.indexOf(task) - 1]
        const next = movable[movable.indexOf(task) + 1]
        const order = task.order

        return (
          <Box flexDirection="column">
            <Box>
              <Button
                key={`done-${task.id}`}
                label="✓"
                onPress={() => complete($, config, task)}
              />
              <Text> </Text>
              <Button
                key={`open-${task.id}`}
                plain
                label={`#${task.id} ${task.title}`}
                onPress={() => select($, config, task.id)}
              />
              <Text> </Text>
              {prev !== undefined && prev.order !== null && (
                <Button
                  key={`up-${task.id}`}
                  label="↑"
                  onPress={() => reorder($, config, task.id, prev.order ?? 1)}
                />
              )}
              {next !== undefined && order !== null && (
                <Button
                  key={`down-${task.id}`}
                  label="↓"
                  onPress={() =>
                    next.order === order
                      ? reorder($, config, task.id, order + 1)
                      : reorder($, config, next.id, order)
                  }
                />
              )}
              {index > 0 && first !== undefined && first.order !== null && (
                <Button
                  key={`first-${task.id}`}
                  label="⇈"
                  onPress={() => reorder($, config, task.id, first.order ?? 1)}
                />
              )}
            </Box>
            {line !== '' && <Text dimColor>{line}</Text>}
          </Box>
        )
      })}
      {rest > 0 && (
        <Button
          key="more"
          label={`더 보기 (${rest}개 남음)`}
          onPress={() => more($)}
        />
      )}
      {state.problems.length > 0 && (
        <Text color="yellow">{`문제가 있는 파일 ${state.problems.length}개`}</Text>
      )}
      {state.problems.map(problem => (
        <Text dimColor>{`${problem.file}: ${problem.message}`}</Text>
      ))}
    </Box>
  )
}
