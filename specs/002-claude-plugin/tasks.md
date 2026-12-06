# Tasks: Claude 플러그인 (패널, 던져서 등록, 대화 중 할 일 관리)

**Input**: Design documents from `/specs/002-claude-plugin/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/tools.md, contracts/panel.md, contracts/skill.md, quickstart.md

**Tests**: 원칙 VI에 따라 코어의 테스트 태스크를 구현 태스크보다 먼저 배치하고, 플러그인에도 같은 순서를 적용함

**Organization**: 사용자 스토리 단위로 묶어 스토리마다 따로 구현하고 검증함

## Format: `[ID] [P?] [Story] Description`

- **[P]**: 다른 파일을 다루고 앞선 미완료 태스크에 의존하지 않아 병렬 실행 가능
- **[Story]**: 태스크가 속한 사용자 스토리 (US1~US4)
- 모든 경로는 저장소 루트 기준

## 공통 규칙

- 테스트 태스크는 테스트를 먼저 쓰고 실패를 확인한 뒤 구현 태스크로 넘어감
- 항목의 제약은 태스크에 다시 적지 않고 `data-model.md`의 `개체.항목`을 따름
- 도구는 `contracts/tools.md`, 패널과 슬래시 명령은 `contracts/panel.md`, 스킬은 `contracts/skill.md`를 따름
- 플러그인에서 `tooktak`을 실행하는 코드는 `plugin/hooks/cli.ts`에만 둠
- 플러그인의 테스트는 명령 실행을 가짜 응답으로 대체하고 `claude plugin test plugin`으로 실행함
- 코드, 식별자, 주석, 커밋 메시지는 영어로 쓰고 사용자에게 보이는 글은 한국어로 씀

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: 플러그인 폴더의 뼈대 구성

- [x] T001 플러그인 선언(이름 `tooktak`, 버전, `userConfig`의 `PluginConfig.store`와 `PluginConfig.bin`, 타입 계약 경로)을 `data-model.md`의 "플러그인 설정" 표대로 `plugin/.claude-plugin/plugin.json`에 작성
- [x] T002 [P] 모듈 경로를 `plugin/hooks/hooks.json`에, 아무것도 등록하지 않는 진입점을 `plugin/hooks/register.tsx`에 작성
- [x] T003 [P] `$.state` 타입 계약의 뼈대를 `plugin/types/index.d.ts`에, 타입 검사 설정을 `plugin/tsconfig.json`에 작성
- [x] T004 `claude plugin validate plugin`이 빈 상태로 타입 오류 없이 통과하는지 확인하고, `claude --plugin-dir plugin`으로 플러그인이 불려 오는지 확인 (`plugin/hooks/` 안의 `*.test.ts` 파일이 모듈로 불려 오지 않는지도 확인하고, 불려 오면 테스트 파일을 `plugin/tests/`로 옮기도록 `plan.md`를 고침)

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: 위험 확인, 그리고 모든 사용자 스토리가 쓰는 명령 실행과 연결 상태

**⚠️ CRITICAL**: 이 단계가 끝나기 전에는 사용자 스토리 작업을 시작하지 않음

- [x] T005 훅에서 `$.process.run`으로 `tooktak --version`을 2초마다 실행할 때 권한 확인이 뜨는지 실제 세션에서 확인하고 결과를 `specs/002-claude-plugin/research.md`의 R15에 기록 (뜨면 R15의 대체안으로 `plan.md`와 T025를 고침)
- [x] T006 [P] 붙여 넣은 이미지가 `prompt.submit`의 `e.attachments`에 `id`와 함께 들어오고 `$.prompt.media`로 바이트가 읽히는지 터미널과 데스크톱 앱에서 확인하고 결과를 `specs/002-claude-plugin/research.md`의 R5에 기록 (읽히지 않으면 R5의 대체안으로 T017과 `contracts/skill.md`를 고침)
- [x] T007 [P] 데스크톱 앱의 패널에서 Markdown 요소가 `![](file:…)` 이미지를 그리는지 확인하고 결과를 `specs/002-claude-plugin/research.md`의 R8에 기록 (패널이 있어야 확인할 수 있으므로 US2의 T022 뒤에 확인) (Markdown 요소의 이미지 표시는 확인하지 않고 종결함, 패널은 R8의 결정대로 "열기" 버튼을 쓰고 사용자가 2026-12-06에 붙여 넣은 이미지의 등록과 상세 보기를 화면에서 확인함)
- [x] T008 명령 실행과 연결 상태 판단의 테스트를 `plugin/hooks/cli.test.ts`에 작성 (`--store`와 `--json`을 항상 붙임, 성공 JSON 해석, 실패 JSON의 `kind`와 `message` 전달, `Connection`의 네 값을 `data-model.md`의 "연결 상태" 표대로 판단, `store`가 비었거나 폴더가 없으면 명령을 실행하지 않음)
- [x] T009 명령 실행 함수(인자 배열 조립, 표준 입력 전달, JSON 해석)와 `data-model.md`의 "연결 상태" 표에 있는 `Connection`의 네 값 판단을 `plugin/hooks/cli.ts`에 구현 (`research.md` R2, R10)
- [x] T010 `PanelState`의 항목과 `UndoEntry`를 `data-model.md`의 "패널 상태", "되돌리기 항목" 표대로 `plugin/types/index.d.ts`에 선언하고, 상태 참조와 목록 다시 읽기 함수를 `plugin/hooks/state.ts`에 구현 (`PanelState.connection`, `PanelState.tasks`, `PanelState.problems`, `PanelState.shown`, `PanelState.selected`, `PanelState.lastDone`, `PanelState.error`, `UndoEntry.id`, `UndoEntry.status`, `UndoEntry.order`, `UndoEntry.expiresAt`)

**Checkpoint**: 플러그인이 설정값으로 `tooktak`을 실행하고 결과를 상태에 담는 기반이 준비된 상태

---

## Phase 3: User Story 1 - 던져서 등록 (Priority: P1) 🎯 MVP

**Goal**: 대화에 던진 글, 링크, 이미지를 Claude가 할 일로 정리해 원문과 함께 등록

**Independent Test**: 빈 저장 폴더를 `store`에 지정하고 글 하나, 링크 하나, 이미지 하나를 차례로 던진 뒤 `tooktak list`와 `tooktak show`로 할 일 세 개와 원문을 확인

### Tests for User Story 1

- [x] T011 [P] [US1] `list`, `add`, `edit` 도구의 테스트를 `plugin/hooks/tools.test.ts`에 작성 (입력을 `contracts/tools.md`의 표대로 명령 인자로 바꿈, `source_text`를 `--source-file -`와 표준 입력으로 바이트 그대로 넘김, `source_text`가 `prompt:<n>`이면 보관한 글 전체를 넘기고 없는 핸들은 `UnknownPrompt`, `due: null`은 `--no-due`, `source_text: null`은 `--no-source-text`, 실패하면 `{ kind, message }` 오류, `problems`를 결과에 포함, 연결 상태가 `ready`가 아니면 해당 오류 종류)
- [x] T012 [P] [US1] 보낸 글과 붙여 넣은 이미지 보관의 테스트를 `plugin/hooks/pasted.test.ts`에 작성 (`PastedPrompt.handle`이 `prompt:1`부터 증가하고 `PastedPrompt.text`가 보낸 글과 같음, 슬래시 명령은 보관하지 않음, `PastedImage.handle`이 `pasted:1`부터 증가, 각각 최근 10개만 보관, `context`에 핸들 안내와 오늘 날짜와 요일을 붙임, `store`가 비어 있으면 아무것도 하지 않음, `add`가 `pasted:<n>`을 받으면 `.tooktak-inbox/`에 쓰고 `--attach`로 넘긴 뒤 지움, 명령이 실패해도 그 파일을 지움, 세션을 시작할 때 `.tooktak-inbox/`에 남은 파일을 지움, 없는 핸들은 `UnknownPastedImage`)

### Implementation for User Story 1

- [x] T013 [US1] `list`, `add`, `edit` 도구의 규격 등록과 `tool.run` 처리를 `plugin/hooks/tools.ts`에 구현 (`research.md` R3, R4, `list`와 `add`는 `isDeferred: false`, `list`는 `isReadOnly: true`)
- [x] T014 [US1] 도구 등록을 `plugin/hooks/register.tsx`의 `session.start`에 연결
- [x] T015 [US1] `prompt.submit` 훅(보낸 글과 이미지 바이트의 메모리 보관, `context` 추가), 핸들을 글이나 파일로 바꾸는 함수, 세션 시작 시 `.tooktak-inbox/` 정리를 `plugin/hooks/pasted.ts`에 구현하고 `plugin/hooks/register.tsx`에 연결 (`data-model.md`의 `PastedPrompt.handle`, `PastedPrompt.text`, `PastedImage.handle`, `PastedImage.filename`, `PastedImage.mediaType`, `PastedImage.base64`, `research.md` R4, R5, R12)
- [x] T016 [US1] `add`와 `edit` 도구에서 `attach`의 `pasted:<n>`을 파일 경로로, `source_text`의 `prompt:<n>`을 보관한 글로 바꾸는 처리와 임시 파일을 성공과 실패에 관계없이 지우는 처리를 `plugin/hooks/tools.ts`에 추가
- [x] T017 [US1] 스킬 문서의 "스킬이 쓰이는 때"와 "던져서 등록" 부분을 `contracts/skill.md`대로 `plugin/skills/tasks/SKILL.md`에 작성
- [x] T018 [US1] `claude plugin test plugin`으로 T011, T012의 테스트가 통과하는지 확인하고 `quickstart.md`의 수동 검증 2, 3을 실행

**Checkpoint**: 저장 폴더를 설정에 직접 넣으면 던져서 등록이 끝까지 동작하는 상태

---

## Phase 4: User Story 2 - 패널에서 보고 처리 (Priority: P2)

**Goal**: 대화 옆 패널에서 목록 조회, 완료 처리와 되돌리기, 순서 변경, 상세 보기

**Independent Test**: 할 일 다섯 개가 있는 저장 폴더에서 패널을 열고 하나를 완료, 하나의 순서를 변경한 뒤 `tooktak list --all`과 비교

### Tests for User Story 2

- [x] T019 [P] [US2] 패널 목록 화면의 테스트를 `plugin/hooks/panel.test.tsx`에 작성 (명령이 돌려준 순서 그대로 표시, 한 줄의 항목, "기한 지남" 표시, 50개 표시와 "더 보기", 빈 목록 안내, `problems` 표시, 연결 상태가 `ready`가 아니면 안내만 표시)
- [x] T020 [P] [US2] 패널 동작의 테스트를 `plugin/hooks/panel.test.tsx`에 작성 (`contracts/panel.md`의 "동작과 명령" 표의 여섯 동작이 표의 명령을 실행, 맨 앞과 맨 뒤 할 일의 버튼 생략, 동작 뒤 목록 다시 읽기, 실패하면 목록을 다시 읽고 `PanelState.error` 표시, 대상과 이웃한 할 일의 순서가 같을 때의 "위로"와 "아래로", 패널의 어떤 동작도 모델을 호출하지 않음)
- [x] T021 [P] [US2] 완료 되돌리기와 주기적 갱신의 테스트를 `plugin/hooks/panel.test.tsx`에 작성 (`UndoEntry.status`와 `UndoEntry.order`로 되돌림, 30초 뒤와 다른 완료 뒤에 치움, 2초마다 다시 읽고 내용이 같으면 상태를 쓰지 않음, 상세 보기 중인 할 일이 없어지면 목록으로 돌아감)

### Implementation for User Story 2

- [x] T022 [US2] 패널을 여는 `/tooktak` 명령을 `plugin/hooks/commands.ts`에 구현하고 `plugin/hooks/register.tsx`에 연결
- [x] T023 [US2] 패널의 목록 화면과 연결 상태 안내를 `plugin/hooks/panel.tsx`에 구현 (`research.md` R6, R13)
- [x] T024 [US2] 완료, 위로, 아래로, 맨 앞으로 버튼의 처리와 완료 되돌리기를 `plugin/hooks/panel.tsx`에 구현 (`research.md` R7, R9)
- [x] T025 [US2] 2초 주기의 목록 다시 읽기를 `plugin/hooks/state.ts`에 구현하고, 도구 호출이 끝나면 바로 다시 읽도록 `plugin/hooks/tools.ts`에 연결
- [x] T026 [US2] 상세 보기 화면(원문 링크, 첨부 파일의 "열기" 버튼, "(파일 없음)" 표시, 원문 텍스트, 대화에서 수정하라는 안내)을 `plugin/hooks/panel.tsx`에 구현 (`research.md` R8)
- [x] T027 [US2] `claude plugin test plugin`으로 T019~T021의 테스트가 통과하는지 확인하고 `quickstart.md`의 수동 검증 4를 실행 (자동 테스트는 통과함, 사용자가 2026-12-06에 설치한 플러그인의 패널에서 버튼을 눌러 확인함)

**Checkpoint**: 던져서 등록한 할 일을 패널에서 보고 처리하는 상태

---

## Phase 5: User Story 4 - 설치와 저장 폴더 연결 (Priority: P2)

**Goal**: 플러그인 하나를 설치하고 저장 폴더를 한 번 지정하면 패널과 대화가 같은 폴더를 다룸

**Independent Test**: 저장 폴더를 지정하지 않은 상태에서 `/tooktak store <새 폴더>`로 지정하고 할 일 하나를 던진 뒤 Claude Code를 다시 실행해 패널에 그 할 일이 나오는지 확인

### Tests for User Story 4

- [x] T028 [P] [US4] `/tooktak store` 명령의 테스트를 `plugin/hooks/commands.test.ts`에 작성 (경로 없이 실행하면 지금 값을 알려 줌, 있는 폴더를 지정하면 `PluginConfig.store`에 저장, 없는 폴더는 묻고 동의해야 만듦, 거절하면 아무것도 만들지 않음, 상대 경로와 `~`를 절대 경로로 바꿈)
- [x] T029 [P] [US4] 연결되지 않은 상태의 테스트를 `plugin/hooks/tools.test.ts`와 `plugin/hooks/panel.test.tsx`에 추가 (`not_set`, `missing`, `no_cli`에서 도구와 패널이 `data-model.md`의 "연결 상태" 표의 안내를 내고 어떤 파일도 만들지 않음, `add` 도구도 저장 폴더를 만들지 않음)

### Implementation for User Story 4

- [x] T030 [US4] `/tooktak store` 명령(값 알려 주기, 지정, 확인을 거친 폴더 생성)을 `plugin/hooks/commands.ts`에 구현 (`research.md` R10)
- [x] T031 [US4] 연결 상태별 안내 문구(원인과 해결 방법)를 `plugin/hooks/cli.ts`에 정리하고 도구의 오류와 패널의 안내가 같은 문구를 쓰게 함
- [x] T032 [P] [US4] 설치(명령줄 도구, 플러그인), 저장 폴더 지정, `bin` 설정, 사용법을 `plugin/README.md`에 작성
- [x] T033 [US4] `claude plugin test plugin`으로 T028, T029의 테스트가 통과하는지 확인하고 `quickstart.md`의 수동 검증 1을 실행 (자동 테스트는 통과함, 사용자가 2026-12-06에 "만들기" 질문과 저장 폴더 지정을 확인함, 재실행 뒤 유지도 사용자가 확인함)
  - 자동 테스트 81개 통과, 실제 세션에서 `/tooktak store`의 값 알려 주기와 거절 경로 확인함
  - 남은 것: 화면에서 "만들기"를 골라 폴더를 만들고 설정에 저장하는 것, 다시 실행한 뒤 값이 유지되는 것 (사용자가 화면에서 확인해야 함)

**Checkpoint**: 처음 설치한 사용자가 안내만 보고 연결을 마치는 상태

---

## Phase 6: User Story 3 - 대화로 할 일 관리 (Priority: P3)

**Goal**: 말로 할 일을 조회, 수정, 완료, 삭제, 복구하고 번호나 제목의 일부로 할 일을 가리킴

**Independent Test**: 할 일 다섯 개가 있는 저장 폴더에서 "이번 주에 뭐 해야 해?"의 답을 `tooktak list --due week`와 비교하고 말로 하나를 완료 처리

### Tests for User Story 3

- [x] T034 [P] [US3] 제목으로 찾기의 단위 테스트를 `crates/tooktak-core/src/query_tests.rs`에 작성 (`data-model.md`의 "코어에 추가하는 것" 표의 `Filter.search`: 제목의 일부와 일치, 대소문자 무시, NFC와 NFD가 같은 결과, 빈 글은 조건 없음, 상태와 마감 기한 조건과 함께 쓰면 모두 만족하는 것만)
- [x] T035 [P] [US3] `list --search`와 `trash --search`의 통합 테스트를 `crates/tooktak-cli/tests/cli.rs`에 작성
- [x] T036 [P] [US3] `show`, `remove`, `restore`, `trash` 도구와 `list`의 `search` 입력의 테스트를 `plugin/hooks/tools.test.ts`에 추가 (`contracts/tools.md`의 표대로 명령 인자로 바꿈, `show`와 `trash`는 읽기 전용, `purge`에 해당하는 도구가 등록되지 않음)

### Implementation for User Story 3

- [x] T037 [US3] `Filter.search`와 고르는 규칙을 `crates/tooktak-core/src/query.rs`에 구현 (`research.md` R11)
- [x] T038 [US3] `list`와 `trash`의 `--search` 옵션을 `crates/tooktak-cli/src/args.rs`, `crates/tooktak-cli/src/main.rs`에 구현하고 `specs/001-task-file-store/contracts/cli.md`의 두 명령 표에 추가
- [x] T039 [US3] `show`, `remove`, `restore`, `trash` 도구와 `list`의 `search` 입력을 `plugin/hooks/tools.ts`에 구현
- [x] T040 [US3] 스킬 문서의 "대화로 관리"와 "스킬이 시키지 않는 것" 부분을 `contracts/skill.md`대로 `plugin/skills/tasks/SKILL.md`에 작성
- [x] T041 [US3] `cargo test --workspace`와 `claude plugin test plugin`으로 T034~T036의 테스트가 통과하는지 확인하고 `quickstart.md`의 수동 검증 5를 실행

**Checkpoint**: 모든 사용자 스토리가 각각 따로 동작하는 상태

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: Edge Case, 정확도, 성능, 문서 확인

- [x] T042 [P] Edge Cases 16개 중 플러그인 테스트가 없는 경우를 찾아 `plugin/hooks/tools.test.ts`와 `plugin/hooks/panel.test.tsx`에 추가 (읽을 수 없는 파일과 중복된 번호의 표시, 없는 첨부 파일, 패널 동작 도중의 바깥 변경)
- [x] T043 [P] 패널에서 한 동작과 같은 명령줄 동작의 결과가 수정 시각을 빼고 같은지 확인하는 절차를 `specs/002-claude-plugin/quickstart.md`에 추가하고 실행 (SC-007)
- [x] T044 [P] 저장소 루트의 `README.md`에 플러그인 소개와 `plugin/README.md`로 가는 링크를 추가하고, 저장 폴더의 점으로 시작하는 폴더(`.tooktak-inbox/`)가 Tooktak의 임시 용도임을 `specs/001-task-file-store/data-model.md`의 "저장 폴더"와 `specs/001-task-file-store/contracts/file-format.md`에 추가
- [x] T045 `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `claude plugin validate plugin`, `claude plugin test plugin`을 실행해 모두 통과하는지 확인하고, `claude plugin validate plugin`의 보고에 네트워크 호출과 모델 호출이 없는지 확인 (FR-021, FR-030)
- [x] T046 마감 날짜가 적힌 표본 20건을 `specs/002-claude-plugin/quickstart.md`의 "검증 기록"에 적고 수동 검증 6을 실행 (SC-002)
- [x] T047 할 일 500개가 있는 저장 폴더로 `quickstart.md`의 수동 검증 7을 실행 (SC-005)
  - 명령 시간(`list` 0.01초)과 자동 테스트로 확인함, 화면에 그려지는 시간은 T027의 화면 확인 때 함께 봄
- [x] T048 `quickstart.md`의 수동 검증 1~7의 결과를 "검증 기록"에 기록
  - 화면이 필요한 항목은 "남은 확인"으로 기록함 (T007, T027, T033)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: 선행 조건 없음
- **Foundational (Phase 2)**: Setup 완료 후 시작, 모든 사용자 스토리의 선행 조건
  - T005의 결과가 T025의 구현 방식을 정함
  - T006의 결과가 T015와 T017의 내용을 정함
- **User Stories (Phase 3~6)**: Foundational 완료 후 시작
- **Polish (Phase 7)**: 구현하기로 한 사용자 스토리가 모두 끝난 뒤 시작

### User Story Dependencies

- **US1 (P1)**: Foundational에만 의존
  - 저장 폴더는 설정에 직접 넣어 검증함
- **US2 (P2)**: Foundational에 의존, 도구 호출 뒤 바로 갱신(T025)은 US1의 `tools.ts`에 의존
- **US4 (P2)**: `/tooktak` 명령 파일(`commands.ts`)을 만드는 US2의 T022에 의존
- **US3 (P3)**: US1의 `tools.ts`와 스킬 문서에 의존

### Within Each User Story

- 테스트를 먼저 쓰고 실패를 확인한 뒤 구현
- 명령 실행(`cli.ts`) → 도구나 화면 → 진입점 연결 → 스킬 문서 → 테스트 통과와 수동 검증 순서

### Parallel Opportunities

- Phase 1: T002, T003
- Phase 2: T005, T006, T007은 서로 다른 것을 확인하므로 병렬
- US1: 테스트 T011과 T012
- US2: 테스트 T019~T021은 같은 파일이므로 차례로 작성, 구현 T022는 T023과 병렬
- US4: 테스트 T028과 T029, 문서 T032
- US3: 테스트 T034~T036, 코어 구현(T037, T038)은 플러그인 구현(T039)과 병렬
- Phase 7: T042, T043, T044
- `plugin/hooks/tools.ts`, `plugin/hooks/panel.tsx`, `plugin/hooks/register.tsx`는 여러 스토리가 함께 고치는 파일이므로 스토리를 동시에 진행하지 않음

---

## Parallel Example: User Story 3

```text
# 테스트를 함께 작성
T034 query_tests.rs 단위 테스트
T035 cli.rs 통합 테스트
T036 tools.test.ts 테스트

# 코어와 플러그인을 함께 구현
T037 query.rs, T038 args.rs와 main.rs
T039 tools.ts
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Phase 1 Setup 완료
2. Phase 2 Foundational 완료
   - 위험 확인 T005~T007의 결과에 따라 계획을 고침
3. Phase 3 User Story 1 완료
4. 멈추고 검증: 저장 폴더를 설정에 직접 넣고 수동 검증 2, 3 실행

### Incremental Delivery

1. Setup + Foundational → 기반 완성
2. User Story 1 → 던져서 등록 (MVP)
3. User Story 2 → 패널에서 보고 처리
4. User Story 4 → 안내를 따라 하는 설치와 연결
5. User Story 3 → 말로 하는 조회, 수정, 삭제, 복구
6. Polish → Edge Case, 정확도, 성능, 문서

## Notes

- 태스크 수: 48개 (Setup 4, Foundational 6, US1 8, US2 9, US4 6, US3 8, Polish 7)
- 요구 사항과 태스크의 대응
  - FR-001~FR-004: T001, T009, T028~T033
  - FR-005~FR-013: T011~T018
  - FR-014~FR-021: T019~T027
  - FR-022~FR-027: T034~T041
  - FR-028~FR-031: T008, T009, T029, T042, T043, T045
- 자동 테스트로 확인하지 않는 성공 기준
  - SC-001, SC-002: Claude의 판단에 달려 있어 수동 검증 2, 3, 6으로 확인
  - SC-008: 수동 검증 1로 확인
