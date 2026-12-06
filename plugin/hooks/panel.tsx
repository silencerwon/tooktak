import type { EngineInterface, EventOf } from 'claude-code'

import type {
  FinishedTask,
  Status,
  StatusOption,
  TableProps,
  TableRow,
  TaskDetail,
  TaskSummary,
} from '../types'
import { guide } from './cli'
import type { Config } from './cli'
import { repeatedIds } from './finished'
import {
  back,
  more,
  moreFinished,
  openFile,
  readPanel,
  reorder,
  select,
  setStatus,
} from './state'

const STATUS: Readonly<Record<Status, string>> = {
  inbox: '미분류',
  todo: '할 일',
  doing: '진행 중',
  done: '완료',
  cancelled: '취소',
}

/** 상태 선택의 옵션. 순서는 화면에 보이는 순서. */
export const OPTIONS: StatusOption[] = [
  { value: 'inbox', label: STATUS.inbox },
  { value: 'todo', label: STATUS.todo },
  { value: 'doing', label: STATUS.doing },
  { value: 'done', label: STATUS.done },
  { value: 'cancelled', label: STATUS.cancelled },
]

/** 표의 열 너비(칸). 제목 열은 남는 폭을 차지함. */
export const WIDTHS = { handle: 3, status: 12, due: 12 } as const

/** 표를 그리는 화면 모듈의 key. */
export const TABLE = 'table'

const SOURCE_LIMIT = 4000

/** `2026-12-11T14:00:00+09:00`은 `2026-12-11 14:00`으로, 날짜만 있으면 그대로. */
const when = (value: string): string =>
  value.length > 10 ? `${value.slice(0, 10)} ${value.slice(11, 16)}` : value

/**
 * 표에 보여 줄 날짜. 올해면 `12-11`이나 `12-11 14:00`, 다른 해면 `2027-03-14`.
 * 칸의 너비가 12칸이므로 다른 해의 시각은 상세 보기에서만 보여 줌.
 */
export const shortDate = (value: string | null, year: string): string => {
  if (value === null) return ''
  if (value.slice(0, 4) !== year) return value.slice(0, 10)

  return value.length > 10
    ? `${value.slice(5, 10)} ${value.slice(11, 16)}`
    : value.slice(5, 10)
}

/** 할 일을 표의 한 행으로 바꿈. */
export const toRow = (
  task: TaskSummary,
  repeated: ReadonlySet<number>,
  year: string,
): TableRow => ({
  id: task.id,
  title: task.title,
  status: task.status,
  order: task.order,
  due: shortDate(task.due, year),
  isOverdue: task.overdue,
  isRepeated: repeated.has(task.id),
})

const fileName = (path: string): string => path.split('/').pop() ?? path

type RenderEvent = EventOf['ui.render']

/** 패널 한 장을 그림. 그리는 동안에는 상태를 읽기만 함. */
export async function renderPanel(
  $: EngineInterface,
  e: RenderEvent,
  config: Config,
) {
  const { Box, Text, Button, Link, Select } = $.ui.resolve(e)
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

  const year = String(new Date(await $.clock.now()).getFullYear())
  const repeated = repeatedIds([...state.tasks, ...state.finished])
  const shown = state.tasks.slice(0, state.shown)
  const rest = state.tasks.length - shown.length
  const rows = shown.map(task => toRow(task, repeated, year))
  const finished = state.finished.slice(0, state.shownFinished)
  const restFinished = state.finished.length - finished.length

  const table = () => {
    if (state.tasks.length === 0) return null
    // 드래그를 받는 화면 모듈은 터미널과 데스크톱 화면에만 있음.
    if (e.surface === 'desktop' || e.surface === 'terminal') {
      const { Client } = $.ui.resolve(e)
      const props: TableProps = { rows, options: OPTIONS, widths: WIDTHS }

      return <Client key={TABLE} module="./table.tsx" props={props} />
    }
    // 순서를 옮길 때 기준으로 삼는 이웃에서 번호가 중복된 할 일을 뺌.
    const movable = state.tasks.filter(task => !repeated.has(task.id))
    const first = state.tasks[0]

    return (
      <Box flexDirection="column">
        <Box>
          <Box width={WIDTHS.status}>
            <Text bold>상태</Text>
          </Box>
          <Box flexGrow={1}>
            <Text bold>할 일</Text>
          </Box>
          <Box width={WIDTHS.due}>
            <Text bold>마감</Text>
          </Box>
        </Box>
        {shown.map((task, index) => {
          const row = rows[index]
          if (row === undefined) return null
          // 번호가 같은 할 일은 어느 파일을 바꿀지 정할 수 없으므로 동작을 주지 않음.
          if (row.isRepeated) {
            return (
              <Box>
                <Box width={WIDTHS.status}>
                  <Text>{STATUS[row.status]}</Text>
                </Box>
                <Box flexGrow={1} flexShrink={1}>
                  <Text color="yellow" wrap="truncate-end">
                    {`#${row.id} ${row.title} (번호 중복)`}
                  </Text>
                </Box>
                <Box width={WIDTHS.due}>
                  <Text color={row.isOverdue ? 'red' : undefined}>{row.due}</Text>
                </Box>
              </Box>
            )
          }
          const prev = movable[movable.indexOf(task) - 1]
          const next = movable[movable.indexOf(task) + 1]
          const order = task.order

          return (
            <Box>
              <Box width={WIDTHS.status}>
                <Select
                  key={`status-${task.id}`}
                  options={OPTIONS}
                  value={task.status}
                  onSelect={value =>
                    setStatus($, config, task.id, task.status, value)
                  }
                />
              </Box>
              <Box flexGrow={1} flexShrink={1}>
                <Button
                  key={`open-${task.id}`}
                  plain
                  onPress={() => select($, config, task.id)}
                >
                  <Text wrap="truncate-end">{`#${row.id} ${row.title}`}</Text>
                </Button>
              </Box>
              <Box width={WIDTHS.due}>
                <Text
                  color={row.isOverdue ? 'red' : undefined}
                  dimColor={!row.isOverdue}
                >
                  {row.due}
                </Text>
              </Box>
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
          )
        })}
      </Box>
    )
  }

  const finishedRow = (task: FinishedTask) => {
    const title = `#${task.id} ${task.title}`
    const ended = shortDate(task.endedAt.slice(0, 10), year)

    if (repeated.has(task.id)) {
      return (
        <Box>
          <Box width={WIDTHS.status}>
            <Text>{STATUS[task.status]}</Text>
          </Box>
          <Box flexGrow={1} flexShrink={1}>
            <Text color="yellow" wrap="truncate-end">{`${title} (번호 중복)`}</Text>
          </Box>
          <Box width={WIDTHS.due}>
            <Text dimColor>{ended}</Text>
          </Box>
        </Box>
      )
    }

    return (
      <Box>
        <Box width={WIDTHS.status}>
          <Select
            key={`status-${task.id}`}
            options={OPTIONS}
            value={task.status}
            onSelect={value => setStatus($, config, task.id, task.status, value)}
          />
        </Box>
        <Box flexGrow={1} flexShrink={1}>
          <Button
            key={`open-${task.id}`}
            plain
            onPress={() => select($, config, task.id)}
          >
            <Text dimColor wrap="truncate-end">
              {title}
            </Text>
          </Button>
        </Box>
        <Box width={WIDTHS.due}>
          <Text dimColor>{ended}</Text>
        </Box>
      </Box>
    )
  }

  return (
    <Box flexDirection="column">
      {error}
      {state.tasks.length === 0 && <Text>할 일이 없음</Text>}
      {state.tasks.length === 0 && (
        <Text dimColor>대화에 내용을 던지면 할 일로 등록됩니다.</Text>
      )}
      {table()}
      {rest > 0 && (
        <Button
          key="more"
          label={`더 보기 (${rest}개 남음)`}
          onPress={() => more($)}
        />
      )}
      {finished.length > 0 && <Text bold>끝난 할 일 (최근 3일)</Text>}
      {finished.map(finishedRow)}
      {restFinished > 0 && (
        <Button
          key="more-finished"
          label={`끝난 할 일 더 보기 (${restFinished}개 남음)`}
          onPress={() => moreFinished($)}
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
