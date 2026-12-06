# Data Model: 패널 개편

**Date**: 2026-12-06 | **Plan**: [plan.md](plan.md)

- 이 기능은 저장되는 데이터를 새로 만들지 않음
- 할 일의 항목과 상태 전환 규칙은 기능 001의 [data-model.md](../001-task-file-store/data-model.md)를 그대로 따름
- 이 문서는 패널이 세션 안에서만 들고 있는 값과 화면 모듈과 주고받는 값을 정함

## 1. 패널 상태 (`PanelState`)

기능 002의 패널 상태에서 바뀌는 항목만 적음. 위치는 `plugin/types/index.d.ts`.

| 항목 | 타입 | 바뀐 점 | 설명 |
|---|---|---|---|
| `tasks` | `TaskSummary[]` | 뜻이 좁아짐 | 끝나지 않은 할 일(`inbox`, `todo`, `doing`), 코어가 돌려준 순서 |
| `finished` | `FinishedTask[]` | 새로 추가 | 끝난 시각이 72시간 안인 `done`, `cancelled`, 끝난 시각이 늦은 것부터 |
| `shown` | `number` | 그대로 | 표가 보여 주는 행의 수, 50에서 시작 |
| `shownFinished` | `number` | 새로 추가 | 끝난 할 일 영역이 보여 주는 행의 수, 50에서 시작 |
| `lastDone` | `UndoEntry \| null` | 삭제 | 30초 되돌리기 안내를 없앰 (FR-013) |

- `UndoEntry` 타입도 지움
- 상태의 모양 꼬리표는 `panel-3`
- 나머지 항목(`isOpen`, `connection`, `problems`, `selected`, `error`)은 그대로

## 2. 끝난 할 일 (`FinishedTask`)

- `TaskSummary`에 `endedAt` 하나를 더한 값

| 항목 | 타입 | 규칙 |
|---|---|---|
| `endedAt` | `string` | `completed`가 있으면 그 값, 없으면 `updated` (FR-011) |

- 포함 조건: 상태가 `done`이나 `cancelled`이고 `지금 - endedAt < 72시간` (FR-008)
- 지금 시각은 `$.clock.now()`
- 정렬: `endedAt`이 늦은 것부터, 같으면 번호가 큰 것부터 (FR-009)
- 72시간보다 전에 끝난 할 일은 패널 상태에 넣지 않음
- 파일에 저장하지 않는 값, 다시 읽을 때마다 계산함

## 3. 표의 행 (`TableRow`)

- hooks 모듈이 화면 모듈에 넘기는 props의 한 행
- 화면 모듈에는 화면에 필요한 값만 넘김

| 항목 | 타입 | 설명 |
|---|---|---|
| `id` | `number` | 번호 |
| `title` | `string` | 제목 |
| `status` | `Status` | 상태 |
| `order` | `number \| null` | 순서 |
| `due` | `string` | 보여 줄 마감일, 없으면 빈 글 |
| `isOverdue` | `boolean` | 기한이 지났는지 |
| `isRepeated` | `boolean` | 번호가 다른 할 일과 같은지, 참이면 상태 선택과 손잡이를 주지 않음 |

props 전체:

| 항목 | 타입 | 설명 |
|---|---|---|
| `rows` | `TableRow[]` | 보이는 행 (`shown`개까지) |
| `columns` | `number` | 패널의 폭 (`bodyColumns`) |

## 4. 화면 모듈이 보내는 값 (`TableMessage`)

- 화면 모듈이 `surface.post`로 보내고 hooks 모듈의 `ui.message` 훅이 받음
- 훅은 값을 검증한 뒤에만 명령을 실행함 (research.md R7)

| `kind` | 나머지 항목 | 실행하는 것 | 검증 |
|---|---|---|---|
| `status` | `id`, `value` | `tooktak edit <id> --status=<value>` | `id`가 표에 있고 번호 중복이 아님, `value`가 다섯 상태 중 하나이고 지금 상태와 다름 |
| `move` | `id`, `to` | `tooktak edit <id> --order=<n>` | `id`와 `to`가 표에 있고 서로 다름, 둘 다 번호 중복이 아니고 `order`가 있음 |
| `open` | `id` | `tooktak show <id>` 뒤 상세 보기 | `id`가 표에 있음 |

- `move`의 `n` (research.md R2)
  - `id`의 행이 `to`의 행보다 아래에 있으면 `to`의 `order`
  - `id`의 행이 `to`의 행보다 위에 있으면 `to`의 `order + 1`
- 검증에 걸린 값은 실행하지 않고 저장 폴더를 다시 읽음

## 5. 화면 모듈의 상태 (`TableState`)

- 화면 모듈 안에서만 쓰고 hooks 모듈과 공유하지 않음

| 항목 | 타입 | 설명 |
|---|---|---|
| `held` | `TableRow[] \| null` | 끄는 동안 고정한 행 목록, 끌지 않으면 `null` (FR-018) |
| `from` | `number \| null` | 끌고 있는 행의 위치 |
| `over` | `number \| null` | 포인터 아래의 행 위치 |

## 6. 상태 전환

- 패널은 상태 값만 넘기고 나머지는 코어가 정함 (FR-005)
- 패널에서 보이는 결과

| 바꾸기 전 | 바꾼 뒤 | 패널에서 보이는 결과 |
|---|---|---|
| 끝나지 않은 상태 | 끝나지 않은 다른 상태 | 표의 같은 자리에 남고 상태만 바뀜 |
| 끝나지 않은 상태 | `done`, `cancelled` | 표에서 빠지고 끝난 할 일 영역의 맨 위에 나옴 |
| `done`, `cancelled` | 끝나지 않은 상태 | 끝난 할 일 영역에서 빠지고 표의 맨 뒤에 나옴 |
| `done` | `cancelled` 또는 그 반대 | 끝난 할 일 영역에 남고 끝난 시각이 바꾼 시각이 됨 |
