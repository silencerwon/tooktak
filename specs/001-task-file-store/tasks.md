# Tasks: 할 일 파일 저장소 (코어 데이터 모델과 파일 포맷)

**Input**: Design documents from `/specs/001-task-file-store/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/file-format.md, contracts/cli.md, quickstart.md

**Tests**: 원칙 VI에 따라 테스트 태스크를 포함하고 구현 태스크보다 먼저 배치함

**Organization**: 사용자 스토리 단위로 묶어 스토리마다 따로 구현하고 검증함

## Format: `[ID] [P?] [Story] Description`

- **[P]**: 다른 파일을 다루고 앞선 미완료 태스크에 의존하지 않아 병렬 실행 가능
- **[Story]**: 태스크가 속한 사용자 스토리 (US1~US5)
- 모든 경로는 저장소 루트 기준

## 공통 규칙

- 테스트 태스크는 테스트를 먼저 쓰고 실패를 확인한 뒤 구현 태스크로 넘어감
- 항목의 제약은 태스크에 다시 적지 않고 `data-model.md`의 `개체.항목`을 따름
- 명령과 출력은 `contracts/cli.md`, 파일 규격은 `contracts/file-format.md`를 따름
- 코드, 식별자, 주석, 커밋 메시지는 영어로 씀

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: 워크스페이스와 크레이트의 뼈대 구성

- [x] T001 Cargo 워크스페이스 정의와 공통 설정(edition 2024, 공통 lint)을 `Cargo.toml`에 작성
- [x] T002 [P] 코어 크레이트 뼈대와 의존성(`serde_yaml_ng`, `chrono`, `thiserror`, `tempfile`, `unicode-normalization`)을 `crates/tooktak-core/Cargo.toml`, `crates/tooktak-core/src/lib.rs`에 작성
- [x] T003 [P] CLI 크레이트 뼈대와 의존성(`clap`, `serde_json`, `chrono`, 개발용 `tempfile`)을 `crates/tooktak-cli/Cargo.toml`, `crates/tooktak-cli/src/main.rs`에 작성
- [x] T004 [P] 빌드 산출물 제외 규칙(`target/`)을 `.gitignore`에 추가하고 포맷 설정을 `rustfmt.toml`에 작성
- [x] T005 `cargo build --workspace`와 `cargo test --workspace`가 빈 상태로 통과하는지 확인

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: 모든 사용자 스토리가 쓰는 자료 구조, 파일 포맷, 안전한 저장

**⚠️ CRITICAL**: 이 단계가 끝나기 전에는 사용자 스토리 작업을 시작하지 않음

- [x] T006 오류 종류와 문제 종류를 `data-model.md`의 "검증 규칙과 오류 종류", "불러오기 결과" 표대로 `crates/tooktak-core/src/error.rs`에 정의
- [x] T007 `Task`, `Status`, `Due` 타입을 `data-model.md`의 "할 일", "상태", "마감일" 표대로 `crates/tooktak-core/src/model.rs`에 정의 (`Task.id`, `Task.title`, `Task.status`, `Task.order`, `Task.due`, `Task.links`, `Task.attachments`, `Task.source_text`, `Task.created`, `Task.updated`, `Task.completed`, 포맷 버전, 모르는 항목)
- [x] T008 [P] 프론트매터와 본문의 파싱, 직렬화 단위 테스트를 `crates/tooktak-core/src/format.rs`의 테스트 모듈에 작성 (`contracts/file-format.md`의 예시, 키 순서, 값이 없는 선택 키 생략, CRLF 읽기, 본문 바이트 보존)
- [x] T009 [P] 파일 이름 생성과 NFC 정규화 단위 테스트를 `crates/tooktak-core/src/slug.rs`의 테스트 모듈에 작성 (금지 문자, 이모지, 30자 제한, 남는 글자가 없는 제목, 번호 9999 초과)
- [x] T010 프론트매터와 본문의 파싱, 직렬화를 `crates/tooktak-core/src/format.rs`에 구현 (순서가 유지되는 매핑, 아는 키를 정해진 순서로 쓰고 모르는 키를 뒤에 붙임)
- [x] T011 [P] 파일 이름 생성과 NFC 정규화를 `crates/tooktak-core/src/slug.rs`에 구현
- [x] T012 저장 폴더 열기, 할 일 불러오기, 안전한 쓰기 단위 테스트를 `crates/tooktak-core/src/store.rs`의 테스트 모듈에 작성 (하위 폴더 생성, `tasks/` 바로 아래 `.md`만 읽기, 점으로 시작하는 파일 무시, 임시 파일 후 이름 변경, 값이 같으면 다시 쓰지 않음)
- [x] T013 저장 폴더 열기, 할 일 불러오기(`LoadReport`), 안전한 쓰기, 번호 찾기를 `crates/tooktak-core/src/store.rs`에 구현 (`research.md` R7, R8)
- [x] T014 공통 옵션(`--store`, `TOOKTAK_STORE`, `--json`)과 하위 명령의 틀을 `crates/tooktak-cli/src/args.rs`에 정의
- [x] T015 사람이 읽는 출력과 JSON 출력의 틀(성공, 실패, 문제 목록)을 `crates/tooktak-cli/src/output.rs`에 구현
- [x] T016 저장 폴더 미지정 시 종료 코드 2를 확인하는 테스트를 `crates/tooktak-cli/tests/cli.rs`에 먼저 작성한 뒤 오류 종류를 종료 코드 0, 1, 2로 바꾸는 진입점을 `crates/tooktak-cli/src/main.rs`에 구현

**Checkpoint**: 할 일 파일을 읽고 쓰는 기반이 준비되어 사용자 스토리 구현을 시작할 수 있는 상태

---

## Phase 3: User Story 1 - 할 일 등록과 조회 (Priority: P1) 🎯 MVP

**Goal**: 제목만으로 할 일을 등록하고 목록과 상세를 조회

**Independent Test**: 빈 저장 폴더에서 할 일 세 개를 등록한 뒤 목록 조회 결과와 상세 조회 결과가 입력한 내용과 같은지 확인

### Tests for User Story 1

- [x] T017 [P] [US1] 제목, 상태, 순서, 마감일 입력의 검증 단위 테스트를 `crates/tooktak-core/src/validate.rs`의 테스트 모듈에 작성 (`data-model.md`의 `Task.title`, `Task.status`, `Task.order`, `Task.due`)
- [x] T018 [P] [US1] 맨 뒤 순서 계산 단위 테스트를 `crates/tooktak-core/src/order.rs`의 테스트 모듈에 작성 (끝나지 않은 할 일이 없을 때 1, 빈 번호가 있을 때)
- [x] T019 [P] [US1] 거르기와 정렬 단위 테스트를 `crates/tooktak-core/src/query.rs`의 테스트 모듈에 작성 (기본 목록, 상태로 거르기, `today`, `week`, `overdue`, 순서가 같을 때 번호 순)
- [x] T020 [P] [US1] User Story 1의 수락 시나리오 8개를 통합 테스트로 `crates/tooktak-cli/tests/cli.rs`에 작성 (`add`, `list`, `show`, `--json` 출력 형식 포함)

### Implementation for User Story 1

- [x] T021 [P] [US1] 입력 검증을 `crates/tooktak-core/src/validate.rs`에 구현 (`data-model.md`의 `Task.title`, `Task.status`, `Task.order`, `Task.due`)
- [x] T022 [P] [US1] 맨 뒤 순서 계산을 `crates/tooktak-core/src/order.rs`에 구현
- [x] T023 [P] [US1] 거르기와 정렬을 `crates/tooktak-core/src/query.rs`에 구현
- [x] T024 [US1] 할 일 등록(번호 부여, 맨 뒤 순서, 생성 시각과 수정 시각 기록, 파일 이름 생성)과 번호로 찾기를 `crates/tooktak-core/src/store.rs`에 구현하고 공개 API를 `crates/tooktak-core/src/lib.rs`에 노출
- [x] T025 [US1] `add`, `list`, `show` 명령의 인자와 입력 형식 해석(상태의 한국어 이름, 마감일 형식)을 `crates/tooktak-cli/src/args.rs`에 구현
- [x] T026 [US1] 할 일 하나와 목록의 출력(한국어 상태 이름, "기한 지남" 표시, JSON)을 `crates/tooktak-cli/src/output.rs`에 구현
- [x] T027 [US1] `add`, `list`, `show` 명령의 실행을 `crates/tooktak-cli/src/main.rs`에 연결하고 T020의 테스트 통과를 확인

**Checkpoint**: 명령줄에서 할 일을 등록하고 조회하는 최소 기능이 동작하는 상태

---

## Phase 4: User Story 2 - 수정, 순서 변경, 상태 변경 (Priority: P2)

**Goal**: 등록한 할 일의 항목, 순서, 상태를 변경

**Independent Test**: 할 일 세 개를 등록한 뒤 한 개의 순서를 맨 앞으로 옮기고 다른 한 개를 완료 처리하여 순서, 완료 시각, 기본 목록을 확인

### Tests for User Story 2

- [x] T028 [P] [US2] 순서 밀기 단위 테스트를 `crates/tooktak-core/src/order.rs`의 테스트 모듈에 작성 (`data-model.md` "순서"의 예시, 빈 번호에서 멈춤, 대상의 원래 자리를 빈 번호로 봄)
- [x] T029 [P] [US2] 상태 변경 규칙 단위 테스트를 `crates/tooktak-core/src/model.rs`의 테스트 모듈에 작성 (`data-model.md` "상태를 변경할 때 함께 바뀌는 항목" 표의 일곱 가지 경우)
- [x] T030 [P] [US2] User Story 2의 수락 시나리오 6개를 통합 테스트로 `crates/tooktak-cli/tests/cli.rs`에 추가 (`edit`, 실패 시 파일이 바뀌지 않는지 포함)

### Implementation for User Story 2

- [x] T031 [P] [US2] 순서 밀기 계산을 `crates/tooktak-core/src/order.rs`에 구현
- [x] T032 [P] [US2] 상태 변경 규칙(순서와 완료 시각 처리)을 `crates/tooktak-core/src/model.rs`에 구현
- [x] T033 [US2] 할 일 수정(바뀐 값만 반영, 수정 시각 갱신, 밀리는 할 일을 뒤에서부터 쓰고 대상을 마지막에 씀)을 `crates/tooktak-core/src/store.rs`에 구현 (`research.md` R7)
- [x] T034 [US2] `edit` 명령의 인자(`--title`, `--detail`, `--order`, `--due`, `--no-due`, `--status`)와 실행을 `crates/tooktak-cli/src/args.rs`, `crates/tooktak-cli/src/main.rs`에 구현하고 T030의 테스트 통과를 확인

**Checkpoint**: User Story 1과 2가 각각 따로 동작하는 상태

---

## Phase 5: User Story 3 - 원문 링크와 캡처 보관 (Priority: P3)

**Goal**: 할 일에 원문 링크, 원문 텍스트, 첨부 파일을 남기고 조회

**Independent Test**: 원문 링크, 원문 텍스트, 캡처 이미지를 넣어 등록한 뒤 상세 조회에 세 가지가 나오는지, 이미지가 저장 폴더에 복사되었는지 확인

### Tests for User Story 3

- [x] T035 [P] [US3] 첨부 파일과 원문 텍스트 파일 단위 테스트를 `crates/tooktak-core/src/attach.rs`의 테스트 모듈에 작성 (복사, 이름이 겹칠 때 `-2`, 제거 시 파일 삭제, 없는 파일 거부, 원문 텍스트 바이트 보존, NFC와 NFD 경로 비교, `..` 경로 거부)
- [x] T036 [P] [US3] User Story 3의 수락 시나리오 5개를 통합 테스트로 `crates/tooktak-cli/tests/cli.rs`에 추가

### Implementation for User Story 3

- [x] T037 [US3] 첨부 파일 복사와 제거, 원문 텍스트 파일 쓰기와 읽기, 없는 첨부 파일 확인을 `crates/tooktak-core/src/attach.rs`에 구현 (`data-model.md`의 `Task.attachments`, `Task.source_text`, `Task.links`)
- [x] T038 [US3] 등록과 수정에 원문 처리를 연결(검증에 실패하면 어떤 파일도 복사하지 않음)하도록 `crates/tooktak-core/src/store.rs`를 수정
- [x] T039 [US3] `add`와 `edit`의 원문 옵션(`--link`, `--remove-link`, `--attach`, `--detach`, `--source-text`, `--source-file`, `--no-source-text`)을 `crates/tooktak-cli/src/args.rs`, `crates/tooktak-cli/src/main.rs`에 구현
- [x] T040 [US3] 상세 조회 출력에 원문 링크, 첨부 파일("(파일 없음)" 표시 포함), 원문 텍스트를 `crates/tooktak-cli/src/output.rs`에 추가하고 T036의 테스트 통과를 확인

**Checkpoint**: User Story 1~3이 각각 따로 동작하는 상태

---

## Phase 6: User Story 4 - 앱 밖에서 파일을 수정해도 안전 (Priority: P4)

**Goal**: 직접 만들거나 수정한 파일을 그대로 읽고 읽을 수 없는 파일이 있어도 나머지를 정상 처리

**Independent Test**: 할 일 파일 하나를 텍스트 편집기로 수정하고 깨진 파일 하나를 넣은 뒤 목록 조회가 정상 동작하는지, 깨진 파일을 따로 보고하는지 확인

### Tests for User Story 4

- [x] T041 [P] [US4] 읽고 다시 저장해도 바이트가 같은지 검증하는 테스트를 `crates/tooktak-core/tests/roundtrip.rs`에 작성 (SC-003, 모르는 키 보존, 본문 보존)하고 저장 폴더를 다른 위치로 복사한 뒤 할 일과 첨부 파일이 그대로 조회되는지 검증하는 테스트를 같은 파일에 작성 (SC-005)
- [x] T042 [P] [US4] 직접 수정한 파일과 깨진 파일의 테스트를 `crates/tooktak-core/tests/external_edit.rs`에 작성 (`contracts/file-format.md` "읽을 수 없는 파일"의 다섯 가지 경우, 번호 없는 파일, 제목뿐인 파일, 중복 번호, 순서가 같은 파일, 더 새로운 포맷 버전)
- [x] T043 [P] [US4] User Story 4의 수락 시나리오 5개를 통합 테스트로 `crates/tooktak-cli/tests/cli.rs`에 추가 (문제 목록의 출력, 깨진 파일이 바뀌지 않는지 포함)

### Implementation for User Story 4

- [x] T044 [US4] 빠진 값 채우기(`id`, `tooktak`, `created`, `updated`, 끝나지 않은 할 일의 `order`)와 파일 기록을 `crates/tooktak-core/src/store.rs`에 구현 (`contracts/file-format.md` "프론트매터의 키" 표의 "없을 때" 열, 입력 검증을 통과한 뒤에만 기록)
- [x] T045 [US4] 문제 찾기(`unreadable`, `duplicate_id`, `missing_attachment`, `newer_format`)와 중복 번호를 지정한 수정, 삭제의 거부를 `crates/tooktak-core/src/store.rs`에 구현
- [x] T046 [US4] 문제 목록을 사람이 읽는 형태(표준 오류)와 JSON의 `problems`로 출력하도록 `crates/tooktak-cli/src/output.rs`를 수정하고 T041~T043의 테스트 통과를 확인

**Checkpoint**: User Story 1~4가 각각 따로 동작하는 상태

---

## Phase 7: User Story 5 - 삭제와 복구 (Priority: P5)

**Goal**: 할 일을 휴지통으로 옮기고 복구하거나 영구 삭제

**Independent Test**: 첨부 파일이 있는 할 일을 삭제해 목록에서 사라졌는지 확인하고 복구한 뒤 첨부 파일까지 삭제 전과 같은지 확인

### Tests for User Story 5

- [x] T047 [P] [US5] 삭제, 복구, 영구 삭제 단위 테스트를 `crates/tooktak-core/src/trash.rs`의 테스트 모듈에 작성 (첨부 파일 폴더 이동 순서, 중간에 멈춘 뒤 다시 실행, 휴지통의 번호를 새 번호 계산에 포함, 복구 시 삭제 전의 순서 유지)
- [x] T048 [P] [US5] User Story 5의 수락 시나리오 3개를 통합 테스트로 `crates/tooktak-cli/tests/cli.rs`에 추가 (`purge`의 `--yes`, 터미널이 아닐 때 종료 코드 2 포함)

### Implementation for User Story 5

- [x] T049 [US5] 삭제, 휴지통 목록, 복구, 영구 삭제를 `crates/tooktak-core/src/trash.rs`에 구현 (`research.md` R7의 이동 순서)
- [x] T050 [US5] `rm`, `trash`, `restore`, `purge` 명령의 인자, 확인 질문, 실행을 `crates/tooktak-cli/src/args.rs`, `crates/tooktak-cli/src/main.rs`에 구현하고 T047, T048의 테스트 통과를 확인

**Checkpoint**: 모든 사용자 스토리가 각각 따로 동작하는 상태

---

## Phase 8: Polish & Cross-Cutting Concerns

**Purpose**: 성능, 안전성, 문서 확인

- [x] T051 [P] 할 일 1,000개에서 기본 목록 조회가 1초 안에 끝나는지 확인하는 테스트를 `crates/tooktak-core/tests/perf.rs`에 작성 (`#[ignore]`, SC-002)
- [x] T052 [P] 저장 도중 강제 종료를 100회 반복해도 손상된 파일이 없는지 확인하는 테스트를 `crates/tooktak-core/tests/crash.rs`에 작성 (`#[ignore]`, SC-007)
- [x] T053 Edge Cases 17개 중 통합 테스트가 없는 경우를 찾아 `crates/tooktak-cli/tests/cli.rs`에 추가
- [x] T054 [P] 설치, 저장 폴더 지정, 명령 예시를 담은 `README.md`를 저장소 루트에 작성
- [x] T055 `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, `cargo test --workspace`, `cargo test --workspace --release -- --ignored`를 실행해 모두 통과하는지 확인
- [ ] T056 `specs/001-task-file-store/quickstart.md`의 수동 검증 1~7을 실행하고 결과를 기록

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: 선행 조건 없음
- **Foundational (Phase 2)**: Setup 완료 후 시작, 모든 사용자 스토리의 선행 조건
- **User Stories (Phase 3~7)**: Foundational 완료 후 시작
- **Polish (Phase 8)**: 구현하기로 한 사용자 스토리가 모두 끝난 뒤 시작

### User Story Dependencies

- **US1 (P1)**: Foundational에만 의존
- **US2 (P2)**: US1의 등록 기능과 `store.rs`의 번호로 찾기에 의존
- **US3 (P3)**: US1의 등록 기능에 의존, 수정 옵션은 US2의 `edit` 명령에 의존
- **US4 (P4)**: US1의 목록 조회에 의존, 수정 시 보존 시나리오는 US2에 의존
- **US5 (P5)**: US1의 등록 기능에 의존, 첨부 파일 이동 테스트는 US3에 의존

### Within Each User Story

- 테스트를 먼저 쓰고 실패를 확인한 뒤 구현
- 코어 구현 → CLI 인자 → 출력 → 통합 테스트 통과 확인 순서

### Parallel Opportunities

- Phase 1: T002, T003, T004
- Phase 2: T008과 T009, T011은 T010과 병렬
- US1: 테스트 T017~T020, 구현 T021~T023
- US2: 테스트 T028~T030, 구현 T031과 T032
- US3: 테스트 T035와 T036
- US4: 테스트 T041~T043
- US5: 테스트 T047과 T048
- Phase 8: T051, T052, T054
- `crates/tooktak-core/src/store.rs`와 `crates/tooktak-cli/tests/cli.rs`는 여러 스토리가 함께 고치는 파일이므로 스토리를 동시에 진행하지 않음

---

## Parallel Example: User Story 1

```text
# 테스트를 함께 작성
T017 validate.rs 테스트
T018 order.rs 테스트
T019 query.rs 테스트
T020 cli.rs 통합 테스트

# 입출력이 없는 모듈을 함께 구현
T021 validate.rs
T022 order.rs
T023 query.rs
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

- Phase 1 Setup 완료
- Phase 2 Foundational 완료
- Phase 3 User Story 1 완료
- 멈추고 검증: `quickstart.md`의 수동 검증 1 실행
- 이 시점에 명령줄에서 할 일을 등록하고 조회하는 것이 가능함

### Incremental Delivery

- US1 완료 → 검증 → 커밋 (MVP)
- US2 완료 → 검증 → 커밋
- US3 완료 → 검증 → 커밋
- US4 완료 → 검증 → 커밋
- US5 완료 → 검증 → 커밋
- Phase 8 완료 → 전체 검증

---

## Notes

- 태스크 하나 또는 논리적으로 묶이는 태스크 묶음마다 커밋
- 체크포인트마다 해당 스토리를 따로 검증
- 모듈의 단위 테스트는 `#[path]`로 연결한 `<모듈>_tests.rs` 파일에 둠
  - 예: `crates/tooktak-core/src/format.rs`의 테스트 모듈은 `crates/tooktak-core/src/format_tests.rs`
- `add --order`가 순서 밀기를 쓰므로 T028과 T031은 User Story 1과 함께 구현함
- Rust 1.100.1을 Homebrew의 rustup으로 설치함
  - 셸의 PATH에 `/opt/homebrew/opt/rustup/bin`이 필요함
