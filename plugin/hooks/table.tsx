import type { ClientModule } from 'claude-code'

import type { TableMessage, TableProps, TableRow } from '../types'

type State = {
  /** 끄는 동안 고정한 행 목록. 끌지 않으면 null. */
  held: TableRow[] | null
  /** 끌고 있는 행의 위치. */
  from: number | null
  /** 포인터 아래의 행 위치. */
  over: number | null
}

const IDLE: State = { held: null, from: null, over: null }

// 첫 줄은 열의 이름이므로 행은 그 아래부터 시작함.
const HEADER = 1

/**
 * 끝나지 않은 할 일의 표. 손잡이 열을 누른 채 끌어 다른 행에 놓으면 순서를 옮김.
 * 여기에는 `$`가 없으므로 상태 변경, 순서 변경, 상세 보기를 hooks 모듈에 보내기만 함.
 */
const Table: ClientModule<TableProps, State> = (props, surface) => {
  const { Box, Text, Button, Select } = surface.elements
  const state = surface.state ?? IDLE
  // 끄는 동안에는 바깥의 변경으로 행이 움직이지 않도록 잡아 둔 목록을 그림.
  const rows = state.held ?? props.rows
  const { widths } = props
  const send = (message: TableMessage): void => surface.post(message)

  // 행의 높이가 한 칸이 아닌 화면에서는 영역의 높이에서 행 하나의 높이를 구함.
  const height =
    rows.length > 0 && surface.rows > HEADER + rows.length
      ? (surface.rows - HEADER) / rows.length
      : 1
  const rowAt = (y: number): number | null => {
    const index = Math.floor((y - HEADER) / height)

    return y >= HEADER && index >= 0 && index < rows.length ? index : null
  }
  const canMove = (index: number | null): index is number =>
    index !== null && rows[index]?.isRepeated === false

  surface.onPointer(e => {
    const y = e.fine?.y ?? e.y

    if (e.type === 'down') {
      // 손잡이 열에서 누른 것만 드래그로 봄: 상태 선택과 제목을 누르는 동작과 겹치지 않게 함.
      const from = e.x < widths.handle ? rowAt(y) : null
      if (canMove(from) && rows.length > 1) {
        surface.setState({ held: rows, from, over: from })
      }

      return
    }
    if (state.from === null) return
    if (e.type === 'move') {
      const over = rowAt(y)
      if (over !== state.over) surface.setState({ ...state, over })

      return
    }
    if (e.type === 'up') {
      const to = rowAt(y)
      const moved = rows[state.from]
      const target = to === null ? undefined : rows[to]
      if (
        moved !== undefined &&
        target !== undefined &&
        to !== state.from &&
        canMove(to)
      ) {
        send({ kind: 'move', id: moved.id, to: target.id })
      }
      surface.setState(IDLE)
    }
  })

  return (
    <Box flexDirection="column">
      <Box>
        <Box width={widths.handle} />
        <Box width={widths.id}>
          <Text bold>번호</Text>
        </Box>
        <Box width={widths.status}>
          <Text bold>상태</Text>
        </Box>
        <Box flexGrow={1}>
          <Text bold>{`할 일 ${props.total}`}</Text>
        </Box>
        <Box width={widths.due}>
          <Text bold>마감</Text>
        </Box>
        <Box width={widths.created}>
          <Text bold>생성</Text>
        </Box>
      </Box>
      {rows.map((row, index) => {
        const isDragged = state.from === index
        const isTarget =
          state.from !== null &&
          state.over === index &&
          !isDragged &&
          !row.isRepeated
        const dot = (
          <Text color={row.dot ?? undefined} dimColor={row.dot === null}>
            {'● '}
          </Text>
        )
        const due = (
          <Box width={widths.due}>
            <Text
              bold={row.isOverdue || row.isDueToday}
              color={row.isOverdue ? 'red' : row.isDueToday ? 'yellow' : undefined}
              dimColor={!row.isOverdue && !row.isDueToday}
            >
              {row.due}
            </Text>
          </Box>
        )
        const created = (
          <Box width={widths.created}>
            <Text dimColor>{row.created}</Text>
          </Box>
        )

        if (row.isRepeated) {
          const label =
            props.options.find(option => option.value === row.status)?.label ??
            row.status

          return (
            <Box>
              <Box width={widths.handle} />
              <Box width={widths.id}>
                <Text color="yellow">{`#${row.id}`}</Text>
              </Box>
              <Box width={widths.status}>
                {dot}
                <Text>{label}</Text>
              </Box>
              <Box flexGrow={1} flexShrink={1}>
                <Text color="yellow" wrap="truncate-end">
                  {`${row.title} (번호 중복)`}
                </Text>
              </Box>
              {due}
              {created}
            </Box>
          )
        }

        return (
          <Box backgroundColor={isTarget ? 'green' : undefined}>
            <Box width={widths.handle}>
              <Text inverse={isDragged} dimColor={!isDragged && !isTarget}>
                {isTarget ? '▶' : rows.length > 1 ? '⠿' : ' '}
              </Text>
            </Box>
            <Box width={widths.id}>
              <Text dimColor inverse={isDragged}>{`#${row.id}`}</Text>
            </Box>
            <Box width={widths.status}>
              {dot}
              <Select
                key={`status-${row.id}`}
                options={props.options}
                value={row.status}
                onSelect={value => {
                  const picked = props.options.find(
                    option => option.value === value,
                  )
                  if (picked !== undefined && picked.value !== row.status) {
                    send({ kind: 'status', id: row.id, value: picked.value })
                  }
                }}
              />
            </Box>
            <Box flexGrow={1} flexShrink={1}>
              <Button
                key={`open-${row.id}`}
                plain
                onPress={() => send({ kind: 'open', id: row.id })}
              >
                <Text wrap="truncate-end" inverse={isDragged}>
                  {row.title}
                </Text>
              </Button>
            </Box>
            {due}
            {created}
          </Box>
        )
      })}
    </Box>
  )
}

export default Table
