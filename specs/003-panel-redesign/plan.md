# Implementation Plan: 패널 개편 (표 형식, 상태 선택, 끝난 할 일 영역, 드래그 순서 변경)

**Branch**: `003-panel-redesign` | **Date**: 2026-12-06 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/003-panel-redesign/spec.md`

## Summary

- 기능 002의 플러그인에서 패널의 목록 화면만 고침
- 끝나지 않은 할 일을 열이 맞는 표로 그리고 완료 버튼을 상태 선택으로 바꿈
- 끝난 할 일을 `list --all`의 결과에서 걸러 표 아래 영역에 72시간 동안 보여 줌
- 순서는 화면 모듈이 포인터 이벤트로 받은 드래그로 바꿈
  - 드래그가 데스크톱 앱에서 동작하는지는 시험용 패널로 먼저 확인함
  - 동작하지 않으면 드래그를 빼고 기존의 순서 버튼을 유지함
- 코어, 명령줄 도구, 파일 포맷, 대화 도구, 스킬은 고치지 않음
- 기술 결정의 근거는 [research.md](research.md)에 있음

## Technical Context

**Language/Version**: TypeScript (Claude Code의 hooks 모듈과 화면 모듈 실행 환경, Node와 DOM 없음)

**Primary Dependencies**: Claude Code 2.1.335 이상의 mod API (`claude-code` 타입), 외부 패키지 없음

**Storage**: 기능 001의 저장 폴더, 이 기능은 저장되는 데이터를 새로 만들지 않음

**Testing**:

- `claude plugin test plugin` (hooks 모듈과 화면 모듈, 포인터 조작은 테스트 도구의 `ui.pointer`)
- `claude plugin validate plugin` (타입 오류도 이 검사가 보고함)
- `cargo test --workspace` (코어를 고치지 않았는지 확인)

**Target Platform**: macOS의 Claude 데스크톱 앱(Code 탭), 드래그는 데스크톱 앱 기준으로 확인

**Project Type**: 기존 Claude 플러그인의 패널 수정

**Performance Goals**:

- 할 일 500개(끝난 것 450개 포함)에서 패널을 열고 2초 안에 표시 (SC-007)
- 바깥의 변경을 5초 안에 반영 (기능 002의 FR-019)

**Constraints**:

- `crates` 폴더를 고치지 않음 (FR-023)
- 플러그인에 업무 규칙을 두지 않음, 상태 전환과 순서 밀기는 코어가 함
- 패널의 동작은 AI 호출 없이 동작 (FR-022)
- 화면 모듈에 넘기는 값은 100,000자 이내, 보이는 행만 넘김

**Scale/Scope**: 사용자 1명, 저장 폴더 1개, 끝나지 않은 할 일 수십 개, 고치는 파일 5개와 새 파일 3개

**Unknowns**:

- 데스크톱 앱의 패널에서 드래그가 동작하는지 (research.md R1, 화면 확인 필요)
  - 확인하기 전에는 구현을 시작하지 않음
  - 결과에 따라 설계 A(드래그)와 설계 B(버튼 유지) 중 하나로 진행함

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| 원칙 | 확인한 내용 | 결과 |
|---|---|---|
| I. 서버 없는 파일 우선 | 서버와 상주 프로세스가 없음, 끝난 할 일 영역은 파일을 읽어 계산한 화면이고 따로 저장하지 않음 | 통과 |
| II. 사람이 읽을 수 있는 열린 포맷 | 파일 포맷을 바꾸지 않음, 취소한 시각을 적는 항목을 추가하지 않고 수정 시각을 씀 | 통과 |
| III. 하나의 코어, 얇은 플랫폼 계층 | 상태 전환과 순서 밀기를 코어에 맡김, 패널의 모든 동작이 명령줄의 `edit` 한 번과 같음, 코어를 고치지 않음 | 통과 |
| IV. AI는 제안하고 사용자가 결정한다 | 패널의 동작에 AI 호출이 없음, 원문과 첨부 파일을 건드리지 않음 | 통과 |
| V. 프라이버시와 자격 증명 보호 | 자격 증명과 네트워크를 다루지 않음 | 통과 |
| VI. 코어는 테스트 우선, 설계는 단순하게 | 코어 변경 없음, 플러그인도 테스트를 먼저 작성함, 드래그는 확인된 뒤에만 구현함 | 통과 |
| 기술 제약: UI | 패널은 mod의 화면 요소로 그림 (기능 002와 같음) | 통과 |

- 설계 전 확인: 위반 없음
- Phase 1 설계 후 재확인: 위반 없음
  - "72시간"은 패널의 표시 규칙이고 업무 규칙이 아님: 할 일의 데이터를 바꾸지 않고 다른 플랫폼이 다른 기간을 써도 파일이 같음
  - 드래그를 순서 값으로 바꾸는 계산(research.md R2)은 "어느 순서 값을 지정할지"를 고르는 것이고 밀어내는 규칙은 코어에 있음

## Project Structure

### Documentation (this feature)

```text
specs/003-panel-redesign/
├── plan.md              # 이 문서
├── research.md          # 기술 결정 10개와 시험용 패널
├── data-model.md        # 패널 상태, 표의 행, 화면 모듈과 주고받는 값
├── quickstart.md        # 검증 절차
├── contracts/
│   └── panel.md         # 목록 화면의 계약
├── checklists/
│   └── requirements.md  # 스펙 품질 점검표
└── tasks.md             # /speckit-tasks가 만들 문서
```

### Source Code (repository root)

```text
plugin/
├── hooks/
│   ├── register.tsx     # 고침: ui.message 훅 추가
│   ├── state.ts         # 고침: list --all, 끝난 할 일 나누기, setStatus, move, 되돌리기 제거
│   ├── panel.tsx        # 고침: 표, 상태 선택, 끝난 할 일 영역, 화면별 분기
│   ├── table.tsx        # 새 파일(설계 A): 표를 그리고 드래그를 처리하는 화면 모듈
│   ├── finished.ts      # 새 파일: 끝난 시각 계산, 72시간 거르기, 정렬 (순수 함수)
│   ├── panel.test.tsx   # 고침: 표, 상태 선택, 끝난 할 일 영역의 테스트
│   ├── table.test.tsx   # 새 파일(설계 A): 드래그의 테스트
│   └── finished.test.ts # 새 파일: 72시간 경계의 테스트
├── types/
│   └── index.d.ts       # 고침: PanelState, FinishedTask, TableRow, TableMessage
└── README.md            # 고침: 패널 절
```

- 설계 B이면 `table.tsx`와 `table.test.tsx`를 만들지 않고 `panel.tsx`가 표를 직접 그림
- `crates/`와 `plugin/skills/`, `plugin/hooks/tools.ts`, `plugin/hooks/pasted.ts`, `plugin/hooks/commands.ts`는 고치지 않음

**Structure Decision**: 기능 002의 플러그인 구조를 그대로 쓰고 패널에 관련된 파일만 고침. 화면 모듈과 순수 함수를 따로 두어 드래그와 72시간 계산을 화면 없이 테스트함.

## 진행 순서

1. 위험 확인: 사용자가 시험용 패널(`/drag-spike`)로 드래그를 확인하고 결과를 research.md에 기록
2. 설계 확정: 결과에 따라 설계 A 또는 B를 고르고 B이면 spec.md에서 FR-014~FR-018을 뺌
3. User Story 1: 표와 상태 선택
4. User Story 2: 끝난 할 일 영역, 되돌리기 안내 제거
5. User Story 3: 드래그(설계 A) 또는 버튼 유지 확인(설계 B)
6. 마무리: README, 검증 기록, 시험용 패널 삭제

- 3번과 4번은 드래그의 결과와 무관한 부분(상태 변경, `list --all`, 끝난 할 일 계산)부터 테스트를 먼저 작성함

## Complexity Tracking

- 원칙 위반이 없으므로 기록할 항목 없음
