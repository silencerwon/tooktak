# Contract: 명령줄 인터페이스 (기능 004에서 더하는 내용)

**Feature**: `004-drive-sync` | **Date**: 2026-12-07

- [기능 001의 명령줄 계약](../../001-task-file-store/contracts/cli.md)에 더하는 명령과 출력
- 공통 옵션, 출력 형태, 종료 코드의 규칙은 기능 001과 같음
- 오류 종류는 [data-model.md](../data-model.md)의 표를 따름

## 기존 명령의 변화

### 정리

- 저장 폴더를 불러오는 모든 명령이 정리를 먼저 실행함
- 명령이 오류로 끝나도 정리가 바꾼 파일은 되돌리지 않음
  - 기능 001의 "실패한 명령은 파일을 바꾸지 않음"은 그 명령이 하려던 일에만 적용함
- 정리가 한 일이 있으면 결과에 넣음
  - 사람이 읽는 형태: 표준 오류에 한 줄씩 씀
    - 줄 앞에 `정리: `를 붙임
    - 예: `정리: 번호가 겹쳐서 "우유 사기"의 번호를 12에서 15로 바꿈`
    - 예: `정리: 12번 "치과 예약"의 다른 사본 1개를 충돌 보관함에 둠 (tooktak conflicts)`
  - JSON: `reconciled` 배열

```json
{
  "ok": true,
  "tasks": [],
  "problems": [],
  "reconciled": [
    { "kind": "renumbered", "uid": "3f2b8c1e-…", "title": "우유 사기", "prev_id": 12, "id": 15 },
    { "kind": "merged", "uid": "a1b2c3d4-…", "id": 12, "title": "치과 예약", "conflicts": ["12.1"] }
  ]
}
```

- 정리가 한 일이 없으면 `reconciled`는 빈 배열

### 할 일의 JSON

- 더하는 키: `uid`, `prev_ids`
- `attachments`의 항목에 더하는 키: `pending` (파일이 없고 "아직 받지 못함" 상태이면 `true`)
- 사람이 읽는 형태에서는 "(파일 없음)" 대신 "(아직 받지 못함)"을 붙임

### 이전 번호로 가리킨 경우

- 그 번호의 할 일이 없고 그 번호를 `prev_ids`에 가진 할 일이 하나 있으면 `TaskRenumbered`로 끝냄
  - 메시지에 새 번호와 제목을 넣음, 예: `12번은 15번 "우유 사기"로 바뀜`
  - 새 번호의 할 일을 대신 바꾸지 않음
- 그 번호의 할 일이 있고 그 번호를 `prev_ids`에 가진 다른 할 일도 있으면 명령을 그대로 실행하고 안내를 붙임
  - JSON: `also` 배열에 `{ "id": 15, "title": "우유 사기" }`

### 목록의 차례

- `list`의 차례: `order` → `created` → `id` → `uid`

### `list`의 동기화 요약

- JSON의 `sync` 객체 (연결하지 않은 저장 폴더에서는 `connected`와 `conflicts`만 넣음)
  - 충돌 보관함의 사본은 동기화 없이도 생기므로 `conflicts`는 항상 넣음
  - `last_error`는 `null`이거나 `{ "kind", "message", "at" }`

```json
{ "connected": true, "last_sync": "2026-12-07T09:00:00+09:00",
  "last_error": null, "to_upload": 0, "pending_attachments": 0, "conflicts": 1 }
```

### `remove`, `restore`, `purge`

- `remove`: 휴지통으로 옮기는 파일에 `trashed`를 기록함
- `restore`: `trashed`를 지움
- `purge`: 그 할 일의 `conflicts/<uid>/` 폴더도 지움

## 새 명령: 충돌 보관함

### `tooktak conflicts`

- 충돌 보관함의 항목을 할 일의 번호순으로 보여 줌
- JSON: `conflicts` 배열

```json
{ "name": "12.1", "uid": "a1b2c3d4-…", "id": 12, "title": "치과 예약",
  "updated": "2026-12-05T10:30:00+09:00", "file": "conflicts/a1b2c3d4-…/20261205T013000Z-9c1d2e3f.md" }
```

- 지금 목록과 휴지통에 없는 할 일의 항목은 `id`가 `null`이고 이름은 `?<uid 앞 8자리>.<차례>`

### `tooktak conflicts show <항목>`

- 사본의 모든 항목을 보여 주고 지금의 할 일과 값이 다른 항목의 이름을 함께 보여 줌
- JSON: `conflict`(사본, 할 일과 같은 모양), `current`(지금의 할 일), `differs`(항목 이름의 배열)

### `tooktak conflicts restore <항목>`

- 지금의 할 일 파일을 충돌 보관함으로 옮기고 사본의 내용으로 할 일을 되살림
- `id`는 지금의 번호를 유지함, `updated`는 지금 시각
- 결과: 되살린 할 일과 새로 보관한 항목의 이름

### `tooktak conflicts remove <항목> --yes`

- 사본을 지움
- `--yes`가 없으면 `ConfirmationRequired`(종료 코드 2)로 끝내고 아무것도 지우지 않음
- `tooktak conflicts remove --all --yes`: 모든 항목을 지움

## 새 명령: 동기화

### `tooktak sync connect`

- 저장 폴더를 Google 계정에 연결함
- 차례
  1. 저장 폴더가 Google Drive 앱의 동기화 폴더 안에 있으면 경고하고 계속할지 물음 (FR-054)
  2. 키체인에 클라이언트 값이 없으면 클라이언트 ID와 보안 비밀을 물음 (보안 비밀은 화면에 보이지 않게 입력받음)
  3. 브라우저로 Google의 로그인 화면을 엶
  4. 사용자가 승인하면 토큰을 키체인에 넣음
  5. Drive에서 Tooktak 폴더를 찾고 없으면 만듦
  6. 동기화를 한 번 실행함
- 옵션

| 옵션 | 설명 |
|---|---|
| `--folder <이름>` | Drive의 폴더 이름, 없으면 `Tooktak` |
| `--no-browser` | 브라우저를 열지 않고 로그인 주소를 출력함 |
| `--yes` | 1번의 경고에 계속한다고 답함 |

- 요청하는 권한은 `https://www.googleapis.com/auth/drive.file` 하나뿐임
- 클라이언트 보안 비밀과 토큰을 명령의 인자, 환경 변수, 출력으로 다루지 않음
- 이름이 같은 Tooktak 폴더가 둘 이상 보이면 만든 시각이 가장 이른 폴더를 쓰고 그 사실을 알림
- 결과: `sync` 명령의 결과에 `folder`(폴더 이름)와 `folders_with_this_name`(보이는 같은 이름의 폴더 수)을 더함
- 로그인 주소는 `http://127.0.0.1:<포트>/start`이고 이 주소가 Google의 로그인 화면으로 넘김
  - 클라이언트 ID가 명령의 인자와 출력에 나오지 않음
- 시험용 옵션 `--local-dir <경로>` (도움말에 나오지 않음)
  - Google Drive 대신 이 컴퓨터의 폴더와 동기화함: 로그인과 키체인을 쓰지 않음
  - 계정 없이 명령과 플러그인을 시험하는 용도임, 동기화 기록의 `folder_id`가 `dir:<경로>`가 됨

### `tooktak sync disconnect`

- 키체인의 토큰과 이 저장 폴더의 동기화 기록을 지움
- 저장 폴더의 파일과 Drive의 파일은 바꾸지 않음
- `--forget-client`: 키체인의 클라이언트 값도 지움

### `tooktak sync`

- 올리고 받은 뒤 정리를 실행하고 정리가 바꾼 파일을 다시 올림 (FR-049)
- 결과

```json
{
  "ok": true,
  "sync": { "uploaded": 2, "downloaded": 3, "removed_local": 0, "removed_remote": 1,
            "kept_both": 1, "failed": 0, "to_upload": 0, "duration_ms": 1840, "dry_run": false },
  "reconciled": [],
  "problems": []
}
```

- `kept_both`: 양쪽이 바뀌어서 Drive의 내용을 옆에 받은 파일의 수
- 일부 파일이 실패한 경우
  - 나머지 파일을 계속 처리함
  - `ok`는 `false`, `error`에 첫 원인, `sync.failed`에 실패한 파일의 수, `sync.to_upload`에 올리지 못한 변경의 수를 넣음 (FR-053)
  - 종료 코드 1
- 받는 파일은 임시 이름으로 받은 뒤 이름을 바꿈: 받다가 만 파일이 할 일로 읽히지 않음 (FR-028)
- 연결하지 않은 저장 폴더에서는 `NotConnected`
- `--dry-run`: 할 동작의 수만 보여 주고 아무것도 바꾸지 않음 (결과의 `dry_run`이 `true`)
- 표준 오류가 터미널이면 묶음 하나를 마칠 때마다 `동기화 중: <마친 수>/<전체 수>`를 같은 줄에 보여 주고 끝나면 그 줄을 지움
  - 표준 출력과 `--json`의 결과는 달라지지 않음
- 로그인이 만료되었거나 Drive에 닿지 못하면 `AuthRequired`나 `Offline`으로 끝내고 원인을 동기화 기록의 `last_error`에 남김
  - 오류의 `message` 끝에 올리지 못한 변경의 수를 `(올리지 못한 변경: N)`으로 붙임 (FR-053)

### `tooktak sync status`

- 네트워크를 쓰지 않음
- [data-model.md](../data-model.md)의 "동기화 상태" 값을 보여 줌
- JSON: `sync` 객체 (`list`의 것과 같음)

## 환경 변수

| 이름 | 설명 |
|---|---|
| `TOOKTAK_STATE_DIR` | 기기별 동기화 기록을 두는 폴더, 없으면 `~/Library/Application Support/tooktak` (테스트가 씀) |

- 토큰과 클라이언트 값은 환경 변수로 받지 않음

## 플러그인이 쓰는 방식

- 세션을 시작한 지 1초 뒤와 그 뒤 5분마다 `tooktak sync status --json`으로 연결 여부를 확인함
  - `sync.connected`가 `true`이면 `tooktak sync --json`을 실행함
  - 연결하지 않은 저장 폴더에서는 `sync`를 실행하지 않음
- 패널
  - `sync.conflicts`가 1 이상이면 "충돌 보관함 N"을 보여 줌 (FR-030)
  - `sync.last_error`가 있으면 원인을 한 줄로 보여 줌
- 도구
  - `list`의 결과에 `reconciled`와 `sync`를 그대로 넣음
  - 스킬은 `reconciled`가 비어 있지 않으면 바뀐 번호와 보관한 사본을 사용자에게 알림
