# Implementation Plan: Claude 플러그인 (패널, 던져서 등록, 대화 중 할 일 관리)

**Branch**: `002-claude-plugin` | **Date**: 2026-12-06 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/002-claude-plugin/spec.md`

## Summary

- Claude 앱에서 할 일을 던지고, 보고, 처리하는 플러그인 하나
- 플러그인은 hooks 모듈(패널, 도구, 슬래시 명령, 이미지 보관)과 스킬 문서로 이루어짐
- 플러그인의 모든 동작은 기능 001의 `tooktak` 명령을 `--json`으로 실행해 코어를 호출함
- 던진 내용을 할 일로 정리하는 판단은 대화 중인 Claude가 스킬 문서의 규칙에 따라 함
- 코어에는 제목으로 찾는 조건(`--search`) 하나만 추가함
- 기술 결정의 근거는 [research.md](research.md)에 있음

## Technical Context

**Language/Version**:

- 플러그인: TypeScript (Claude Code의 hooks 모듈 실행 환경, Node와 DOM 없음)
- 코어와 명령줄 추가분: Rust 1.100 (edition 2024)

**Primary Dependencies**:

- 플러그인: Claude Code 2.1.335 이상의 mod API (`claude-code` 타입), 외부 패키지 없음
- 코어와 명령줄: 기능 001과 같음, 새 크레이트 없음

**Storage**: 기능 001의 저장 폴더, 플러그인 설정(`store`, `bin`)은 Claude 앱의 플러그인 설정

**Testing**:

- `cargo test` (코어와 명령줄 추가분)
- `claude plugin test plugin/` (hooks 모듈)
- `claude plugin validate plugin/` (타입 오류도 이 검사가 경고로 보고함)

**Target Platform**: macOS의 Claude 데스크톱 앱(Code 탭)과 터미널의 Claude Code

**Project Type**: Claude 플러그인 + 기존 라이브러리와 CLI의 작은 확장

**Performance Goals**:

- 할 일 500개에서 패널을 열고 2초 안에 목록 표시 (SC-005)
- 바깥의 변경을 5초 안에 반영 (SC-006)

**Constraints**:

- 플러그인에 업무 규칙을 두지 않음
- 저장 폴더 밖에 할 일 데이터를 두지 않음
- 패널의 동작은 AI 호출 없이 동작
- 네트워크 호출 없음

**Scale/Scope**: 사용자 1명, 저장 폴더 1개, 할 일 수백 개, 도구 7개, 패널 화면 2개(목록, 상세)

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| 원칙 | 확인한 내용 | 결과 |
|---|---|---|
| I. 서버 없는 파일 우선 | 서버와 상주 프로세스가 없고 저장 폴더의 파일이 유일한 원본, 패널 상태는 파일을 읽은 결과의 사본 | 통과 |
| II. 사람이 읽을 수 있는 열린 포맷 | 파일 포맷을 바꾸지 않음, 플러그인은 포맷을 직접 다루지 않음 | 통과 |
| III. 하나의 코어, 얇은 플랫폼 계층 | 플러그인은 명령을 실행하고 결과를 보여 주기만 함, 제목으로 찾는 규칙은 코어에 추가, 패널과 도구의 모든 동작이 명령줄로도 가능 | 통과 |
| IV. AI는 제안하고 사용자가 결정한다 | 원문을 바이트 그대로 보관, 등록한 값은 말이나 명령줄로 수정, 정리하지 못하면 "미분류", 패널과 명령줄은 AI 없이 동작, 코어에 AI 관련 코드 없음 | 통과 |
| V. 프라이버시와 자격 증명 보호 | API 키와 토큰을 다루지 않음, 네트워크 전송 없음, 붙여 넣은 이미지는 등록할 때만 저장 폴더에 씀 | 통과 |
| VI. 코어는 테스트 우선, 설계는 단순하게 | 코어 추가분은 테스트를 먼저 작성, MCP 서버와 파일 감시와 실행 파일 동봉을 만들지 않음 | 통과 |
| 기술 제약: UI | 패널은 Svelte가 아니라 mod의 화면 요소로 그림, 원칙 문서의 "Claude 연동: 패널(mod)"에 해당하며 Svelte는 앱 UI에 대한 제약 | 통과 |
| 기술 제약: 플랫폼 순서 | 코어에 플러그인 전용 코드를 넣지 않으므로 뒤 순서의 플랫폼에 영향 없음 | 통과 |

- 설계 전 확인: 위반 없음
- Phase 1 설계 후 재확인: 위반 없음
  - "바로 등록"(FR-012)과 원칙 IV의 관계: 사용자가 2026-12-06에 확정한 방식이고, 등록한 값의 수정과 삭제 후 복구가 항상 가능하므로 "사용자가 결정한다"에 어긋나지 않음
  - 원칙 문서의 "파일 접근 도구"는 hooks 모듈이 등록하는 도구 7개로 제공함

## Project Structure

### Documentation (this feature)

```text
specs/002-claude-plugin/
├── plan.md              # 이 문서
├── research.md          # 기술 결정 15개
├── data-model.md        # 설정, 패널 상태, 코어 추가분
├── quickstart.md        # 검증 절차
├── contracts/
│   ├── tools.md         # Claude가 쓰는 도구 7개
│   ├── panel.md         # 패널의 화면, 동작, 슬래시 명령
│   └── skill.md         # 스킬의 행동 규칙
├── checklists/
│   └── requirements.md  # 스펙 품질 점검표
└── tasks.md             # /speckit-tasks가 만들 문서
```

### Source Code (repository root)

```text
plugin/
├── .claude-plugin/
│   └── plugin.json          # 이름, 버전, userConfig(store, bin), 타입 계약 경로
├── hooks/
│   ├── hooks.json           # 모듈 경로
│   ├── register.tsx         # 진입점: 훅 등록
│   ├── cli.ts               # tooktak 실행, JSON 해석, 연결 상태 판단
│   ├── tools.ts             # 도구 7개의 규격과 tool.run 처리
│   ├── pasted.ts            # 보낸 글과 붙여 넣은 이미지 보관, 오늘 날짜를 context에 추가
│   ├── state.ts             # $.state 참조와 목록 다시 읽기
│   ├── panel.tsx            # 패널 그리기와 버튼 처리
│   ├── commands.ts          # /tooktak 명령
│   ├── cli.test.ts
│   ├── tools.test.ts
│   ├── pasted.test.ts
│   ├── panel.test.tsx
│   └── commands.test.ts
├── types/
│   └── index.d.ts           # $.state 타입 계약
├── skills/
│   └── tooktak/
│       └── SKILL.md         # contracts/skill.md의 규칙을 담은 스킬 문서
└── README.md                # 설치, 저장 폴더 지정, 사용법

crates/
├── tooktak-core/src/
│   ├── query.rs             # Filter.search 추가
│   └── query_tests.rs
└── tooktak-cli/
    ├── src/args.rs          # list와 trash에 --search 추가
    ├── src/main.rs
    └── tests/cli.rs
```

**Structure Decision**:

- 플러그인은 저장소 루트의 `plugin/`에 두고 Cargo 워크스페이스에 넣지 않음
- hooks 모듈은 역할별 파일로 나누고 `register.tsx`가 모두 등록함
- 플러그인에서 명령을 실행하는 코드는 `cli.ts` 한 곳에만 둠
- 코어의 변경은 `query` 모듈의 조건 하나와 명령줄 옵션 하나

## 구현 순서의 원칙

- 위험 확인을 가장 먼저 함 ([research.md](research.md) R15)
  - 훅에서 `tooktak`을 실행할 때 권한 확인이 뜨는지
  - 붙여 넣은 이미지의 바이트를 훅에서 읽는 것이 되는지
- 그다음은 스펙의 우선순위 순서
  - 저장 폴더 연결의 최소 구현(설정값 읽기, 연결 상태) → User Story 1 → User Story 2 → User Story 4의 나머지 → User Story 3

## 수동 검증 절차

- 자동 테스트로 확인하기 어려운 부분은 [quickstart.md](quickstart.md)의 수동 검증으로 확인함
  - Claude가 던진 내용을 정리하는 정확도 (SC-002)
  - 실제 앱에서 패널의 표시와 동작 (SC-004, SC-005, SC-006)
  - 처음 설치하는 과정 (SC-008)

## Complexity Tracking

- 원칙 위반이 없어 기록할 항목 없음
