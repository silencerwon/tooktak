# Data Model: 안드로이드 앱

**Feature**: `005-android-app` | **Date**: 2026-12-08

- 할 일 파일의 포맷은 바꾸지 않음: [기능 001](../001-task-file-store/contracts/file-format.md)과 [기능 004](../004-drive-sync/contracts/file-format.md)의 것을 그대로 씀
- 이 문서는 새로 생기는 것만 적음: 코어의 새 타입, 연결 계층이 내보내는 타입, 앱의 화면 상태

## 기기에 두는 것

| 위치 | 내용 | 지웠을 때 |
|---|---|---|
| `files/store/` | 저장 폴더 (`tasks/`, `attachments/`, `trash/`, `conflicts/`) | 연결되어 있으면 다음 동기화가 다시 받음 |
| `files/state/` | 기기별 동기화 기록 (기능 004의 `Record`) | 다음 동기화가 처음 연결한 것으로 다룸 |
| `cache/shared/` | 공유로 받은 사진의 임시 사본 | 열려 있는 폼의 첨부만 잃음 |
- 연결 여부는 동기화 기록이 있는지로 판단함: 따로 보관하는 설정 값이 없음 (research.md의 R13)

- 접근 토큰은 어디에도 쓰지 않음 (메모리에만 둠)

## 코어의 새 타입

### `query::DueState`

| 값 | 조건 |
|---|---|
| `None` | 마감일이 없거나 끝난 할 일 |
| `Overdue` | 기존의 `is_overdue`가 참 |
| `Today` | 지나지 않았고 마감일의 날짜가 `now`의 날짜와 같음 |
| `Later` | 그 밖 |

- `query::due_state(task: &Task, now: Timestamp) -> DueState`
- 연결 계층과 화면은 이 값을 계산하지 않고 옮기기만 함 (research.md의 R12)

### `dates::Resolved`

| 항목 | 타입 | 설명 |
|---|---|---|
| `date` | `NaiveDate` | 날짜 |
| `time` | `Option<NaiveTime>` | 표현에 시각이 있을 때의 시각 |

- 시간대를 담지 않음: 입력이 오늘 날짜뿐이어서 시간대를 알 수 없음 (research.md의 R13)
- `to_input()`: `YYYY-MM-DD` 또는 `YYYY-MM-DD HH:MM`, 등록과 수정의 마감일 입력으로 그대로 씀
- `dates::resolve(expression: &str, today: NaiveDate) -> Option<Resolved>`
  - 바꾸지 못하면 `None`
  - 같은 `expression`과 `today`에는 언제나 같은 결과 (FR-036)
  - 다루는 표현의 범위: [research.md](./research.md)의 R8

### `extract::Draft`

| 항목 | 타입 | 규칙 |
|---|---|---|
| `title` | `String` | 앞뒤 공백을 지움, 200자를 넘으면 200자로 자름, 비어 있을 수 있음 |
| `detail` | `String` | 비어 있을 수 있음 |
| `date_text` | `String` | 모델이 찾은 날짜 표현 그대로, 비어 있을 수 있음 |
| `due` | `Option<Resolved>` | `dates::resolve(date_text, today)`의 결과 |

- `extract::prompt(text: &str, has_image: bool, today: NaiveDate) -> String`
- `extract::parse(reply: &str, today: NaiveDate) -> Option<Draft>`
  - 응답에서 JSON 객체를 읽지 못하면 `None`
  - 제목, 상세, 날짜 표현이 모두 비어 있으면 `None`
- 형식: [contracts/extract.md](./contracts/extract.md)

## 연결 계층이 내보내는 타입

- 정의: [contracts/mobile-api.md](./contracts/mobile-api.md)
- 코어의 타입을 화면이 쓰기 좋은 모양으로 옮긴 것이고 새 규칙을 담지 않음

### `TaskRow` (목록의 한 줄)

| 항목 | 타입 | 출처 |
|---|---|---|
| `id` | `u32` | 번호 |
| `title` | `String` | 제목 |
| `status` | `TaskStatus` | 상태 (`Inbox`, `Todo`, `Doing`, `Done`, `Cancelled`) |
| `due` | `String?` | 마감일의 파일 표기 |
| `due_state` | `DueState` | `None`, `Later`, `Today`, `Overdue`, 코어의 `query::due_state`가 계산한 값을 그대로 옮김 |
| `has_attachments` | `bool` | 첨부 파일이 있는지 |

### `TaskDetail` (상세)

- `row`(`TaskRow`)에 더해 `detail`, `source_text`, `links`, `attachments`, `prev_ids`, `created`, `updated`
- `attachments`의 원소 `Attachment`
  - `name`: 파일 이름
  - `path`: 기기 안의 절대 경로
  - `present`: 파일이 기기에 있는지 (아직 받지 못한 첨부는 `false`)
  - `is_image`: 확장자로 판단함

### `TaskInput` (등록과 수정)

| 항목 | 타입 | 등록 | 수정 |
|---|---|---|---|
| `title` | `String?` | 필수 | 넣은 때만 바꿈 |
| `due` | `DueChange` | `Keep`은 없음과 같음 | `Keep`, `Clear`, `Set(String)` |
| `detail` | `String?` | 선택 | 넣은 때만 바꿈 |
| `status` | `TaskStatus?` | 없으면 `Todo` | 넣은 때만 바꿈 |
| `source_text` | `String?` | 선택 | 쓰지 않음 |
| `attach` | `[String]` | 첨부할 파일의 절대 경로 | 쓰지 않음 |

- 검증은 코어의 `NewTask::validate`와 `Store::edit`이 함 (FR-026)

### `SyncStatus`

| 항목 | 타입 | 출처 |
|---|---|---|
| `connected` | `bool` | `record::Status` |
| `last_sync` | `String?` | 마지막으로 성공한 시각 |
| `last_error` | `String?` | 마지막 실패의 안내 문구 |
| `needs_sign_in` | `bool` | 마지막 실패가 인증 오류인지 |
| `to_upload` | `u32` | 올리지 못한 변경의 수 |
| `pending_attachments` | `u32` | 아직 받지 못한 첨부 파일의 수 |
| `conflicts` | `u32` | 충돌 보관함의 사본 수 |
| `unreadable` | `u32` | 읽지 못한 할 일 파일의 수 |

### `SyncReport` (동기화 한 번의 결과)

| 항목 | 타입 |
|---|---|
| `uploaded`, `downloaded`, `removed_local`, `removed_remote`, `kept_both`, `failed` | `u32` |
| `notices` | `[String]` |

- `notices`: 정리가 알린 내용을 사용자에게 보여 줄 문장으로 만든 것 (FR-017)
  - 바뀐 번호: 제목, 이전 번호, 새 번호
  - 보관한 사본: 어느 할 일의 사본을 충돌 보관함에 두었는지
  - 문장은 `tooktak-cli`가 쓰는 것과 같은 코어의 문구를 씀

### `MobileError`

| 종류 | 뜻 | 화면의 처리 |
|---|---|---|
| `Invalid(text)` | 입력이 검증을 통과하지 못함 | 폼에 문구를 보여 줌 |
| `NotFound(text)` | 그 번호의 할 일이 없음 | 목록으로 돌아가 다시 읽음 |
| `Offline(text)` | 요청이 답을 받지 못함 | 동기화 실패의 표시 |
| `Auth(text)` | 토큰이 거절됨 | 다시 로그인하라는 안내 (FR-010) |
| `Remote(text)` | Drive가 오류를 돌려줌 | 동기화 실패의 표시 |
| `Io(text)` | 저장 폴더를 읽거나 쓰지 못함 | 문구를 보여 줌 |

- 항목의 이름이 `text`인 이유: Kotlin 예외의 `message`와 겹치지 않게 함
- `tooktak-drive`의 문구 끝에 붙는 Mac의 명령 안내(`tooktak sync connect`)는 창구가 잘라 냄

## 앱의 화면 상태

### 동기화 실행기의 상태

```text
Idle ──요청──▶ Running ──끝──▶ Idle
                 │  ▲
                 │  └── (끝났고 "한 번 더"가 켜져 있음)
                 └──요청──▶ Running("한 번 더" 켬)
```

- `Idle`: 돌고 있지 않음
- `Running(done, total)`: 돌고 있음, 진행을 화면에 보여 줌 (FR-014)
- 연결하지 않았으면 요청을 무시함
- 앱이 화면에 없으면 요청을 무시함 (FR-018)
- 끝날 때 결과: `Ok(SyncReport)` 또는 `Failed(MobileError)`
  - 어느 쪽이든 화면이 목록과 `SyncStatus`를 다시 읽음

### 등록 폼의 상태

| 항목 | 타입 | 설명 |
|---|---|---|
| `mode` | `New`, `Edit(id)`, `Shared` | 폼을 연 이유 |
| `title`, `detail`, `due`, `status` | 값과 `touched` | `touched`: 사용자가 그 칸을 직접 고쳤는지 |
| `source_text` | `String` | 공유한 글, 고칠 수 없음 |
| `attachments` | `[String]` | 공유한 사진의 임시 사본 경로 |
| `filling` | `Idle`, `Running`, `Done`, `Failed`, `Unavailable` | 폼 채우기의 진행 |
| `date_text` | `String` | 폼 채우기가 찾은 날짜 표현 (FR-038) |
| `error` | `String?` | 검증 오류의 문구 |

- 폼 채우기의 결과를 넣는 규칙 (FR-034)
  - `touched`가 `false`인 칸에만 넣음
  - 결과의 값이 비어 있으면 그 칸을 그대로 둠
- `filling`이 `Running`인 채로 10초가 지나면 `Failed`로 바꾸고 모델 호출을 취소함 (FR-040)
- 저장하면 `TaskInput`으로 바꿔 창구의 등록이나 수정을 부르고 임시 사본을 지움
- 저장하지 않고 닫으면 임시 사본을 지움

### 공유 입력

| 항목 | 타입 | 설명 |
|---|---|---|
| `text` | `String` | 공유한 글 (없으면 빈 문자열) |
| `images` | `[String]` | 임시 사본의 경로, 공유한 차례대로 |

- 액티비티가 공유를 받으면 사진을 `cache/shared/`에 복사한 뒤 폼을 엶
  - 다른 앱이 준 주소는 액티비티가 끝나면 읽지 못할 수 있음
