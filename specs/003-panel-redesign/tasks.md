# Tasks: 패널 개편 (표 형식, 상태 선택, 끝난 할 일 영역, 드래그 순서 변경)

**Input**: Design documents from `/specs/003-panel-redesign/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/panel.md, quickstart.md

**Tests**: 기능 002와 같이 플러그인의 테스트 태스크를 구현 태스크보다 먼저 배치함

**Organization**: 사용자 스토리 단위로 묶어 스토리마다 따로 구현하고 검증함

## Format: `[ID] [P?] [Story] Description`

- **[P]**: 다른 파일을 다루고 앞선 미완료 태스크에 의존하지 않아 병렬 실행 가능
- **[Story]**: 태스크가 속한 사용자 스토리 (US1~US3)
- 모든 경로는 저장소 루트 기준

## 공통 규칙

- 설계 A(드래그)로 진행함 (research.md의 "시험용 패널" 절, 2026-12-06 화면 확인)
- 테스트 태스크는 테스트를 먼저 쓰고 실패를 확인한 뒤 구현 태스크로 넘어감
- 항목의 제약은 태스크에 다시 적지 않고 `data-model.md`의 `개체.항목`을 따름
- 화면과 동작은 `contracts/panel.md`를 따름
- `crates/`, `plugin/skills/`, `plugin/hooks/tools.ts`, `plugin/hooks/pasted.ts`, `plugin/hooks/commands.ts`는 고치지 않음
- 플러그인에서 `tooktak`을 실행하는 코드는 `plugin/hooks/cli.ts`를 거침
- 플러그인의 테스트는 명령 실행을 가짜 응답으로 대체하고 `claude plugin test plugin`으로 실행함
- 화면을 그리는 테스트는 화면 종류(`terminal`, `desktop`, `vscode`, `mobile`)를 돌면서 확인함
- 코드, 식별자, 커밋 메시지는 영어로 쓰고 주석과 사용자에게 보이는 글은 기존 파일과 같이 한국어로 씀

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: 고치기 전의 기준 확인

- [x] T001 `003-panel-redesign` 브랜치에서 `claude plugin test plugin`(95개 통과)과 `claude plugin validate plugin`(`error TS` 없음)을 실행해 기준을 확인

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: 모든 스토리가 쓰는 "끝나지 않은 할 일과 끝난 할 일로 나누어 읽기"

**⚠️ CRITICAL**: 이 단계가 끝나야 스토리를 시작함

- [x] T002 [P] 끝난 할 일 계산의 테스트를 `plugin/hooks/finished.test.ts`에 작성
  - `data-model.md`의 `FinishedTask.endedAt`: `completed`가 있으면 그 값, 없으면 `updated`
  - 포함 조건: 71시간 59분 전에 끝난 것은 포함, 72시간 전에 끝난 것은 제외
  - 정렬: 끝난 시각이 늦은 것부터, 같으면 번호가 큰 것부터
  - 나누기: `inbox`, `todo`, `doing`은 받은 순서를 유지한 채 끝나지 않은 쪽으로
- [x] T003 `plugin/hooks/finished.ts`에 순수 함수 `endedAt`, `split`을 구현 (T002 통과)
- [x] T004 `plugin/types/index.d.ts`에 `FinishedTask`를 추가하고 `data-model.md`의 `PanelState.finished`, `PanelState.shownFinished`를 추가 (`lastDone`은 US2에서 지움)
- [x] T005 다시 읽기의 테스트를 `plugin/hooks/panel.test.tsx`에 추가하고 기존 테스트의 가짜 응답을 `list --all`에 맞춤
  - 다시 읽기가 `list --all`을 한 번만 실행함 (`contracts/panel.md` 7절)
  - 끝난 할 일이 표에 나오지 않음
  - 72시간보다 전에 끝난 할 일이 패널 상태에 들어가지 않음
- [x] T006 `plugin/hooks/state.ts`의 `refresh`가 `list --all`을 실행하고 `finished.ts`의 `split`으로 `tasks`와 `finished`를 채우도록 고침, 모양 꼬리표를 `panel-3`으로 올림 (T005 통과)

**Checkpoint**: 패널의 겉모습은 그대로이고 패널 상태에 끝난 할 일이 들어 있음

---

## Phase 3: User Story 1 - 표로 보고 상태 바꾸기 (Priority: P1) 🎯 MVP

**Goal**: 끝나지 않은 할 일을 열이 맞는 표로 보고 행마다 상태를 골라 바꿈

**Independent Test**: 상태가 서로 다른 할 일 다섯 개에서 하나를 "진행 중"으로 바꾸고 `tooktak list`와 비교 (quickstart.md의 수동 검증 1)

### Tests for User Story 1 ⚠️

- [x] T007 [US1] 표의 테스트를 `plugin/hooks/panel.test.tsx`에 작성 (`contracts/panel.md` 2절)
  - 열의 이름 "상태", "할 일", "마감"이 맨 위에 나옴
  - 행의 순서가 코어가 돌려준 순서와 같음
  - 상태 칸과 마감 칸의 너비가 모든 행에서 같음 (12칸)
  - 제목이 한 줄 자르기(`truncate-end`)로 그려짐
  - 마감의 표시: 올해는 `MM-DD`와 `MM-DD HH:MM`, 다른 해는 `YYYY-MM-DD`, 기한이 지나면 빨간색
  - 번호가 같은 할 일의 행에 상태 선택과 순서 버튼이 없고 "(번호 중복)"이 붙음
  - 완료 버튼(key `done-<번호>`)이 없음
- [x] T008 [US1] 상태 선택의 테스트를 `plugin/hooks/panel.test.tsx`에 작성 (`contracts/panel.md` 3절)
  - 옵션 다섯 개의 순서와 이름, 지금 상태가 선택되어 있음
  - "진행 중"을 고르면 `edit <번호> --status=doing`을 실행하고 다시 읽음
  - 지금과 같은 값을 고르면 `edit`를 실행하지 않음 (FR-006)
  - 명령이 실패하면 오류 한 줄이 나오고 다시 읽음 (FR-007)
  - "완료"를 고르면 그 행이 표에서 빠짐

### Implementation for User Story 1

- [x] T009 [US1] `plugin/hooks/state.ts`에 `setStatus`를 추가하고 `complete`를 지움
- [x] T010 [US1] `plugin/hooks/panel.tsx`의 목록을 표로 고침: 열 너비 상수, 열의 이름 행, 상태 선택, 제목 버튼, 마감 칸, 행 끝의 순서 버튼 (`data-model.md`의 `TableRow`를 행의 값으로 씀)
- [x] T011 [US1] `plugin/types/index.d.ts`에 `TableRow`를 추가하고 `panel.tsx`에 할 일을 `TableRow`로 바꾸는 함수를 둠 (`TableRow.due`, `TableRow.isOverdue`, `TableRow.isRepeated`)
- [x] T012 [US1] `claude plugin test plugin`과 `claude plugin validate plugin`으로 T007, T008이 통과하는지 확인

**Checkpoint**: 모든 화면에서 표와 상태 선택이 동작하고 순서는 버튼으로 바꿈

---

## Phase 4: User Story 2 - 끝난 할 일 영역에서 되돌리기 (Priority: P2)

**Goal**: 완료하거나 취소한 할 일을 표 아래 영역에 72시간 동안 보여 주고 상태를 바꿔 되돌림

**Independent Test**: 한 시간 전에 완료한 것, 2일 전에 취소한 것, 4일 전에 완료한 것이 있는 저장 폴더에서 앞의 둘만 보이는지 확인하고 하나를 되돌림 (quickstart.md의 수동 검증 2)

### Tests for User Story 2 ⚠️

- [x] T013 [US2] 끝난 할 일 영역의 테스트를 `plugin/hooks/panel.test.tsx`에 작성 (`contracts/panel.md` 4절)
  - 제목 줄 "끝난 할 일 (최근 3일)"이 표 아래에 나옴
  - 행이 끝난 시각이 늦은 것부터 나오고 끝난 날짜가 보임
  - 행에 순서 버튼이 없음 (FR-020)
  - 끝난 할 일이 없으면 영역이 나오지 않음
  - 끝나지 않은 할 일이 없어도 끝난 할 일이 있으면 영역이 나옴
  - 상태 선택에서 "할 일"을 고르면 `edit <번호> --status=todo`를 실행함
  - 가짜 시계를 72시간 넘게 옮기고 다시 읽으면 그 행이 사라짐
  - 51개일 때 50개와 "더 보기"가 나오고 누르면 나머지가 나옴
  - "되돌리기" 버튼(key `undo`)이 어떤 경우에도 나오지 않음 (FR-013)

### Implementation for User Story 2

- [x] T014 [US2] `plugin/types/index.d.ts`에서 `PanelState.lastDone`과 `UndoEntry`를 지우고 `plugin/hooks/state.ts`에서 `undo`와 `UNDO_MS`를 지움, `moreFinished`를 추가
- [x] T015 [US2] `plugin/hooks/panel.tsx`에 끝난 할 일 영역을 그리고 되돌리기 줄을 지움
- [x] T016 [US2] 기능 002의 되돌리기 테스트를 `plugin/hooks/panel.test.tsx`에서 지우고 `claude plugin test plugin`으로 T013이 통과하는지 확인

**Checkpoint**: 완료와 취소가 끝난 할 일 영역에 나오고 그 영역에서 되돌림

---

## Phase 5: User Story 3 - 드래그로 순서 바꾸기 (Priority: P3)

**Goal**: 드래그를 쓸 수 있는 화면에서 행을 끌어 순서를 바꾸고 그 밖의 화면에서는 버튼을 유지함

**Independent Test**: 순서가 1~5인 할 일에서 다섯 번째 행을 두 번째 행에 놓고 `tooktak list`와 비교 (quickstart.md의 수동 검증 3)

### Tests for User Story 3 ⚠️

- [x] T017 [P] [US3] 화면 모듈의 테스트를 `plugin/hooks/table.test.tsx`에 작성 (`contracts/panel.md` 5절, 테스트 도구의 `ui.pointer`)
  - 손잡이 열에서 누르고 다른 행에서 떼면 `data-model.md`의 `TableMessage` 가운데 `move`를 보냄
  - 원래 행이나 표 바깥에서 떼면 아무것도 보내지 않음 (FR-017)
  - 손잡이 열 밖에서 누르면 끌지 않음
  - 번호가 같은 할 일의 행은 끌 수 없고 그 행에 놓아도 보내지 않음
  - 끄는 동안 새 props가 와도 그리는 행이 바뀌지 않고 뗀 뒤에 새 props를 그림 (`TableState.held`, FR-018)
  - 끄는 행과 놓일 행이 다른 행과 다르게 그려짐 (FR-016)
  - 상태 선택에서 고르면 `status`를, 제목을 누르면 `open`을 보냄
- [x] T018 [US3] `ui.message` 처리의 테스트를 `plugin/hooks/panel.test.tsx`에 작성 (`data-model.md` 4절)
  - 위로 옮기는 `move`는 `edit <id> --order=<to의 order>`를 실행함
  - 아래로 옮기는 `move`는 `edit <id> --order=<to의 order + 1>`을 실행함
  - 표에 없는 번호, 같은 번호끼리, 번호가 중복된 행, 모르는 `kind`, 다섯 상태가 아닌 `value`는 명령을 실행하지 않고 다시 읽음
  - `status`는 지금과 다른 값일 때만 `edit --status`를 실행함
  - `open`은 상세 보기를 엶
- [x] T019 [US3] 화면별 분기의 테스트를 `plugin/hooks/panel.test.tsx`에 작성 (`contracts/panel.md` 2절과 6절)
  - `desktop`과 `terminal`은 표를 `Client`(key `table`)로 그리고 순서 버튼이 없음
  - `vscode`와 `mobile`은 표를 직접 그리고 ↑, ↓, ⇈ 버튼이 있음 (FR-019)
  - 끝나지 않은 할 일이 하나뿐이면 순서 버튼이 없음

### Implementation for User Story 3

- [x] T020 [US3] `plugin/hooks/table.tsx`에 화면 모듈을 구현: 표 그리기, 손잡이 열, 포인터 처리, 끄는 동안의 행 고정, `post` (T017 통과)
  - 행 높이 계산과 손잡이 열 판정은 시험용 패널의 방식을 따름 (research.md R1)
- [x] T021 [US3] `plugin/types/index.d.ts`에 `TableMessage`를 추가하고 `plugin/hooks/state.ts`에 `move`와 받은 값을 검증하는 `handleMessage`를 구현 (T018 통과)
- [x] T022 [US3] `plugin/hooks/register.tsx`에 `ui.message` 훅을 추가하고 `plugin/hooks/panel.tsx`가 화면 종류에 따라 `Client`나 직접 그린 표를 고르게 함 (T019 통과)
- [x] T023 [US3] `claude plugin test plugin`과 `claude plugin validate plugin`으로 전체가 통과하는지 확인

**Checkpoint**: 데스크톱 앱에서 드래그로, VS Code와 모바일에서 버튼으로 순서를 바꿈

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: 문서, 검증, 정리

- [x] T024 [P] `plugin/README.md`의 "패널" 절을 표, 상태 선택, 끝난 할 일 영역, 드래그에 맞게 고침
- [x] T025 [P] `specs/002-claude-plugin/contracts/panel.md`의 맨 위에 목록 화면의 계약은 `specs/003-panel-redesign/contracts/panel.md`가 대신한다는 한 줄을 추가
- [x] T026 성능 확인: quickstart.md의 수동 검증 6을 실행하고 결과를 `specs/003-panel-redesign/quickstart.md`의 검증 기록에 적음 (SC-007)
- [x] T027 패널과 명령줄의 결과 비교: quickstart.md의 수동 검증 5를 패널이 실행하는 명령의 인자로 실행하고 결과를 검증 기록에 적음 (SC-006)
- [x] T028 전체 확인: `claude plugin test plugin`, `claude plugin validate plugin`, `cargo test --workspace`, `git diff --stat main -- crates`(변경 없음)를 실행하고 결과를 검증 기록에 적음 (FR-023)
- [ ] T029 화면 확인: 사용자가 quickstart.md의 수동 검증 1, 2, 3을 데스크톱 앱에서 실행하고 결과를 검증 기록에 적음
- [x] T030 시험용 패널 삭제: 이 세션의 mod 폴더에서 `tooktak-drag-spike`를 지우고 research.md의 "시험용 패널" 절에 지웠다고 적음

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: 의존 없음
- **Foundational (Phase 2)**: Setup에 의존, 모든 스토리를 막음
- **US1 (Phase 3)**: Foundational에 의존
- **US2 (Phase 4)**: Foundational과 US1의 `setStatus`(T009)에 의존
- **US3 (Phase 5)**: US1의 표(T010, T011)에 의존, US2와는 무관
- **Polish (Phase 6)**: 구현한 스토리가 모두 끝난 뒤

### User Story Dependencies

- **US1 (P1)**: Foundational에만 의존
- **US2 (P2)**: US1의 상태 선택으로 되돌리므로 US1 뒤에 진행
- **US3 (P3)**: US1의 표와 `TableRow`를 화면 모듈로 옮겨 쓰므로 US1 뒤에 진행

### Within Each User Story

- 테스트를 먼저 쓰고 실패를 확인한 뒤 구현
- 타입 → 상태와 동작(`state.ts`) → 화면(`panel.tsx`, `table.tsx`) → 진입점 연결 → 테스트 통과 순서

### Parallel Opportunities

- Phase 2: T002는 다른 파일이므로 T004와 병렬
- US1, US2: 테스트가 모두 `panel.test.tsx`에 있으므로 차례로 작성
- US3: T017(`table.test.tsx`)은 T018, T019(`panel.test.tsx`)와 병렬
- Phase 6: T024와 T025

---

## Parallel Example: User Story 3

```bash
# 서로 다른 파일의 테스트를 함께 작성:
Task: "화면 모듈의 테스트를 plugin/hooks/table.test.tsx에 작성"
Task: "ui.message 처리의 테스트를 plugin/hooks/panel.test.tsx에 작성"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Phase 1, Phase 2를 끝냄
2. US1을 끝냄
3. 멈추고 확인: 표와 상태 선택을 화면에서 봄
   - 이 시점에는 완료한 할 일이 패널에서 사라지기만 하고 끝난 할 일 영역이 없음
   - 되돌리려면 대화에서 요청해야 하므로 US2까지 이어서 진행할 것을 권장함

### Incremental Delivery

1. Setup + Foundational: 겉모습은 그대로
2. US1: 표와 상태 선택, 순서는 버튼
3. US2: 끝난 할 일 영역과 되돌리기
4. US3: 데스크톱 앱에서 드래그, 버튼은 드래그를 쓸 수 없는 화면에만 남음
5. 스토리마다 테스트가 통과하면 커밋함

---

## Notes

- 태스크 수: 30개 (Setup 1, Foundational 5, US1 6, US2 4, US3 7, Polish 7)
- 요구 사항과 태스크의 대응
  - FR-001~FR-003: T007, T010, T011
  - FR-004~FR-007: T008, T009, T010
  - FR-008~FR-013: T002~T006, T013~T016
  - FR-014~FR-020: T017~T023
  - FR-021: T027
  - FR-022: T008, T018 (명령만 실행하는지 확인)
  - FR-023: T028
- `data-model.md`의 항목과 태스크의 대응
  - `FinishedTask.endedAt`: T002, T003
  - `PanelState.finished`, `PanelState.shownFinished`: T004, T006
  - `PanelState.lastDone` 삭제: T014
  - `TableRow`의 항목: T011
  - `TableMessage`의 `status`, `move`, `open`: T017, T018, T021
  - `TableState.held`: T017, T020
- 드래그를 쓸 수 있는 화면에서 순서 버튼을 숨기는 것은 `contracts/panel.md`의 기본값, 사용자가 화면 확인(T029) 때 다르게 정하면 고침
- 화면 확인이 필요한 태스크(T029)는 사용자가 실행함
