# Quickstart: Google Drive 동기화

**Feature**: `004-drive-sync` | **Date**: 2026-12-07

- 구현을 검증하는 절차
- 1부는 Google 계정 없이 하는 검증, 2부는 사용자가 직접 하는 Google Cloud 설정, 3부는 실제 계정으로 하는 검증
- 명령의 규격은 [contracts/cli.md](./contracts/cli.md), 규칙은 [data-model.md](./data-model.md)

## 준비

```bash
cd ~/Projects/tooktak
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
cargo build --release
cargo test --workspace
```

- 기대하는 결과: 모든 테스트가 통과함

## 1부. 저장 폴더의 사본 둘로 하는 검증 (Google 계정 불필요)

휴대폰을 저장 폴더의 사본으로 흉내 냄

```bash
T=target/release/tooktak
W=$(mktemp -d)
$T --store "$W/mac" add "기준 할 일"
cp -R "$W/mac" "$W/phone"
```

### 1-1. 번호 겹침 (User Story 1)

```bash
$T --store "$W/mac" add "Mac에서 등록"
sleep 1
$T --store "$W/phone" add "휴대폰에서 등록"
cp -Rn "$W/phone/tasks/." "$W/mac/tasks/"
$T --store "$W/mac" list --json
```

- 기대하는 결과
  - "Mac에서 등록"이 2번, "휴대폰에서 등록"이 3번
  - `reconciled`에 `renumbered` 한 건 (`prev_id` 2, `id` 3)
  - `tooktak show 3 --json`의 `prev_ids`가 `[2]`
  - 두 할 일의 `updated`가 등록할 때의 값 그대로
- 수렴 확인

```bash
cp -Rn "$W/mac/tasks/." "$W/phone/tasks/"
$T --store "$W/phone" list --json > /dev/null
diff -r "$W/mac/tasks" "$W/phone/tasks"
```

- 기대하는 결과: `diff`의 출력이 없음 (SC-003)

### 1-2. 갈라진 사본 (User Story 2)

```bash
$T --store "$W/mac" edit 1 --title "Mac에서 고친 제목"
sleep 1
$T --store "$W/phone" edit 1 --due 2026-12-20
F=$(ls "$W/phone/tasks" | grep '^0001')
cp "$W/phone/tasks/$F" "$W/mac/tasks/${F%.md}.sync-00000000.md"
$T --store "$W/mac" show 1 --json
$T --store "$W/mac" conflicts
```

- 기대하는 결과
  - 1번의 마감일이 2026-12-20이고 제목은 "기준 할 일" (나중에 고친 휴대폰의 사본)
  - `conflicts`에 `1.1` 한 건, 그 내용의 제목이 "Mac에서 고친 제목"
  - `tasks/`에 1번의 파일이 하나뿐임
- 되살리기

```bash
$T --store "$W/mac" conflicts restore 1.1
$T --store "$W/mac" show 1
```

- 기대하는 결과: 제목이 "Mac에서 고친 제목", `conflicts`에는 휴대폰의 사본이 `1.1`로 남음

### 1-3. 삭제와 수정의 엇갈림 (User Story 3)

```bash
$T --store "$W/mac" add "지울 할 일"
N=$($T --store "$W/mac" list --json | python3 -c 'import json,sys; print(max(t["id"] for t in json.load(sys.stdin)["tasks"]))')
rm -rf "$W/phone" && cp -R "$W/mac" "$W/phone"
$T --store "$W/mac" rm $N
sleep 1
$T --store "$W/phone" edit $N --detail "삭제한 뒤에 고침"
cp -Rn "$W/phone/tasks/." "$W/mac/tasks/"
$T --store "$W/mac" list --json
```

- 기대하는 결과
  - 그 할 일이 목록에 있고 상세가 "삭제한 뒤에 고침"
  - `reconciled`에 `kept_after_trash` 한 건
  - `tooktak trash`에 그 할 일이 없음

### 1-4. 겹침이 없을 때 (FR-036, FR-047)

```bash
find "$W/mac" -type f -exec shasum {} + | sort > "$W/before"
$T --store "$W/mac" list > /dev/null
find "$W/mac" -type f -exec shasum {} + | sort > "$W/after"
diff "$W/before" "$W/after"
```

- 기대하는 결과: `diff`의 출력이 없음

### 1-5. 기능 001의 저장 폴더 (FR-046)

- 준비: `uid`가 없는 할 일 파일이 든 저장 폴더의 사본 (기능 001의 테스트 자료)
- `tooktak list`를 실행함
- 기대하는 결과
  - 모든 파일에 `uid` 줄이 생기고 다른 줄은 그대로임
  - 같은 사본 둘에서 각각 실행한 결과가 바이트까지 같음

### 1-6. 성능 (SC-007, SC-012)

```bash
cargo test --release -p tooktak-core --test perf -- --ignored --nocapture
```

- 기대하는 결과
  - 할 일 1,000개에서 정리를 포함한 목록 조회가 기능 001의 기준 안에 끝남
  - 번호가 겹친 할 일 100쌍의 정리가 1초 안에 끝남

### 1-7. 이 컴퓨터의 폴더를 Drive 대신 쓰는 동기화 (User Story 5)

```bash
export TOOKTAK_STATE_DIR="$W/state"
rm -rf "$W/phone" && mkdir -p "$W/phone/tasks"
$T --store "$W/mac" sync connect --local-dir "$W/drive"
$T --store "$W/phone" sync connect --local-dir "$W/drive"
$T --store "$W/phone" add "휴대폰의 새 할 일"
$T --store "$W/mac" add "Mac의 새 할 일"
for S in phone mac phone mac; do $T --store "$W/$S" sync; done
diff -r "$W/mac/tasks" "$W/phone/tasks"
$T --store "$W/mac" sync status
```

- 기대하는 결과
  - 두 번째 `sync`가 번호를 다시 주었다고 알림
  - 마지막 `sync`의 올림과 받음이 모두 0
  - `diff`의 출력이 없음
  - `sync status`가 "연결됨"과 "올릴 변경: 0"을 보여 줌

## 2부. Google Cloud 설정 (사용자가 직접 함)

> **주의**: 클라이언트 보안 비밀을 대화, 파일, 명령의 인자에 붙여 넣지 않음. `tooktak sync connect`가 물을 때만 입력함

- Google Cloud 콘솔의 메뉴 이름은 바뀔 수 있음: 아래 이름과 다르면 같은 뜻의 메뉴를 고름

1. 브라우저에서 `https://console.cloud.google.com/`을 엶
2. 동기화에 쓸 Google 계정으로 로그인함
3. 새 프로젝트를 만듦 (이름 예: `tooktak-personal`)
4. "API 및 서비스" → "라이브러리"에서 "Google Drive API"를 찾음
5. "사용"을 누름
6. "Google 인증 플랫폼"(또는 "OAuth 동의 화면")을 엶
7. 사용자 유형으로 "외부"를 고름
8. 앱 이름(예: `Tooktak`)과 지원 이메일을 넣고 저장함
9. "데이터 액세스"(또는 "범위")에서 `.../auth/drive.file`을 더함
10. "대상"(또는 "게시 상태")에서 "테스트 사용자"에 동기화에 쓸 Google 계정을 더함
    - 게시 상태는 "테스트"로 둠 ([research.md](./research.md)의 R2)
    - "테스트" 상태에서는 로그인이 7일마다 만료될 수 있음: 만료되면 `tooktak sync connect`를 다시 실행함
    - 사이트 주소가 있으면 "앱 게시"를 눌러 "프로덕션"으로 바꿀 수 있음
11. "클라이언트"(또는 "사용자 인증 정보")에서 "OAuth 클라이언트 ID 만들기"를 누름
12. 애플리케이션 유형으로 "데스크톱 앱"을 고르고 만듦 (이름 예: `tooktak-mac`)
13. 같은 방법으로 데스크톱 앱 클라이언트를 하나 더 만듦 (이름 예: `tooktak-second`, 시험 2에만 씀)
14. 두 클라이언트의 ID와 보안 비밀이 보이는 화면을 열어 둠

- 로그인할 때 "Google에서 확인하지 않은 앱" 화면이 나오면 "고급" → "Tooktak(으)로 이동"을 누름
  - 자신이 만든 앱이므로 계속해도 됨

## 3부. 실제 계정으로 하는 검증

### 3-1. 시험용 스크립트 (구현 전에 함)

```bash
python3 specs/004-drive-sync/spike/drive_spike.py setup
python3 specs/004-drive-sync/spike/drive_spike.py test
```

- `setup`: 두 클라이언트의 값을 묻고 키체인에 넣은 뒤 브라우저로 세 번 로그인함 (클라이언트 1로 두 번, 클라이언트 2로 한 번)
- `test`: [research.md](./research.md)의 시험 1~4를 실행하고 결과를 표로 출력함
- 결과를 research.md의 표에 적음
- 8일 뒤에 `python3 specs/004-drive-sync/spike/drive_spike.py test --only 5`를 실행해서 시험 5의 결과를 적음
- 시험을 마치면 `drive_spike.py cleanup`으로 Drive의 시험 폴더와 키체인의 시험 항목을 지움
- 시험용 스크립트는 2026-12-19에 지움: 이 절의 명령은 기록으로만 남김

### 3-2. 연결과 첫 동기화 (User Story 5)

```bash
S=$(mktemp -d)/store
$T --store "$S" add "첫 동기화 확인"
$T --store "$S" sync connect
$T --store "$S" sync status
```

- 기대하는 결과
  - 브라우저에서 승인한 뒤 명령이 끝남
  - Google Drive의 내 드라이브에 `Tooktak` 폴더가 있고 그 안에 `tasks/`의 파일이 있음
  - `sync status`의 올릴 파일 수가 0
  - 키체인 접근 앱에서 `tooktak-drive` 항목이 보임
  - 저장 폴더와 동기화 기록 파일에 토큰이 없음: `grep -r "1//" "$S" ~/Library/Application\ Support/tooktak`의 출력이 없음

### 3-3. 두 번째 기기

```bash
S2=$(mktemp -d)/store
mkdir -p "$S2"
$T --store "$S2" sync connect --yes
$T --store "$S2" list
$T --store "$S2" add "두 번째 기기에서 등록"
$T --store "$S2" sync
$T --store "$S" sync
$T --store "$S" list
```

- 기대하는 결과
  - 두 번째 저장 폴더에 "첫 동기화 확인"이 내려옴
  - 첫 저장 폴더에 "두 번째 기기에서 등록"이 내려옴
  - `diff -r "$S/tasks" "$S2/tasks"`의 출력이 없음

### 3-4. 양쪽에서 고친 뒤 동기화

- 두 저장 폴더에서 같은 할 일을 서로 다르게 고침
- `$S`에서 `sync`, `$S2`에서 `sync`, 다시 `$S`에서 `sync`를 실행함
- 기대하는 결과
  - 양쪽의 그 할 일이 같고 나중에 고친 내용임
  - 양쪽의 `conflicts`에 같은 항목 하나가 있음
  - Drive의 `conflicts/` 폴더에 그 파일이 있음

### 3-5. 삭제와 영구 삭제의 반영 (FR-055)

- `$S`에서 `rm`, `sync` → `$S2`에서 `sync`: 그 할 일이 `$S2`의 휴지통에 있음
- `$S`에서 `purge --yes`, `sync` → `$S2`에서 `sync`: 그 할 일이 `$S2`의 휴지통에 없음
- Drive의 휴지통에 그 파일이 있음

### 3-6. 오프라인과 실패 (FR-027, FR-053)

- Wi-Fi를 끄고 `add`, `list`, `sync`를 실행함
- 기대하는 결과
  - `add`와 `list`는 평소와 같음
  - `sync`는 `Offline`으로 끝나고 올리지 못한 변경의 수를 보여 줌
- Wi-Fi를 켜고 `sync`를 실행하면 그 변경이 올라감

### 3-7. 성능 (SC-012)

- 할 일 1,000개인 저장 폴더를 한 번 동기화한 뒤 `/usr/bin/time -p tooktak sync`를 실행함
- 기대하는 결과: 10초 안에 끝남

### 3-8. 플러그인

- 연결한 저장 폴더를 쓰는 Claude 세션을 엶
- 다른 저장 폴더에서 할 일을 등록하고 `sync`를 실행함
- 기대하는 결과
  - 5분 안에 패널에 그 할 일이 보임
  - 충돌 보관함에 사본이 있으면 패널에 "충돌 보관함 N"이 보임

## 검증 기록

| 날짜 | 절차 | 결과 |
|---|---|---|
| 2026-12-07 | 기준 (T001, 구현 전의 main `4b9815a`) | `cargo test --workspace` 통과: CLI 43, 코어 단위 76, external_edit 11, roundtrip 3, 플러그인 테스트 132개 통과 |
| 2026-12-07 | `cargo test --workspace` | 통과: CLI 57, 코어 단위 124, converge 5, external_edit 11, roundtrip 3, drive 단위 15, drive 통합 13 |
| 2026-12-07 | `cargo clippy --workspace --all-targets` | 경고 없음 |
| 2026-12-07 | `claude plugin test plugin`, `claude plugin validate plugin` | 141개 통과, 형식 오류 없음 (아이콘이 없다는 디렉터리 제출용 안내만 있음) |
| 2026-12-07 | 1-1 번호 겹침 | 기대대로: 2번과 3번, `renumbered` 한 건, `prev_ids` `[2]`, 수렴 확인의 `diff` 출력 없음 |
| 2026-12-07 | 1-2 갈라진 사본 | 기대대로: 마감일 2026-12-20, `conflicts`에 `1.1`, 되살린 뒤 제목이 "Mac에서 고친 제목" |
| 2026-12-07 | 1-3 삭제와 수정의 엇갈림 | 기대대로: 목록에 남음, `kept_after_trash` 한 건, 휴지통이 비어 있음 |
| 2026-12-07 | 1-4 겹침이 없을 때 | `diff` 출력 없음 |
| 2026-12-07 | 1-5 기능 001의 저장 폴더 | `uid` 줄만 더해짐, 두 사본의 결과가 같음 |
| 2026-12-07 | 1-6 성능 (릴리스) | 1,000개 목록 조회 72ms, 겹침 없는 로드 38ms, 100쌍 정리 0.91~0.93초 (기준 1초에 가까움: 파일 100개를 디스크에 확정하는 시간이 대부분임) |
| 2026-12-07 | 1-7 폴더를 Drive 대신 쓰는 동기화 | 기대대로: 번호 다시 주기 알림, 마지막 `sync`가 0건, `diff` 출력 없음 |
| 2026-12-07 | 비밀 값 점검 (T060) | 저장소와 동기화 기록에서 토큰, 보안 비밀, 클라이언트 ID 모양의 글이 발견되지 않음 (`grep`), 실제 계정의 출력 점검은 하지 않음 |
| 2026-12-07 | 2부 Google Cloud 설정 | 사용자가 마침, 게시 상태는 "테스트"로 둠 |
| 2026-12-07 | 3-1 시험용 스크립트 | 시험 1~4 "됨" ([research.md](./research.md)의 표), 시험 5는 2026-12-15 이후에 실행함 |
| 2026-12-07 | 3-2 연결과 첫 동기화 | 기대대로: Drive 폴더 이름은 `Tooktak-verify`, 올릴 변경 0, 저장 폴더와 동기화 기록에 토큰 없음 (`grep`), Drive 화면과 키체인 접근 앱은 눈으로 확인하지 않음 |
| 2026-12-07 | 3-3 두 번째 기기 | 기대대로: 양쪽에 서로의 할 일이 내려옴, `diff -r` 출력 없음 |
| 2026-12-07 | 3-4 양쪽에서 고친 뒤 동기화 | 기대대로: 양쪽의 제목이 나중에 고친 "B에서 고침", 양쪽의 `conflicts`에 `1.1` 하나, `tasks/`와 `conflicts/`의 `diff -r` 출력 없음 |
| 2026-12-07 | 3-5 삭제와 영구 삭제의 반영 | 기대대로: `rm` 뒤에 상대편의 휴지통에 있음, `purge` 뒤에 상대편의 휴지통에 없음, Drive의 휴지통은 눈으로 확인하지 않음 |
| 2026-12-07 | 3-6 오프라인과 실패 | 연결되지 않는 프록시(`HTTPS_PROXY`)로 흉내 냄: `add`와 `list`는 평소와 같음, `sync`는 `Offline`과 종료 코드 1, 프록시를 없앤 뒤의 `sync`가 그 변경을 올림, Wi-Fi를 끄는 방법으로는 확인하지 않음 |
| 2026-12-07 | 3-6에서 찾은 문제 | `Offline` 실패의 출력에 올리지 못한 변경의 수가 없었음 (FR-053): 오류의 `message` 끝에 `(올리지 못한 변경: N)`을 붙이도록 고침 |
| 2026-12-07 | 3-7 성능 (릴리스) | 할 일 1,003개: 변경 없는 `sync`가 2.78~2.85초 (기준 10초), 처음에 1,000개를 올리는 `sync`는 1,909.6초 (파일 하나에 약 1.9초, 하나씩 차례로 올림) |
| 2026-12-08 | 여러 파일의 전송을 묶어서 동시에 보내도록 고친 뒤 (릴리스) | 300개 올리기 80.9초, 1,002개 받기 176.5초, 200개를 올리다가 15초에 끊은 뒤 다시 동기화해서 두 저장 폴더가 같아짐 ([research.md](./research.md)의 R11), `cargo test --workspace` 통과 (drive 통합 14), clippy 경고 없음 |
| 2026-12-08 | 3-8 플러그인 | 기대대로: 플러그인 설정의 실행 파일과 저장 폴더를 검증용 값으로 잠시 바꾼 새 세션에서 확인함, 세션을 연 직후의 동기화로 다른 저장 폴더의 할 일과 "충돌 보관함 1"이 패널에 보임 (사용자가 확인함), 그 뒤에 올린 할 일의 파일이 명령 없이 약 5분 뒤에 저장 폴더에 나타남, 설정은 원래 값으로 되돌림 |
| 2026-12-08 | 3-8에서 알게 된 점 | 이미 열려 있는 세션은 바꾼 플러그인 설정을 읽지 않음: 설정을 바꾼 뒤에 세션을 새로 열어야 함 |
| 2026-12-17 | 3-1 시험 5 | "안 됨": 로그인한 지 9.4일에 `invalid_grant`로 거부됨, 실제로 쓰는 Mac의 로그인도 7일 만에 만료됨 ([research.md](./research.md)의 R2), SC-013을 고침 |
| 2026-12-19 | 시험용 스크립트 정리 (T062) | `cleanup`이 키체인의 시험 항목을 지움, 로그인이 만료되어 Drive의 시험 폴더는 지우지 못함 (사용자가 직접 지움), 스크립트와 `spike/` 폴더를 지움 |
