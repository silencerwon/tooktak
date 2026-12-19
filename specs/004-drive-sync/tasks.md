# Tasks: Google Drive 동기화

**Input**: Design documents from `/specs/004-drive-sync/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/file-format.md, contracts/cli.md, contracts/mobile-protocol.md, quickstart.md

**Tests**: 원칙 VI에 따라 코어와 `tooktak-drive`의 테스트 태스크를 구현 태스크보다 먼저 배치함, 플러그인도 같음

**Organization**: 사용자 스토리 단위로 묶어 스토리마다 따로 구현하고 검증함

## Format: `[ID] [P?] [Story] Description`

- **[P]**: 다른 파일을 다루고 앞선 미완료 태스크에 의존하지 않아 병렬 실행 가능
- **[Story]**: 태스크가 속한 사용자 스토리 (US1~US5)
- 모든 경로는 저장소 루트 기준

## 공통 규칙

- 테스트 태스크는 테스트를 먼저 쓰고 실패를 확인한 뒤 구현 태스크로 넘어감
- 항목의 제약은 태스크에 다시 적지 않고 `data-model.md`의 해당 절과 항목을 따름
- 파일에 쓰는 형식은 `contracts/file-format.md`, 명령의 출력과 종료 코드는 `contracts/cli.md`를 따름
- 정리의 모든 선택은 파일의 내용만으로 정함: 지금 시각, 기기 이름, 파일을 읽은 차례를 쓰지 않음
  - 예외는 `conflicts restore`와 `remove`가 쓰는 지금 시각뿐임
- 파일을 바꿀 때는 기능 001의 `write_atomic`을 쓰고 옮길 때는 새 위치에 먼저 쓴 뒤 원래 파일을 지움
- `tooktak-core`에 네트워크와 키체인 의존성을 넣지 않음
- 토큰, 클라이언트 ID, 클라이언트 보안 비밀을 파일, 로그, 명령의 인자, 테스트 자료, 커밋에 넣지 않음
- 실제 Google 계정이 필요한 태스크에는 "(사용자)" 또는 "(실제 계정)"을 붙임: 사용자의 Google Cloud 설정이 끝나야 실행함
- 플러그인에서 `tooktak`을 실행하는 코드는 `plugin/hooks/cli.ts`를 거침
- 코드, 식별자, 커밋 메시지는 영어로 쓰고 주석과 사용자에게 보이는 글은 기존 파일과 같이 한국어로 씀
- 스토리 하나를 마칠 때마다 `cargo test --workspace`를 통과시키고 커밋함

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: 기준 확인, 실제 계정으로 하는 확인의 준비, 새 크레이트의 뼈대

- [x] T001 `004-drive-sync` 브랜치에서 `cargo test --workspace`, `claude plugin test plugin`, `claude plugin validate plugin`을 실행해 기준(통과 수)을 `quickstart.md`의 검증 기록에 적음
- [x] T002 [P] 시험용 스크립트를 `specs/004-drive-sync/spike/drive_spike.py`에 작성 (Python 표준 라이브러리만 씀)
  - 명령: `setup`, `test [--only <번호>]`, `cleanup` (`quickstart.md`의 3-1)
  - 로그인: `127.0.0.1`의 빈 포트로 돌아오는 인증 코드 방식과 PKCE, 권한은 `drive.file` 하나
  - 클라이언트 값과 토큰은 `security` 명령으로 키체인의 서비스 `tooktak-drive-spike`에만 둠, 보안 비밀은 `getpass`로 받음
  - 시험 1~5: `research.md`의 "시험용 스크립트" 표, Drive에는 `tooktak-spike-<무작위 값>` 폴더만 만듦
  - 결과를 표로 출력하고 토큰과 보안 비밀은 출력하지 않음
- [x] T003 (사용자) `quickstart.md`의 2부에 따라 Google Cloud를 설정함
- [x] T004 (실제 계정) `drive_spike.py setup`과 `test`를 실행하고 시험 1~4의 결과를 `research.md`의 표에 적음
  - 시험 1이 실패하면 구현을 멈추고 사용자에게 알림 (`research.md`의 R1)
  - 시험 3의 결과로 동기화에 쓸 해시(SHA-256 또는 MD5)를 `research.md`의 R11에 확정해 적음
  - T003과 T004를 기다리는 동안 Phase 2~5를 진행함
- [x] T005 [P] 워크스페이스에 `crates/tooktak-drive` 크레이트를 추가 (`Cargo.toml`, 빈 `src/lib.rs`, `unsafe_code = "forbid"`)하고 `crates/tooktak-core/Cargo.toml`에 `uuid`(v4, v5)와 `sha2`를 더함

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: 모든 스토리가 쓰는 고유 식별자, 새 키, 목록의 차례, 정리의 틀

**⚠️ CRITICAL**: 이 단계가 끝나야 스토리를 시작함

- [x] T006 [P] 고유 식별자의 테스트를 `crates/tooktak-core/src/uid_tests.rs`에 작성
  - 새 값은 UUID v4의 소문자 문자열
  - `contracts/file-format.md`의 "`uid`가 없는 파일의 값": 같은 입력에서 같은 값, `id`와 `created`가 적힌 파일과 그렇지 않은 파일의 이름 규칙
- [x] T007 `crates/tooktak-core/src/uid.rs`를 구현 (T006 통과)
- [x] T008 새 키의 테스트를 `crates/tooktak-core/src/format_tests.rs`와 `model_tests.rs`에 추가
  - `data-model.md`의 "할 일에 더하는 항목": `uid`, `prev_ids`, `trashed`의 형식과 규칙
  - 키를 쓰는 자리 (`contracts/file-format.md`의 "더하는 키")
  - 새 키가 없는 기능 001의 파일을 읽고 그대로 다시 쓰면 바이트가 같음 (FR-046)
  - 형식이 틀린 `uid`는 읽을 수 없는 값으로 보고함
- [x] T009 `crates/tooktak-core/src/model.rs`와 `format.rs`에 새 키를 구현 (T008 통과)
- [x] T010 등록의 테스트를 `crates/tooktak-core/src/store_tests.rs`와 `attach` 관련 테스트에 추가
  - `add`가 `uid`를 기록함 (FR-001)
  - 새 할 일의 첨부 폴더 이름 (`data-model.md`의 "첨부 파일"), 기존 폴더를 쓰는 할 일에 더하는 첨부 파일은 같은 폴더에 둠
- [x] T011 `crates/tooktak-core/src/store.rs`와 `attach.rs`를 고침 (T010 통과)
- [x] T012 [P] 목록의 차례의 테스트를 `crates/tooktak-core/src/query_tests.rs`와 `order_tests.rs`에 추가
  - `data-model.md`의 "목록의 차례" (FR-018)
  - 순서가 겹친 저장 폴더를 조회해도 파일이 바뀌지 않음 (FR-019)
  - 순서가 겹친 상태에서 순서를 지정하면 그 값에 있던 할 일이 모두 한 칸씩 밀림 (FR-020)
- [x] T013 `crates/tooktak-core/src/query.rs`와 `order.rs`를 고침 (T012 통과)
- [x] T014 정리의 틀과 1단계(고유 식별자 채우기)의 테스트를 `crates/tooktak-core/src/reconcile_tests.rs`에 작성
  - `uid`가 없는 파일에 값을 채우고 다른 줄과 `updated`를 바꾸지 않음 (FR-003, FR-047)
  - 같은 저장 폴더의 사본 둘에서 각각 실행한 결과가 바이트까지 같음
  - 채울 것이 없으면 어떤 파일도 쓰지 않음 (FR-036): 파일의 수정 시각으로 확인함
  - 읽을 수 없는 파일을 건드리지 않음
- [x] T015 `crates/tooktak-core/src/reconcile.rs`에 정리의 진입 함수, 정리 결과의 타입(`data-model.md`의 "정리 결과"), 1단계를 구현하고 `store.rs`의 불러오기가 정리를 먼저 실행하도록 고침 (T014 통과)
- [x] T016 `crates/tooktak-cli/src/output.rs`에 `reconciled` 배열과 할 일의 `uid`, `prev_ids`를 넣고 `crates/tooktak-cli/tests/cli.rs`에 그 테스트를 추가 (`contracts/cli.md`의 "정리", "할 일의 JSON")

**Checkpoint**: 기존 명령이 모두 동작하고 새 할 일과 기존 할 일에 `uid`가 있음

---

## Phase 3: User Story 1 - 두 기기에서 따로 등록해도 할 일이 모두 남음 (Priority: P1) 🎯 MVP

**Goal**: 번호가 겹친 할 일 가운데 하나만 번호를 유지하고 나머지가 새 번호를 받음

**Independent Test**: `quickstart.md`의 1-1

### Tests for User Story 1

- [x] T017 [P] [US1] 번호 다시 주기의 테스트를 `crates/tooktak-core/src/reconcile_tests.rs`에 추가
  - `data-model.md`의 "번호 다시 주기의 규칙" 전체 (FR-005~FR-008)
  - 셋 이상이 겹친 경우와 겹친 번호가 여러 개인 경우의 새 번호의 차례
  - 휴지통의 할 일과 번호가 겹친 경우
  - 번호 말고 다른 항목, `updated`, 본문의 바이트가 그대로임 (FR-007)
  - 첨부 폴더를 옮기지 않고 `attachments`의 경로가 유효함 (FR-024)
  - 정리 결과에 `renumbered`가 들어감 (FR-009)
- [x] T018 [P] [US1] 수렴의 테스트를 `crates/tooktak-core/tests/converge.rs`에 작성
  - 두 저장 폴더가 따로 등록한 뒤 서로의 파일을 받고 각각 정리하면 `tasks/`가 바이트까지 같음 (FR-032, SC-003)
  - 두 저장 폴더가 서로의 정리를 받기 전에 각각 정리한 뒤 합쳐도 같은 결과로 끝남 (FR-033)
- [x] T019 [P] [US1] 이전 번호의 안내의 테스트를 `crates/tooktak-core/src/store_tests.rs`와 `crates/tooktak-cli/tests/cli.rs`에 추가 (`contracts/cli.md`의 "이전 번호로 가리킨 경우", 오류 종류 `TaskRenumbered`)

### Implementation for User Story 1

- [x] T020 [US1] `crates/tooktak-core/src/reconcile.rs`에 번호 다시 주기를 구현 (T017, T018 통과)
- [x] T021 [US1] `crates/tooktak-core/src/store.rs`, `error.rs`, `crates/tooktak-cli/src/output.rs`에 이전 번호의 안내와 `also`를 구현 (T019 통과)
- [x] T022 [US1] 사람이 읽는 형태의 정리 안내 문구를 `crates/tooktak-cli/src/output.rs`에 구현하고 `quickstart.md`의 1-1을 실행해 결과를 검증 기록에 적음

**Checkpoint**: 번호가 겹친 저장 폴더가 스스로 정리되고 두 기기의 결과가 같음

---

## Phase 4: User Story 2 - 같은 할 일을 두 기기에서 고쳐도 잃는 내용이 없음 (Priority: P1)

**Goal**: 같은 할 일의 사본을 하나로 합치고 쓰지 않은 사본을 충돌 보관함에 둠

**Independent Test**: `quickstart.md`의 1-2

### Tests for User Story 2

- [x] T023 [P] [US2] 사본 합치기의 테스트를 `crates/tooktak-core/src/reconcile_tests.rs`에 추가
  - `data-model.md`의 "사본 합치기의 규칙" 전체 (FR-010~FR-013)
  - `updated`가 같은 사본의 선택이 파일을 읽은 차례와 무관함
  - 보관한 사본의 바이트가 원래 파일과 같고 이름이 `contracts/file-format.md`의 규칙을 따름
  - 남는 파일의 경로 규칙, `.sync-` 이름의 사본이 이긴 경우 포함
  - 번호가 서로 다른 사본(두 기기가 다른 새 번호를 준 경우)을 합친 뒤 번호 겹침을 다시 검사함
  - 정리 결과에 `merged`가 들어감 (FR-017)
- [x] T024 [P] [US2] 충돌 보관함의 테스트를 `crates/tooktak-core/src/conflicts_tests.rs`에 작성
  - `data-model.md`의 "충돌 보관함": 항목 이름, 조회, 내용 보기의 다른 항목, 되살리기, 지우기 (FR-014~FR-016)
  - 되살린 뒤 다시 정리해도 되살린 내용이 남음
  - `conflicts/`의 파일을 할 일로 읽지 않음
  - 목록과 휴지통에 없는 `uid`의 폴더를 지우지 않고 "할 일 없음"으로 보여 줌
- [x] T025 [P] [US2] 중단의 테스트를 `crates/tooktak-core/tests/crash.rs`에 추가: 사본을 옮기는 도중과 번호를 바꾸는 도중에 끝나도 내용을 잃지 않고 다음 정리가 이어서 함 (FR-034)
- [x] T026 [P] [US2] `conflicts` 명령의 테스트를 `crates/tooktak-cli/tests/cli.rs`에 추가 (`contracts/cli.md`의 "새 명령: 충돌 보관함", 오류 종류 `ConflictNotFound`, `ConfirmationRequired`)

### Implementation for User Story 2

- [x] T027 [US2] `crates/tooktak-core/src/reconcile.rs`에 사본 합치기와 단계의 반복을 구현 (T023, T025 통과, T018 유지)
- [x] T028 [US2] `crates/tooktak-core/src/conflicts.rs`를 구현 (T024 통과)
- [x] T029 [US2] `crates/tooktak-cli/src/args.rs`, `main.rs`, `output.rs`에 `conflicts`, `conflicts show`, `conflicts restore`, `conflicts remove`를 구현 (T026 통과)
- [x] T030 [US2] `quickstart.md`의 1-2와 1-4를 실행해 결과를 검증 기록에 적음

**Checkpoint**: Google 계정 없이 쓸 수 있는 최소 범위(US1, US2)가 끝남

---

## Phase 5: User Story 3 - 삭제와 수정이 엇갈려도 할 일이 조용히 사라지지 않음 (Priority: P2)

**Goal**: 같은 할 일이 목록과 휴지통에 함께 있을 때 한쪽만 남기고 다른 내용은 보관함

**Independent Test**: `quickstart.md`의 1-3

### Tests for User Story 3

- [x] T031 [P] [US3] 삭제한 시각의 테스트를 `crates/tooktak-core/src/trash_tests.rs`에 추가
  - `remove`가 `trashed`를 기록하고 `restore`가 지움 (`data-model.md`의 "할 일에 더하는 항목")
  - `purge`가 그 할 일의 `conflicts/<uid>/`도 지움
- [x] T032 [P] [US3] 삭제와 수정의 엇갈림의 테스트를 `crates/tooktak-core/src/reconcile_tests.rs`에 추가
  - `data-model.md`의 "삭제와 수정의 엇갈림의 규칙"의 세 조건 (FR-021, FR-022)
  - 남기지 않는 쪽의 내용이 다르면 보관하고 같으면 지움, `trashed`의 차이는 다른 것으로 보지 않음
  - 휴지통에 없는 `uid`가 다시 올라오면 보통의 할 일임 (FR-023)
  - 휴지통 안의 사본끼리도 합침
  - 정리 결과에 `kept_after_trash`, `trashed_after_edit`가 들어감
  - 가리키는 할 일이 없는 첨부 폴더를 지우지 않음 (FR-026)

### Implementation for User Story 3

- [x] T033 [US3] `crates/tooktak-core/src/trash.rs`를 고침 (T031 통과)
- [x] T034 [US3] `crates/tooktak-core/src/reconcile.rs`에 삭제와 수정의 엇갈림을 구현 (T032 통과, T018 유지)
- [x] T035 [US3] 성능 테스트를 `crates/tooktak-core/tests/perf.rs`에 추가하고 통과시킴: `quickstart.md`의 1-6 (SC-007)
- [x] T036 [US3] `quickstart.md`의 1-3, 1-5를 실행해 결과를 검증 기록에 적음

**Checkpoint**: 정리의 네 단계가 모두 동작함

---

## Phase 6: User Story 5 - Mac을 Google Drive에 연결해 올리고 받음 (Priority: P2)

**Goal**: 명령 한 번으로 저장 폴더와 Google Drive의 Tooktak 폴더를 맞춤

**Independent Test**: `quickstart.md`의 3-2~3-6

**전제**: T004의 시험 1이 통과함

### Tests for User Story 5

- [x] T037 [P] [US5] 동기화 계획의 테스트를 `crates/tooktak-core/src/syncplan_tests.rs`에 작성
  - `research.md`의 R11 표의 모든 줄을 표 기반 테스트로 옮김
  - `data-model.md`의 "동기화 계획": 동기화하는 범위, 양쪽이 바뀐 경로, 이름이 같은 Drive 파일
  - 동작의 차례: `attachments/` → `tasks/` → `trash/` → `conflicts/`, 받기와 올리기 뒤에 지우기 (FR-039)
  - 동기화 기록이 비어 있고 양쪽에 내용이 다른 같은 경로가 있으면 양쪽을 남김 (FR-051)
- [x] T038 [P] [US5] 가짜 Drive(메모리 안의 `Remote` 구현)와 동기화의 통합 테스트를 `crates/tooktak-drive/tests/sync.rs`에 작성
  - 두 저장 폴더가 가짜 Drive 하나를 거쳐 같은 결과로 끝남: 번호 겹침, 갈라진 사본, 삭제, 영구 삭제 (FR-055)
  - 올리기 직전에 Drive의 내용이 바뀌면 올리지 않고 옆에 받음 (FR-052)
  - 일부 파일이 실패해도 나머지를 처리하고 실패한 수와 올리지 못한 변경의 수를 돌려줌, 다음 실행에서 다시 올림 (FR-053)
  - 받다가 실패한 파일이 저장 폴더에 할 일로 남지 않음 (FR-028)
  - 동기화 기록을 지운 뒤 다시 실행해도 할 일을 잃지 않음 (FR-045)
  - 바뀐 것이 없으면 올리기와 받기가 0번이고 해시를 다시 계산하지 않음
- [x] T039 [P] [US5] 동기화 기록의 테스트를 `crates/tooktak-drive/src/record_tests.rs`에 작성 (`data-model.md`의 "동기화 기록 (기기별)", 깨진 기록 파일은 없는 것으로 다룸)
- [x] T040 [P] [US5] `sync` 명령의 테스트를 `crates/tooktak-cli/tests/cli.rs`에 추가: 연결하지 않은 저장 폴더의 `NotConnected`, `sync --dry-run`, Google Drive 앱의 동기화 폴더 경로의 판별 (FR-054)

### Implementation for User Story 5

- [x] T041 [US5] `crates/tooktak-core/src/syncplan.rs`를 구현 (T037 통과)
- [x] T042 [US5] `crates/tooktak-drive/src/remote.rs`(`Remote` 트레이트)와 `record.rs`를 구현 (T039 통과)
- [x] T043 [US5] `crates/tooktak-drive/src/sync.rs`를 구현: 목록 수집 → 계획 → 실행 → 정리 → 다시 올리기 (T038 통과)
- [x] T044 [P] [US5] `crates/tooktak-drive/src/secrets.rs`를 구현: `data-model.md`의 "보안 저장소의 항목", 오류 종류 `KeychainUnavailable` (FR-044)
- [x] T045 [P] [US5] `crates/tooktak-drive/src/oauth.rs`를 구현: `research.md`의 R3, access token은 메모리에만 둠, 만료되거나 거부된 refresh token은 `AuthRequired`
  - PKCE 값과 인증 주소를 만드는 부분은 단위 테스트를 먼저 작성함
- [x] T046 [US5] `crates/tooktak-drive/src/drive.rs`에 `Remote`의 Drive 구현을 작성: 목록(쪽 넘김, 상위 폴더로 경로 만들기), 받기, 올리기(새 파일과 내용 바꾸기), 휴지통으로 옮기기, 폴더 만들기, 네트워크 오류는 `Offline`, 그 밖은 `DriveError`
- [x] T047 [US5] `crates/tooktak-cli`에 `sync connect`, `sync`, `sync disconnect`를 구현 (`contracts/cli.md`의 "새 명령: 동기화", T040 통과)
- [x] T048 [US5] (실제 계정) `quickstart.md`의 3-2~3-7을 실행해 결과를 검증 기록에 적음

**Checkpoint**: 두 저장 폴더가 Google Drive를 거쳐 같은 내용이 됨

---

## Phase 7: User Story 4 - 동기화 상태를 확인함 (Priority: P3)

**Goal**: 네트워크 없이 동기화 상태와 받지 못한 첨부 파일을 보여 줌

**Independent Test**: `tooktak sync status`와 `list --json`의 `sync`가 `data-model.md`의 "동기화 상태" 값을 보여 줌

- [x] T049 [P] [US4] 동기화 상태의 테스트를 `crates/tooktak-drive/src/record_tests.rs`와 `crates/tooktak-cli/tests/cli.rs`에 추가
  - `data-model.md`의 "동기화 상태"의 여섯 값, 네트워크를 쓰지 않음
  - 첨부 파일의 세 상태와 `pending` (`data-model.md`의 "첨부 파일", FR-025)
  - 연결하지 않은 저장 폴더의 `sync`에는 `connected`만 있음
- [x] T050 [US4] `crates/tooktak-drive`에 상태 계산을, `crates/tooktak-cli`에 `sync status`, `list`의 `sync` 객체, "(아직 받지 못함)" 표시를 구현 (T049 통과)
- [x] T051 [P] [US4] 패널의 테스트를 `plugin/hooks/panel.test.tsx`에 추가: `sync.conflicts`가 1 이상이면 "충돌 보관함 N", `sync.last_error`가 있으면 원인 한 줄, 둘 다 없으면 줄이 없음 (FR-030)
- [x] T052 [US4] `plugin/hooks/cli.ts`, `state.ts`, `panel.tsx`, `plugin/types/index.d.ts`를 고침 (T051 통과)

---

## Phase 8: 플러그인의 자동 동기화와 안내

**Purpose**: 세션이 열려 있는 동안의 동기화와 정리 결과의 안내

- [x] T053 [P] [US5] 자동 동기화의 테스트를 `plugin/hooks/`의 기존 테스트 파일에 추가: 세션 시작과 5분마다 `sync --json`을 실행함, 연결하지 않은 저장 폴더에서는 실행하지 않음, 실패해도 패널과 도구가 동작함 (FR-050)
- [x] T054 [US5] `plugin/hooks/register.tsx`와 `state.ts`에 자동 동기화를 구현 (T053 통과)
- [x] T055 [P] [US1] 도구의 테스트를 `plugin/hooks/tools.test.ts`에 추가하고 `tools.ts`를 고침: `list`의 결과에 `reconciled`와 `sync`를 넣음, `TaskRenumbered`의 메시지를 그대로 돌려줌
- [x] T056 [US1] `plugin/skills/tasks/SKILL.md`에 규칙을 더함: `reconciled`가 비어 있지 않으면 바뀐 번호와 보관한 사본을 알림, 충돌 보관함의 되살리기와 지우기는 명령줄을 안내함
- [x] T057 (실제 계정) `quickstart.md`의 3-8을 실행해 결과를 검증 기록에 적음

---

## Phase 9: Polish & Cross-Cutting Concerns

- [x] T058 [P] `plugin/README.md`와 저장소의 `README.md`에 연결 방법, Google Cloud 설정, `sync`와 `conflicts` 명령을 적음 ("~합니다"체)
- [x] T059 [P] `contracts/mobile-protocol.md`를 구현과 대조해서 고침 (FR-037~FR-042): 해시의 종류, 사본의 이름, 올리는 차례가 구현과 같은지 확인함
- [x] T060 비밀 값의 점검: 저장소, 저장 폴더, 동기화 기록, 명령의 출력에 토큰과 보안 비밀이 없는지 `grep`으로 확인하고 결과를 검증 기록에 적음 (FR-044)
- [x] T061 `cargo test --workspace`, `cargo clippy --workspace`, `claude plugin test plugin`, `claude plugin validate plugin`을 실행하고 `quickstart.md`의 1부 전체를 다시 실행해 검증 기록에 적음
- [x] T062 `drive_spike.py cleanup`을 실행한 뒤 `specs/004-drive-sync/spike/`를 지움 (시험 5를 마친 뒤)
  - (사용자) 시험 2에만 쓴 OAuth 클라이언트 `Tooktak-second`를 Google Cloud에서 지움, `drive_spike.py test --only 5`도 이 클라이언트로 로그인하므로 시험 5보다 먼저 지우지 않음
  - 2026-12-19: `cleanup`이 키체인의 시험 항목 여섯 개를 지움, 스크립트와 폴더를 지움 (Git 기록에는 남음)
  - `cleanup`은 로그인이 만료되어 Drive의 시험 폴더를 지우지 못함
  - 2026-12-19: 사용자가 Drive의 `tooktak-spike-b931a93f` 폴더와 Google Cloud의 `Tooktak-second`를 지움
    - 시험 폴더가 Drive의 휴지통에 있음을 확인함, 클라이언트의 삭제는 사용자의 말로만 확인함
- [x] T063 (실제 계정) 로그인한 지 8일 뒤(2026-12-15 이후)에 시험 5를 실행하고 결과를 `research.md`에 적음, 7일에 만료되면 사용자에게 알리고 `spec.md`의 SC-013을 고침

---

## Dependencies & Execution Order

### Phase Dependencies

- Phase 1 → Phase 2 → Phase 3 → Phase 4 → Phase 5 → Phase 6 → Phase 7 → Phase 8 → Phase 9
- T003, T004(사용자의 설정과 실제 계정)는 Phase 2~5를 막지 않음
- Phase 6은 T004의 시험 1이 통과해야 시작함
- T062는 T063 뒤에 함: 그 밖의 태스크는 T063을 기다리지 않음

### User Story Dependencies

- US1: Phase 2에만 의존함
- US2: Phase 2에 의존함, `reconcile.rs`를 US1과 함께 고치므로 US1 뒤에 함
- US3: US2의 충돌 보관함에 의존함
- US5: US1~US3의 정리에 의존함
- US4: US5의 동기화 기록에 의존함

### Parallel Opportunities

- Phase 1: T002와 T005
- Phase 2: T006과 T012
- US1: T017, T018, T019
- US2: T023, T024, T025, T026
- US3: T031, T032
- US5: T037, T038, T039, T040을 함께, T044와 T045를 함께
- 같은 파일(`reconcile_tests.rs`, `cli.rs`)에 더하는 테스트 태스크는 스토리 안에서만 병렬로 봄

## Implementation Strategy

- MVP: Phase 1(T001, T005), Phase 2, US1, US2
  - Google 계정 없이 번호 겹침과 갈라진 사본을 정리함
  - 이 범위만으로도 다른 방법으로 폴더를 맞추는 사용자가 쓸 수 있음
- 다음: US3 → US5 → US4 → 플러그인
- 실제 계정이 필요한 태스크: T003, T004, T048, T057, T063
