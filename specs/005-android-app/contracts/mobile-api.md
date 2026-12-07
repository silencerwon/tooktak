# Contract: `tooktak-mobile`이 내보내는 동작

**Feature**: `005-android-app` | **Date**: 2026-12-08

- Kotlin(이후의 Swift)이 Rust 코어를 부르는 유일한 창구
- UniFFI의 객체 `Tooktak` 하나와 자유 함수 몇 개
- 타입의 항목은 [data-model.md](../data-model.md)
- 모든 함수는 호출한 스레드를 막음: 화면 스레드에서 **불러서는 안 됨**(MUST NOT)
- 이 창구는 규칙을 **구현해서는 안 됨**(MUST NOT): 인자를 코어의 타입으로 바꾸고 결과를 옮기는 일만 함

## 만들기

```text
Tooktak.open(store_dir: String, state_dir: String) -> Tooktak   throws MobileError
```

- `store_dir`이 없으면 저장 폴더를 만듦
- `state_dir`을 기기별 동기화 기록의 폴더로 들고 있다가 `tooktak-drive`의 `record` 함수에 인자로 넘김
  - 전역 값이나 환경 변수로 지정하지 않음 (research.md의 R11)
- 앱은 프로세스에서 이 객체를 하나만 **만들어야 함**(MUST)

## 조회

```text
list(finished: bool) -> [TaskRow]          throws MobileError
show(id: u32) -> TaskDetail                 throws MobileError
trashed() -> [TaskRow]                      throws MobileError
status() -> SyncStatus
```

- `list(false)`: 끝나지 않은 할 일을 코어의 목록 차례대로 (FR-019)
- `TaskRow.due_state`는 코어의 `query::due_state`가 계산한 값 (FR-020)
- `list(true)`: 끝난 할 일(완료, 취소)을 끝난 시각이 늦은 것부터 (FR-022)
- 저장 폴더를 불러올 때 코어가 정리를 실행함 (기능 004)
  - 읽지 못한 파일이 있어도 나머지를 돌려줌 (FR-024): 수는 `status().unreadable`
- `show`: 이전 번호로 부르면 `NotFound`의 문구에 새 번호의 안내가 들어감 (기능 004의 동작)
- `status`: 네트워크를 쓰지 않음

## 바꾸기

```text
add(input: TaskInput) -> TaskRow            throws MobileError
edit(id: u32, input: TaskInput) -> TaskRow  throws MobileError
set_status(id: u32, status: TaskStatus) -> TaskRow   throws MobileError
remove(id: u32) -> TaskRow                  throws MobileError
restore(id: u32) -> TaskRow                 throws MobileError
```

- 시각은 창구가 기기의 지금 시각과 시간대로 넣음
- `add`: 번호, `uid`, 첨부 폴더, 쓰는 차례는 코어가 정함 (모바일 규약의 "등록"과 "쓰는 차례")
  - `attach`의 파일은 저장 폴더로 복사되고 원래 파일은 그대로 남음
- `set_status`: 목록에서 바로 완료하거나 되돌릴 때 씀 (FR-021)
  - `edit`에 상태만 넣은 것과 같음
- `remove`와 `restore`: 코어의 삭제와 복구 (모바일 규약의 "삭제")
- 영구 삭제는 내보내지 않음 (FR-028)

## 동기화

```text
connect(token: String, folder_name: String, progress: SyncProgress) -> SyncReport   throws MobileError
sync(token: String, progress: SyncProgress) -> SyncReport                           throws MobileError
disconnect()                                                                         throws MobileError

callback interface SyncProgress {
    on_progress(done: u32, total: u32)
}
```

- `token`: Kotlin이 인가 API에서 방금 받은 접근 토큰
  - 창구는 토큰을 파일, 로그, 오류 문구에 **써서는 안 됨**(MUST NOT)
- `connect`: Drive에서 `folder_name` 폴더를 찾거나 만들고 기록을 만든 뒤 첫 동기화를 함
  - 기본 이름은 `Tooktak`
  - 이미 연결되어 있으면 `sync`와 같음
- `sync`: `tooktak_drive::sync::sync_with`를 한 번 부름
  - 연결되어 있지 않으면 `Invalid`
  - 일부 파일만 실패하면 오류를 던지지 않고 `SyncReport.failed`에 수를 넣음
  - 토큰이 거절되면 `Auth`
- `disconnect`: 기기별 동기화 기록을 지움, 저장 폴더는 그대로 둠 (FR-009)
- 창구는 동기화가 겹쳐 도는 것을 막지 않음: 한 번에 하나만 부르는 것은 Kotlin의 동기화 실행기가 **지켜야 함**(MUST) (FR-013)

## 폼 채우기

```text
fill_prompt(text: String, has_image: bool, today: String) -> String
fill_parse(reply: String, today: String) -> Draft?
resolve_date(expression: String, today: String) -> String?
```

- `today`: 기기의 오늘 날짜 `YYYY-MM-DD`
- `Draft`: `title`, `detail`, `date_text`, `due`(파일 표기의 마감일 또는 없음)
- 세 함수는 저장 폴더를 읽지 않고 네트워크를 쓰지 않음
- 형식과 규칙: [extract.md](./extract.md)

## 오류

- 모든 오류는 `MobileError`의 여섯 종류 가운데 하나
- 문구는 코어와 `tooktak-drive`가 만든 한국어 문구를 그대로 씀
- 창구는 `panic`을 Kotlin으로 **넘겨서는 안 됨**(MUST NOT): UniFFI가 예외로 바꾸지만 창구의 코드는 `unwrap`을 쓰지 않음

## 호환성

- 이 계약을 바꾸면 Kotlin 바인딩이 다시 만들어지고 컴파일러가 어긋난 호출을 잡음
- Rust 라이브러리와 Kotlin 바인딩은 같은 빌드에서 만든 것을 **써야 함**(MUST)
