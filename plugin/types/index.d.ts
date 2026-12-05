/** 플러그인이 `tooktak`을 실행할 수 있는지 나타내는 연결 상태. */
export type Connection = 'not_set' | 'missing' | 'no_cli' | 'ready'

export type Status = 'inbox' | 'todo' | 'doing' | 'done' | 'cancelled'

export type Attachment = { path: string; exists: boolean }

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

/** 방금 완료한 할 일을 되돌리는 데 필요한 값. */
export type UndoEntry = {
  id: number
  title: string
  status: Status
  order: number
  expiresAt: number
}

export type PanelState = {
  /** `/tooktak`으로 패널을 연 적이 있는지. 열기 전에는 주기적으로 읽지 않음. */
  isOpen: boolean
  connection: Connection
  tasks: TaskSummary[]
  problems: Problem[]
  shown: number
  selected: TaskDetail | null
  lastDone: UndoEntry | null
  error: string | null
}

declare module 'claude-code' {
  interface PluginState {
    tooktak: { panel: Shaped<PanelState> }
  }
}
