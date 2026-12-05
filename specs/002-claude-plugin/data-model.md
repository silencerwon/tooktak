# Data Model: Claude 플러그인

**Feature**: `002-claude-plugin` | **Date**: 2026-12-06

- 플러그인이 다루는 설정, 화면 상태, 도구 입력을 정리한 문서
- 할 일, 상태, 순서, 원문, 저장 폴더는 [기능 001의 data-model.md](../001-task-file-store/data-model.md)를 그대로 따름
- 플러그인은 할 일 데이터를 따로 보관하지 않음 (FR-029)

## 플러그인 설정 (PluginConfig)

| 항목 | 타입 | 필수 | 기본값 | 규칙 |
|---|---|---|---|---|
| `store` | 문자열 | 아니요 | 없음 | 저장 폴더의 절대 경로, 비어 있으면 "연결 안 됨" 상태 |
| `bin` | 문자열 | 아니요 | `tooktak` | 실행 파일의 이름이나 절대 경로 |

- 값은 Claude 앱의 플러그인 설정에 보관됨 (FR-002)
- `store`가 가리키는 폴더가 없으면 "저장 폴더 없음" 상태 (FR-003)

## 연결 상태 (Connection)

| 값 | 조건 | 패널과 도구의 동작 |
|---|---|---|
| `not_set` | `store`가 비어 있음 | 저장 폴더를 지정하는 방법을 안내, 명령을 실행하지 않음 |
| `missing` | `store`의 폴더가 없음 | 폴더를 찾을 수 없다고 안내, 폴더를 만들지 않음 |
| `no_cli` | `bin`을 실행할 수 없음 | 명령줄 도구의 설치 방법과 `bin` 설정을 안내 |
| `ready` | 명령이 정상 실행됨 | 정상 동작 |

## 패널 상태 (PanelState)

- `$.state`에 두는 값, 세션이 끝나면 사라짐

| 항목 | 타입 | 설명 |
|---|---|---|
| `isOpen` | 불리언 | `/tooktak`으로 패널을 연 적이 있는지, 열기 전에는 주기적으로 읽지 않음 |
| `connection` | Connection | 연결 상태 |
| `tasks` | TaskSummary 목록 | `tooktak list --json`의 `tasks` 그대로 |
| `problems` | Problem 목록 | `tooktak list --json`의 `problems` 그대로 |
| `shown` | 정수 | 지금 그리는 개수, 50에서 시작해 "더 보기"마다 50씩 늘어남 |
| `selected` | TaskDetail 또는 없음 | 상세 보기로 고른 할 일, `tooktak show --json`의 `task` 그대로 |
| `lastDone` | UndoEntry 또는 없음 | 방금 완료한 할 일 |
| `error` | 문자열 또는 없음 | 마지막 동작의 실패 원인 |

- `TaskSummary`와 `TaskDetail`의 항목은 [기능 001의 contracts/cli.md](../001-task-file-store/contracts/cli.md) "JSON" 절의 `task`와 같음
- 패널은 `tasks`를 다시 정렬하지 않음
  - 명령줄이 돌려준 순서가 곧 화면의 순서 (FR-014, FR-028)

## 되돌리기 항목 (UndoEntry)

| 항목 | 타입 | 설명 |
|---|---|---|
| `id` | 정수 | 완료한 할 일의 번호 |
| `title` | 문자열 | 완료한 할 일의 제목, "완료함" 줄에 보여 줌 |
| `status` | 상태 | 완료하기 전의 상태 |
| `order` | 정수 | 완료하기 전의 순서 |
| `expiresAt` | 시각 | 완료한 시각 + 30초 |

- 다른 할 일을 완료하면 새 항목으로 바뀜

## 붙여 넣은 이미지 (PastedImage)

- 모듈의 메모리에만 두는 값, 디스크에 쓰지 않음

| 항목 | 타입 | 설명 |
|---|---|---|
| `handle` | 문자열 | `pasted:<n>`, 세션 안에서 1부터 증가 |
| `filename` | 문자열 | 원래 파일 이름, 없으면 `capture-<n>.<확장자>` |
| `mediaType` | 문자열 | `image/png` 등 |
| `base64` | 문자열 | 이미지의 바이트 |

- 최근 10개만 보관하고 오래된 것부터 버림
- `add`나 `edit` 도구가 `handle`을 지정하면 그때 파일로 씀 ([research.md](research.md) R5)

## 보관한 프롬프트 글 (PastedPrompt)

- 모듈의 메모리에만 두는 값, 디스크에 쓰지 않음

| 항목 | 타입 | 설명 |
|---|---|---|
| `handle` | 문자열 | `prompt:<n>`, 세션 안에서 1부터 증가 |
| `text` | 문자열 | 사용자가 보낸 글 전체, 고치지 않음 |

- 최근 10개만 보관하고 오래된 것부터 버림
- 슬래시 명령으로 보낸 프롬프트는 보관하지 않음
- `add`나 `edit` 도구의 `source_text`가 `handle`이면 `text`를 원문 텍스트로 씀 ([research.md](research.md) R4)

## 도구 입력

- 도구별 입력과 출력의 규격은 [contracts/tools.md](contracts/tools.md)에 있음
- 입력값의 검증은 코어가 함
  - 플러그인은 형식(문자열, 정수, 목록)만 확인하고 값을 그대로 넘김

## 코어에 추가하는 것

| 대상 | 추가 | 규칙 |
|---|---|---|
| `Filter.search` | `Option<String>` | 제목에 이 글이 들어 있는 할 일만 고름 |
| `tooktak list` | `--search <글>` | NFC로 맞추고 대소문자를 무시해 비교, 빈 글은 조건 없음과 같음 |
| `tooktak trash` | `--search <글>` | 같은 규칙 |

- 상태, 마감 기한 조건과 함께 쓰면 모든 조건을 만족하는 할 일만 고름
