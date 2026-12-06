import type { EngineInterface, EventOf, RenderChildren } from 'claude-code'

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

/** 상태 표시 점의 색. null이면 흐리게 그림. */
const DOT: Readonly<Record<Status, string | null>> = {
  inbox: 'yellow',
  todo: null,
  doing: 'blue',
  done: 'green',
  cancelled: null,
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
export const WIDTHS = {
  handle: 3,
  id: 5,
  status: 14,
  due: 12,
  created: 9,
} as const

/** 표를 그리는 화면 모듈의 key. */
export const TABLE = 'table'

const SOURCE_LIMIT = 4000
// 상세 보기에서 항목의 이름이 차지하는 칸.
const LABEL = 6
// 진행 막대의 길이(칸).
const BAR = 16

/** 표의 날짜를 정할 때 기준으로 삼는 오늘, 내일, 올해. 화면의 시간대를 따름. */
export type Today = { today: string; tomorrow: string; year: string }

const ymd = (date: Date): string =>
  `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(
    date.getDate(),
  ).padStart(2, '0')}`

export const todayOf = (now: number): Today => {
  const date = new Date(now)
  const next = new Date(date.getFullYear(), date.getMonth(), date.getDate() + 1)

  return {
    today: ymd(date),
    tomorrow: ymd(next),
    year: String(date.getFullYear()),
  }
}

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

/** 표에 보여 줄 마감일. 오늘과 내일은 날짜 대신 "오늘", "내일"로 씀. */
export const dueLabel = (value: string | null, day: Today): string => {
  if (value === null) return ''
  const date = value.slice(0, 10)
  const name =
    date === day.today ? '오늘' : date === day.tomorrow ? '내일' : null
  if (name === null) return shortDate(value, day.year)

  return value.length > 10 ? `${name} ${value.slice(11, 16)}` : name
}

/** 표에 보여 줄 생성일. 올해면 `12-06`, 다른 해면 `25-11-30`. */
export const createdLabel = (value: string, year: string): string =>
  value.slice(0, 4) === year ? value.slice(5, 10) : value.slice(2, 10)

/** 할 일을 표의 한 행으로 바꿈. */
export const toRow = (
  task: TaskSummary,
  repeated: ReadonlySet<number>,
  day: Today,
): TableRow => ({
  id: task.id,
  title: task.title,
  status: task.status,
  order: task.order,
  due: dueLabel(task.due, day),
  isOverdue: task.overdue,
  isDueToday: !task.overdue && task.due?.slice(0, 10) === day.today,
  created: createdLabel(task.created, day.year),
  dot: DOT[task.status],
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
  const day = todayOf(await $.clock.now())

  /** 상태 표시 점. */
  const dot = (status: Status) => (
    <Text color={DOT[status] ?? undefined} dimColor={DOT[status] === null}>
      {'● '}
    </Text>
  )

  if (state.selected !== null) {
    const task: TaskDetail = state.selected
    const source = task.source_text ?? ''
    const isDueToday = !task.overdue && task.due?.slice(0, 10) === day.today
    const isFinished = task.status === 'done' || task.status === 'cancelled'
    /** 항목의 이름과 값을 나란히 놓은 한 줄. */
    const field = (name: string, value: RenderChildren) => (
      <Box>
        <Box width={LABEL}>
          <Text dimColor>{name}</Text>
        </Box>
        <Box flexGrow={1} flexShrink={1}>
          {value}
        </Box>
      </Box>
    )
    /** 제목이 있는 카드. */
    const card = (title: string, body: RenderChildren) => (
      <Box flexDirection="column" borderStyle="round" paddingX={1}>
        <Text bold>{title}</Text>
        {body}
      </Box>
    )

    return (
      <Box flexDirection="column">
        <Button key="back" label="← 목록으로" onPress={() => back($)} />
        {error}
        <Text bold strikethrough={isFinished}>{`#${task.id} ${task.title}`}</Text>
        <Box flexDirection="column" borderStyle="round" paddingX={1}>
          {field(
            '상태',
            <Box>
              {dot(task.status)}
              <Text>{STATUS[task.status]}</Text>
            </Box>,
          )}
          {field(
            '마감',
            task.due === null ? (
              <Text dimColor>-</Text>
            ) : (
              <Text
                bold={task.overdue || isDueToday}
                color={task.overdue ? 'red' : isDueToday ? 'yellow' : undefined}
              >
                {`${when(task.due)}${
                  task.overdue ? ' · 기한 지남' : isDueToday ? ' · 오늘' : ''
                }`}
              </Text>
            ),
          )}
          {field('순서', <Text>{String(task.order ?? '-')}</Text>)}
          {field('생성', <Text dimColor>{when(task.created)}</Text>)}
          {field('수정', <Text dimColor>{when(task.updated)}</Text>)}
          {task.completed !== null &&
            field('완료', <Text dimColor>{when(task.completed)}</Text>)}
        </Box>
        {task.detail.trim() !== '' &&
          card('상세', <Text>{task.detail.trimEnd()}</Text>)}
        {task.links.length > 0 &&
          card(
            `원문 링크 ${task.links.length}`,
            task.links.map(link => <Link href={link} label={link} />),
          )}
        {task.attachments.length > 0 &&
          card(
            `첨부 파일 ${task.attachments.length}`,
            task.attachments.map((file, index) =>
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
            ),
          )}
        {source !== '' &&
          card(
            '원문 텍스트',
            <Text>
              {source.length > SOURCE_LIMIT
                ? `${source.slice(0, SOURCE_LIMIT)}\n… (뒤는 줄임)`
                : source}
            </Text>,
          )}
        <Text dimColor>수정과 삭제는 대화에서 말로 요청하십시오.</Text>
      </Box>
    )
  }

  const repeated = repeatedIds([...state.tasks, ...state.finished])
  const shown = state.tasks.slice(0, state.shown)
  const rest = state.tasks.length - shown.length
  const rows = shown.map(task => toRow(task, repeated, day))
  const finished = state.finished.slice(0, state.shownFinished)
  const restFinished = state.finished.length - finished.length
  // 드래그를 받는 화면 모듈은 터미널과 데스크톱 화면에만 있음.
  const canDrag = e.surface === 'desktop' || e.surface === 'terminal'

  const dueToday = state.tasks.filter(
    task => !task.overdue && task.due?.slice(0, 10) === day.today,
  ).length
  const overdue = state.tasks.filter(task => task.overdue).length
  const doneCount = state.finished.filter(task => task.status === 'done').length

  // 진행 막대에서 끝낸 일이 차지하는 칸: 끝낸 일이 있으면 한 칸 이상.
  const filled = Math.max(
    1,
    Math.round((BAR * doneCount) / (doneCount + state.tasks.length)),
  )

  const summary = () => {
    if (state.tasks.length === 0 && state.finished.length === 0) return null

    return (
      <Box flexDirection="column">
        <Box>
          <Text bold>{`남은 일 ${state.tasks.length}`}</Text>
          {dueToday > 0 && <Text dimColor> · </Text>}
          {dueToday > 0 && <Text color="yellow">{`오늘 마감 ${dueToday}`}</Text>}
          {overdue > 0 && <Text dimColor> · </Text>}
          {overdue > 0 && <Text color="red">{`기한 지남 ${overdue}`}</Text>}
        </Box>
        {doneCount > 0 && (
          <Box>
            <Text color="green">{'━'.repeat(filled)}</Text>
            <Text dimColor>{'━'.repeat(BAR - filled)}</Text>
            <Text dimColor>{` 최근 3일 ${doneCount}개 끝냄`}</Text>
          </Box>
        )}
      </Box>
    )
  }

  const dueCell = (row: TableRow) => (
    <Box width={WIDTHS.due}>
      <Text
        bold={row.isOverdue || row.isDueToday}
        color={row.isOverdue ? 'red' : row.isDueToday ? 'yellow' : undefined}
        dimColor={!row.isOverdue && !row.isDueToday}
      >
        {row.due}
      </Text>
    </Box>
  )

  const table = () => {
    if (state.tasks.length === 0) return null
    if (e.surface === 'desktop' || e.surface === 'terminal') {
      const { Client } = $.ui.resolve(e)
      const props: TableProps = {
        rows,
        options: OPTIONS,
        widths: WIDTHS,
        total: state.tasks.length,
      }

      return <Client key={TABLE} module="./table.tsx" props={props} />
    }
    // 순서를 옮길 때 기준으로 삼는 이웃에서 번호가 중복된 할 일을 뺌.
    const movable = state.tasks.filter(task => !repeated.has(task.id))
    const first = state.tasks[0]

    return (
      <Box flexDirection="column">
        <Box>
          <Box width={WIDTHS.id}>
            <Text bold>번호</Text>
          </Box>
          <Box width={WIDTHS.status}>
            <Text bold>상태</Text>
          </Box>
          <Box flexGrow={1}>
            <Text bold>{`할 일 ${state.tasks.length}`}</Text>
          </Box>
          <Box width={WIDTHS.due}>
            <Text bold>마감</Text>
          </Box>
          <Box width={WIDTHS.created}>
            <Text bold>생성</Text>
          </Box>
        </Box>
        {shown.map((task, index) => {
          const row = rows[index]
          if (row === undefined) return null
          // 번호가 같은 할 일은 어느 파일을 바꿀지 정할 수 없으므로 동작을 주지 않음.
          if (row.isRepeated) {
            return (
              <Box>
                <Box width={WIDTHS.id}>
                  <Text color="yellow">{`#${row.id}`}</Text>
                </Box>
                <Box width={WIDTHS.status}>
                  {dot(row.status)}
                  <Text>{STATUS[row.status]}</Text>
                </Box>
                <Box flexGrow={1} flexShrink={1}>
                  <Text color="yellow" wrap="truncate-end">
                    {`${row.title} (번호 중복)`}
                  </Text>
                </Box>
                {dueCell(row)}
                <Box width={WIDTHS.created}>
                  <Text dimColor>{row.created}</Text>
                </Box>
              </Box>
            )
          }
          const prev = movable[movable.indexOf(task) - 1]
          const next = movable[movable.indexOf(task) + 1]
          const order = task.order

          return (
            <Box>
              <Box width={WIDTHS.id}>
                <Text dimColor>{`#${row.id}`}</Text>
              </Box>
              <Box width={WIDTHS.status}>
                {dot(task.status)}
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
                  <Text wrap="truncate-end">{row.title}</Text>
                </Button>
              </Box>
              {dueCell(row)}
              <Box width={WIDTHS.created}>
                <Text dimColor>{row.created}</Text>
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
    const ended = shortDate(task.endedAt.slice(0, 10), day.year)
    const isRepeated = repeated.has(task.id)

    return (
      <Box>
        {canDrag && <Box width={WIDTHS.handle} />}
        <Box width={WIDTHS.id}>
          <Text dimColor>{`#${task.id}`}</Text>
        </Box>
        <Box width={WIDTHS.status}>
          {dot(task.status)}
          {isRepeated ? (
            <Text>{STATUS[task.status]}</Text>
          ) : (
            <Select
              key={`status-${task.id}`}
              options={OPTIONS}
              value={task.status}
              onSelect={value =>
                setStatus($, config, task.id, task.status, value)
              }
            />
          )}
        </Box>
        <Box flexGrow={1} flexShrink={1}>
          {isRepeated ? (
            <Text color="yellow" wrap="truncate-end">
              {`${task.title} (번호 중복)`}
            </Text>
          ) : (
            <Button
              key={`open-${task.id}`}
              plain
              onPress={() => select($, config, task.id)}
            >
              <Text dimColor strikethrough wrap="truncate-end">
                {task.title}
              </Text>
            </Button>
          )}
        </Box>
        <Box width={WIDTHS.due}>
          <Text dimColor>{ended}</Text>
        </Box>
        <Box width={WIDTHS.created}>
          <Text dimColor>{createdLabel(task.created, day.year)}</Text>
        </Box>
      </Box>
    )
  }

  return (
    <Box flexDirection="column">
      {error}
      {summary()}
      {state.tasks.length === 0 && <Text>할 일이 없음</Text>}
      {state.tasks.length === 0 && (
        <Text dimColor>대화에 내용을 던지면 할 일로 등록됩니다.</Text>
      )}
      {state.tasks.length > 0 && (
        <Box flexDirection="column" borderStyle="round" paddingX={1}>
          {table()}
          {rest > 0 && (
            <Button
              key="more"
              label={`더 보기 (${rest}개 남음)`}
              onPress={() => more($)}
            />
          )}
        </Box>
      )}
      {finished.length > 0 && (
        <Box flexDirection="column" borderStyle="round" borderDimColor paddingX={1}>
          <Box>
            {canDrag && <Box width={WIDTHS.handle} />}
            <Box flexGrow={1}>
              <Text dimColor bold>
                {`끝난 할 일 ${state.finished.length} · 최근 3일`}
              </Text>
            </Box>
            <Box width={WIDTHS.due}>
              <Text dimColor>끝난 날</Text>
            </Box>
            <Box width={WIDTHS.created}>
              <Text dimColor>생성</Text>
            </Box>
          </Box>
          {finished.map(finishedRow)}
          {restFinished > 0 && (
            <Button
              key="more-finished"
              label={`끝난 할 일 더 보기 (${restFinished}개 남음)`}
              onPress={() => moreFinished($)}
            />
          )}
        </Box>
      )}
      {(state.sync?.conflicts ?? 0) > 0 && (
        <Text color="yellow">
          {`충돌 보관함 ${state.sync?.conflicts ?? 0} · 터미널에서 tooktak conflicts`}
        </Text>
      )}
      {typeof state.sync?.lastError === 'string' && (
        <Text dimColor>{`동기화 실패: ${state.sync.lastError}`}</Text>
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
