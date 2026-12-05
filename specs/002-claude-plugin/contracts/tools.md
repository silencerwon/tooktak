# Contract: Claude가 쓰는 도구

**Feature**: `002-claude-plugin` | **Date**: 2026-12-06

- 플러그인이 등록하는 도구의 이름, 입력, 출력 규격
- Claude와 스킬 문서가 이 규격에 의존함
- 모든 도구는 [기능 001의 명령](../../001-task-file-store/contracts/cli.md)을 `--json`으로 실행한 결과를 돌려줌

## 공통

- 도구 이름은 `mcp__tooktak__<이름>`
- 성공하면 명령의 JSON 출력에서 `ok`를 뺀 나머지를 JSON 글로 돌려줌
  - `problems`가 비어 있지 않으면 함께 돌려줌 (FR-031)
- 실패하면 도구 호출의 오류로 `{ kind, message }`를 JSON 글로 돌려줌
  - `kind`는 기능 001의 오류 종류와 아래 표의 종류
- 스킬 문서를 읽지 않은 대화에서도 지켜야 하는 규칙은 도구의 설명에도 적음
  - `search`: 결과가 둘 이상이면 바꾸지 않고 후보의 번호와 제목을 보여 주며 물음 (FR-024)
  - `remove`: 옮긴 뒤 복구하는 방법을 알려 줌
  - `remove`, `trash`: 영구 삭제 요청에는 명령줄의 `tooktak purge <번호>`를 안내함 (FR-026)
- 실패한 호출은 어떤 파일도 바꾸지 않음
  - `pasted:<n>`을 넘기려고 `.tooktak-inbox/`에 쓴 임시 파일은 성공과 실패에 관계없이 지움

| 플러그인의 오류 종류 | 조건 |
|---|---|
| `StoreNotSet` | 저장 폴더를 지정하지 않음 |
| `StoreUnavailable` | 지정한 저장 폴더가 없음 |
| `CliUnavailable` | `tooktak` 실행 파일을 실행할 수 없음 |
| `UnknownPastedImage` | `attach`의 `pasted:<n>`에 해당하는 이미지가 없음 |
| `UnknownPrompt` | `source_text`의 `prompt:<n>`에 해당하는 글이 없음 |
| `InvalidInput` | 필수 입력이 없거나 입력의 형식(문자열, 정수, 목록)이 다름 |
| `InboxUnwritable` | `pasted:<n>`의 이미지를 `.tooktak-inbox/`에 파일로 쓸 수 없음 |
| `UnexpectedOutput` | `tooktak`의 출력이 JSON이 아님 |

## 도구

### `list` (읽기 전용)

| 입력 | 타입 | 설명 |
|---|---|---|
| `status` | 문자열 목록 | 상태로 거름 |
| `due` | `today`, `week`, `overdue` | 마감 기한으로 거름 |
| `all` | 불리언 | 끝난 할 일까지 포함 |
| `search` | 문자열 | 제목에 이 글이 들어 있는 할 일만 |

- 출력: `tasks`(번호, 제목, 상태, 순서, 마감일, 기한 지남 여부 등), `problems`
- 입력이 없으면 기본 목록

### `show` (읽기 전용)

| 입력 | 타입 | 설명 |
|---|---|---|
| `id` | 정수, 필수 | 번호 |

- 출력: `task`(모든 항목, 상세, 원문 텍스트)

### `add`

| 입력 | 타입 | 설명 |
|---|---|---|
| `title` | 문자열, 필수 | 제목, 1~200자 |
| `detail` | 문자열 | 상세 |
| `due` | 문자열 | `YYYY-MM-DD` 또는 `YYYY-MM-DD HH:MM` |
| `order` | 정수 | 순서, 없으면 맨 뒤 |
| `status` | 문자열 | 없으면 `todo`, 정리하지 못한 내용은 `inbox` |
| `links` | 문자열 목록 | 원문 링크 |
| `attach` | 문자열 목록 | 파일의 절대 경로 또는 `pasted:<n>` |
| `source_text` | 문자열 | `prompt:<n>`이면 그 프롬프트의 글 전체, 그 밖에는 이 글을 그대로 원문 텍스트로 보관 |

- 출력: `task`(등록한 할 일)
- 한 번의 호출은 할 일 하나를 등록함
  - 던진 내용에 할 일이 여러 개면 Claude가 여러 번 호출함

### `edit`

| 입력 | 타입 | 설명 |
|---|---|---|
| `id` | 정수, 필수 | 번호 |
| `title`, `detail`, `order`, `status` | `add`와 같음 | 지정한 항목만 바뀜 |
| `due` | 문자열 또는 `null` | `null`이면 마감일을 지움 |
| `add_links`, `remove_links` | 문자열 목록 | 원문 링크 추가, 제거 |
| `attach` | 문자열 목록 | 첨부 파일 추가 |
| `detach` | 문자열 목록 | 제거할 첨부 파일의 이름 |
| `source_text` | 문자열 또는 `null` | `add`와 같음, `null`이면 원문 텍스트를 지움 |

- 출력: `task`(수정한 할 일)
- `id` 말고 아무것도 없으면 오류 `NothingToEdit`

### `remove`

| 입력 | 타입 | 설명 |
|---|---|---|
| `id` | 정수, 필수 | 번호 |

- 할 일과 첨부 파일을 휴지통으로 옮김
- 출력: `task`(옮긴 할 일)

### `restore`

| 입력 | 타입 | 설명 |
|---|---|---|
| `id` | 정수, 필수 | 번호 |

- 출력: `task`(복구한 할 일)

### `trash` (읽기 전용)

| 입력 | 타입 | 설명 |
|---|---|---|
| `search` | 문자열 | 제목에 이 글이 들어 있는 할 일만 |

- 출력: `tasks`(휴지통의 할 일)

## 제공하지 않는 도구

- 영구 삭제(`purge`)는 도구로 제공하지 않음 (FR-026)
- 저장 폴더를 바꾸는 도구는 제공하지 않음
  - 저장 폴더는 사용자가 설정 화면이나 `/tooktak store`로 지정함

## 호환성

- 입력 항목과 출력 키를 추가하는 변경은 호환되는 변경
- 항목을 없애거나 뜻을 바꾸는 변경은 호환되지 않는 변경
