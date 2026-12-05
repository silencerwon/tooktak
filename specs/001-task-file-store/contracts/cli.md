# Contract: 명령줄 인터페이스

**Feature**: `001-task-file-store` | **Date**: 2026-12-05

- 실행 파일 `tooktak`의 명령, 출력, 종료 코드 규격
- 사용자, Claude 스킬, 이후의 MCP 서버가 이 규격에 의존함

## 공통 옵션

| 옵션 | 설명 |
|---|---|
| `--store <경로>` | 저장 폴더, 없으면 환경 변수 `TOOKTAK_STORE`를 씀 |
| `--json` | 결과를 JSON으로 출력 |
| `--help`, `--version` | 도움말, 버전 |

- 저장 폴더를 정할 수 없으면 종료 코드 2로 끝내고 지정 방법을 안내함 (오류 종류 `StoreNotSet`)
- 저장 폴더가 없으면 `add` 명령만 폴더를 만듦
  - 다른 명령은 종료 코드 1로 끝냄

## 명령

### `tooktak add <제목>`

| 옵션 | 설명 |
|---|---|
| `--detail <글>` | 상세, 줄바꿈으로 끝나지 않으면 줄바꿈을 붙여 저장 |
| `--order <n>` | 순서, 없으면 맨 뒤 |
| `--due <날짜>` | 마감일 |
| `--status <상태>` | 상태, 없으면 `todo` |
| `--link <주소>` | 원문 링크, 여러 번 지정 가능 |
| `--attach <파일>` | 첨부 파일, 여러 번 지정 가능 |
| `--source-text <글>` | 원문 텍스트 |
| `--source-file <파일>` | 원문 텍스트를 파일에서 읽음, `-`는 표준 입력 |

- 결과: 등록한 할 일 (관련 요구 사항: FR-001~FR-010, FR-021)

### `tooktak list`

| 옵션 | 설명 |
|---|---|
| `--status <상태>` | 상태로 거름, 여러 번 지정 가능 |
| `--due <조건>` | `today`, `week`, `overdue` 중 하나 |
| `--all` | 끝난 할 일까지 모두 보여 줌 |
| `--search <글>` | 제목에 이 글이 들어 있는 할 일만 보여 줌 |

- 옵션이 없으면 기본 목록 (FR-020)
- `--search`는 NFC로 맞추고 대소문자를 무시해 비교함, 빈 글은 조건 없음과 같음 (기능 002에서 추가)
  - 다른 옵션과 함께 쓰면 모든 조건을 만족하는 할 일만 보여 줌
- 정렬: 순서 값이 작은 순, 순서가 같으면 번호가 작은 순
  - 순서가 없는 할 일은 뒤에 두고 번호가 큰 순으로 정렬함
- 결과: 할 일 목록과 문제 목록 (FR-019, FR-027)

### `tooktak show <번호>`

- 결과: 할 일의 모든 항목, 상세, 원문 텍스트 (FR-018)

### `tooktak edit <번호>`

| 옵션 | 설명 |
|---|---|
| `--title <글>` | 제목 |
| `--detail <글>` | 상세 |
| `--order <n>` | 순서 |
| `--due <날짜>`, `--no-due` | 마감일 지정, 마감일 지움 |
| `--status <상태>` | 상태 |
| `--link <주소>`, `--remove-link <주소>` | 원문 링크 추가, 제거 |
| `--attach <파일>`, `--detach <파일 이름>` | 첨부 파일 추가, 제거 |
| `--source-text <글>`, `--source-file <파일>`, `--no-source-text` | 원문 텍스트 지정, 지움 |

- 옵션을 하나도 주지 않으면 종료 코드 2 (오류 종류 `NothingToEdit`)
- 지정한 값이 현재 값과 같으면 파일을 바꾸지 않음
- 결과: 수정한 할 일 (FR-008, FR-010, FR-011, FR-018, FR-021)

### `tooktak rm <번호>`

- 할 일과 첨부 파일을 휴지통으로 옮김 (FR-023)
- 결과: 옮긴 할 일의 번호와 제목

### `tooktak trash`

| 옵션 | 설명 |
|---|---|
| `--search <글>` | 제목에 이 글이 들어 있는 할 일만 보여 줌, 규칙은 `list`와 같음 (기능 002에서 추가) |

- 결과: 휴지통에 있는 할 일 목록

### `tooktak restore <번호>`

- 휴지통의 할 일을 복구함
- 번호, 항목, 순서, 첨부 파일을 삭제 전 그대로 되돌림
  - 순서가 다른 할 일과 겹치면 목록에서 번호가 작은 할 일이 먼저 나옴
- 결과: 복구한 할 일

### `tooktak purge <번호>`

| 옵션 | 설명 |
|---|---|
| `--yes` | 확인 질문 없이 실행 |

- 휴지통의 할 일 하나를 영구 삭제함
- `--yes`가 없고 터미널에서 실행하면 확인 질문을 함
- `--yes`가 없고 터미널이 아니면 종료 코드 2로 끝냄 (오류 종류 `ConfirmationRequired`)
  - 확인 질문에 `y`가 아닌 답을 해도 같은 오류로 끝냄
- 결과: 삭제한 할 일의 번호와 제목

## 입력 형식

- 상태: `inbox`, `todo`, `doing`, `done`, `cancelled`
  - 한국어 표시 이름(`미분류`, `할 일`, `진행 중`, `완료`, `취소`)도 받음
- 마감일
  - `YYYY-MM-DD`
  - `YYYY-MM-DD HH:MM` 또는 `YYYY-MM-DDTHH:MM`, 현지 시간대로 해석
  - RFC 3339 날짜와 시각
  - `today`, `tomorrow`

## 출력

### 사람이 읽는 형태 (기본)

- 결과는 표준 출력, 문제 목록과 오류는 표준 오류로 씀
- 상태는 한국어 표시 이름으로 보여 줌
- 기한이 지난 할 일에는 "기한 지남"을 붙임
- 없는 첨부 파일에는 "(파일 없음)"을 붙임

### JSON (`--json`)

- 표준 출력에 JSON 객체 하나를 씀
- 성공

```json
{
  "ok": true,
  "task": { "id": 2, "title": "치과 예약", "status": "todo", "order": 1,
            "due": "2026-12-10", "overdue": false,
            "created": "2026-12-05T10:00:00+09:00",
            "updated": "2026-12-05T10:30:00+09:00", "completed": null,
            "detail": "스케일링 예약.",
            "links": ["https://example.com/reservation"],
            "attachments": [{ "path": "attachments/0002/capture.png", "exists": true }],
            "source_text": "원문 그대로의 글",
            "file": "tasks/0002-치과-예약.md" },
  "problems": []
}
```

- `list`와 `trash`는 `task` 대신 `tasks` 배열을 씀
  - 목록의 할 일에는 `detail`과 `source_text`를 넣지 않음
- 문제 목록

```json
{ "kind": "unreadable", "file": "tasks/broken.md", "message": "프론트매터가 닫히지 않음" }
```

- 실패

```json
{ "ok": false, "error": { "kind": "TaskNotFound", "message": "번호 7인 할 일이 없음" } }
```

- `kind` 값은 [data-model.md](../data-model.md)의 오류 종류와 문제 종류를 따름
  - 명령줄에만 있는 오류 종류: `StoreNotSet`, `NothingToEdit`, `ConfirmationRequired`, `SourceFileUnreadable`
  - `SourceFileUnreadable`: `--source-file`의 파일을 읽을 수 없거나 UTF-8이 아님, 종료 코드 2
- `purge`의 `task`에는 `id`와 `title`만 넣음
- 키를 추가하는 변경은 호환되는 변경으로 봄
  - 키를 없애거나 뜻을 바꾸는 변경은 호환되지 않는 변경으로 봄

## 종료 코드

| 코드 | 뜻 |
|---|---|
| 0 | 성공 (문제 목록이 있어도 0) |
| 1 | 실행 오류: 없는 번호, 중복된 번호, 저장 폴더 오류, 파일 오류 |
| 2 | 입력 오류: 잘못된 값, 빠진 인자, 확인 없는 영구 삭제 |

- 실패하면 어떤 파일도 바꾸지 않음 (FR-029)
