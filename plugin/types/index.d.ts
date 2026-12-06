/** 플러그인이 `tooktak`을 실행할 수 있는지 나타내는 연결 상태. */
export type Connection = 'not_set' | 'missing' | 'no_cli' | 'ready'

export type Status = 'inbox' | 'todo' | 'doing' | 'done' | 'cancelled'

/** `pending`: 파일이 아직 이 기기에 없고 Google Drive에는 있음. */
export type Attachment = { path: string; exists: boolean; pending?: boolean }

/** `tooktak list --json`의 `sync`에서 패널이 쓰는 값. */
export type SyncInfo = {
  connected: boolean
  /** 충돌 보관함의 사본 수. */
  conflicts: number
  /** 마지막 동기화가 실패한 원인. 성공했으면 null. */
  lastError: string | null
}

/** `tooktak list --json`의 `tasks` 항목. */
export type TaskSummary = {
  id: number
  title: string
  status: Status
  order: number | null
  due: string | null
  overdue: boolean
  created: string
  updated: string
  completed: string | null
  links: string[]
  attachments: Attachment[]
  file: string
}

/** `tooktak show --json`의 `task`. */
export type TaskDetail = TaskSummary & {
  detail: string
  source_text: string | null
}

/** `tooktak list --json`의 `problems` 항목. */
export type Problem = { kind: string; file: string; message: string }

/** 최근에 끝난 할 일. `endedAt`은 완료 시각, 없으면 수정 시각. */
export type FinishedTask = TaskSummary & { endedAt: string }

/** 표의 한 행. 화면 모듈에 넘기므로 화면에 필요한 값만 담음. */
export type TableRow = {
  id: number
  title: string
  status: Status
  order: number | null
  /** 보여 줄 마감일. 오늘과 내일은 "오늘", "내일"로 바꿈. 없으면 빈 글. */
  due: string
  isOverdue: boolean
  /** 마감일이 오늘이고 기한이 지나지 않았는지. */
  isDueToday: boolean
  /** 보여 줄 생성일. */
  created: string
  /** 상태 표시 점의 색. null이면 흐리게 그림. */
  dot: string | null
  /** 번호가 다른 할 일과 같은지. 참이면 상태 선택과 손잡이를 주지 않음. */
  isRepeated: boolean
}

export type StatusOption = { value: Status; label: string }

/** hooks 모듈이 표를 그리는 화면 모듈에 넘기는 값. */
export type TableProps = {
  rows: TableRow[]
  options: StatusOption[]
  /** 끝나지 않은 할 일의 수. 열의 이름 옆에 보여 줌. */
  total: number
  widths: {
    handle: number
    id: number
    status: number
    due: number
    created: number
  }
}

/** 화면 모듈이 hooks 모듈에 보내는 값. 받는 쪽에서 검증함. */
export type TableMessage =
  | { kind: 'status'; id: number; value: Status }
  | { kind: 'move'; id: number; to: number }
  | { kind: 'open'; id: number }

export type PanelState = {
  /** `/tooktak`으로 패널을 연 적이 있는지. 열기 전에는 주기적으로 읽지 않음. */
  isOpen: boolean
  connection: Connection
  /** 끝나지 않은 할 일. 코어가 돌려준 순서. */
  tasks: TaskSummary[]
  /** 끝난 지 72시간이 지나지 않은 할 일. 끝난 시각이 늦은 것부터. */
  finished: FinishedTask[]
  problems: Problem[]
  /** 동기화 상태. 읽기 전에는 null. */
  sync: SyncInfo | null
  shown: number
  shownFinished: number
  selected: TaskDetail | null
  error: string | null
}

declare module 'claude-code' {
  interface PluginState {
    tooktak: { panel: Shaped<PanelState> }
  }
}
