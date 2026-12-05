# Implementation Plan: 할 일 파일 저장소 (코어 데이터 모델과 파일 포맷)

**Branch**: `001-task-file-store` | **Date**: 2026-12-05 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/001-task-file-store/spec.md`

## Summary

- 할 일을 파일 하나로 저장하고 명령줄에서 등록, 조회, 수정, 삭제하는 기반 기능
- Rust 코어 크레이트(`tooktak-core`)가 데이터 모델, 파일 포맷, 저장 폴더 처리를 맡음
- CLI 크레이트(`tooktak-cli`)는 인자 해석과 출력만 맡음
- 할 일 파일은 YAML 프론트매터가 있는 Markdown
- 기술 결정의 근거는 [research.md](research.md)에 있음

## Technical Context

**Language/Version**: Rust 1.100 (edition 2024)

**Primary Dependencies**:

- 코어: `serde_yaml_ng`, `chrono`, `thiserror`, `tempfile`, `unicode-normalization`
- CLI: `clap`(derive, env), `serde_json`, `chrono`

**Storage**: 사용자가 지정한 저장 폴더의 파일 (Markdown, 첨부 파일), 데이터베이스 없음

**Testing**: `cargo test`, CLI 통합 테스트는 표준 라이브러리의 `Command`와 `tempfile`

**Target Platform**: macOS (Apple Silicon), 코어는 이후 Android와 iOS에서도 빌드할 대상

**Project Type**: 라이브러리 + CLI

**Performance Goals**: 할 일 1,000개에서 기본 목록 조회 1초 이내 (SC-002)

**Constraints**:

- 네트워크 없이 동작
- 저장 폴더 밖에 할 일 데이터를 두지 않음
- 저장 도중 강제 종료에도 파일이 손상되지 않음 (SC-007)

**Scale/Scope**: 사용자 1명, 할 일 수천 개, 첨부 파일은 개당 수 MB

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| 원칙 | 확인한 내용 | 결과 |
|---|---|---|
| I. 서버 없는 파일 우선 | 서버와 데이터베이스가 없고 저장 폴더의 파일이 유일한 원본 | 통과 |
| II. 사람이 읽을 수 있는 열린 포맷 | 할 일 하나가 YAML 프론트매터 Markdown 파일 하나, 첨부 파일은 상대 경로, 포맷 버전 기록, 모르는 키 보존 | 통과 |
| III. 하나의 코어, 얇은 플랫폼 계층 | 업무 규칙은 `tooktak-core`에만 있고 CLI는 호출과 출력만 맡음, 모든 기능을 CLI로 실행 가능 | 통과 |
| IV. AI는 제안하고 사용자가 결정한다 | 이 기능에 AI 호출은 없음, 원문 보존과 "미분류" 상태를 미리 지원 | 통과 |
| V. 프라이버시와 자격 증명 보호 | 자격 증명을 다루지 않고 네트워크 전송이 없음 | 통과 |
| VI. 코어는 테스트 우선, 설계는 단순하게 | 태스크에서 테스트를 구현보다 먼저 배치, 저장소 추상화와 설정 파일과 잠금 파일을 만들지 않음 | 통과 |
| 기술 제약: 플랫폼 순서 | 코어가 파일 시스템을 직접 쓰지만 입출력을 `store` 모듈에 한정함 ([research.md](research.md) R12) | 통과 |

- 설계 전 확인: 위반 없음
- Phase 1 설계 후 재확인: 위반 없음
  - 원문 텍스트를 별도 파일로 둔 결정(R4)은 "할 일 하나는 파일 하나"와 충돌하지 않음
  - 원문 텍스트는 첨부 파일과 같은 방식으로 상대 경로로 참조함

## Project Structure

### Documentation (this feature)

```text
specs/001-task-file-store/
├── plan.md              # 이 문서
├── research.md          # 기술 결정 12개
├── data-model.md        # 자료 구조, 상태와 순서의 규칙, 오류 종류
├── quickstart.md        # 검증 절차
├── contracts/
│   ├── file-format.md   # 할 일 파일 포맷 버전 1
│   └── cli.md           # 명령, 출력, 종료 코드
├── checklists/
│   └── requirements.md  # 스펙 품질 점검표
└── tasks.md             # /speckit-tasks가 만들 문서
```

### Source Code (repository root)

```text
Cargo.toml                       # 워크스페이스
crates/
├── tooktak-core/
│   ├── Cargo.toml
│   ├── src/
│   │   ├── lib.rs               # 공개 API
│   │   ├── model.rs             # Task, Status, Due
│   │   ├── validate.rs          # 제목, 순서, 상태, 마감일 검증
│   │   ├── format.rs            # 프론트매터와 본문의 파싱, 직렬화
│   │   ├── order.rs             # 맨 뒤 계산, 순서 밀기
│   │   ├── slug.rs              # 파일 이름 만들기, NFC 정규화
│   │   ├── store.rs             # 저장 폴더 읽기, 안전한 쓰기, 번호 부여
│   │   ├── attach.rs            # 첨부 파일과 원문 텍스트 파일
│   │   ├── trash.rs             # 삭제, 복구, 영구 삭제
│   │   ├── query.rs             # 거르기와 정렬
│   │   └── error.rs             # 오류 종류, 문제 종류
│   └── tests/
│       ├── roundtrip.rs         # 읽고 다시 저장해도 같은지 검증
│       ├── external_edit.rs     # 직접 수정한 파일, 깨진 파일
│       ├── crash.rs             # 강제 종료 테스트 (#[ignore])
│       └── perf.rs              # 1,000개 성능 테스트 (#[ignore])
└── tooktak-cli/
    ├── Cargo.toml
    ├── src/
    │   ├── main.rs              # 진입점, 종료 코드
    │   ├── args.rs              # clap 정의, 입력 형식 해석
    │   └── output.rs            # 사람이 읽는 출력, JSON 출력
    └── tests/
        └── cli.rs               # 수락 시나리오별 통합 테스트
```

**Structure Decision**:

- Cargo 워크스페이스에 `crates/tooktak-core`와 `crates/tooktak-cli` 두 크레이트를 둠
- 입출력이 없는 모듈: `model`, `validate`, `format`, `order`, `slug`, `query`
- 파일 시스템을 쓰는 모듈: `store`, `attach`, `trash`
- 이후 기능의 MCP 서버와 Tauri 앱은 `crates/` 아래에 크레이트를 추가해 `tooktak-core`에 의존함

## 수동 검증 절차

- 자동 테스트로 확인하기 어려운 부분은 [quickstart.md](quickstart.md)의 수동 검증으로 확인함
  - 텍스트 편집기로 직접 수정한 파일의 처리
  - 사람이 읽는 출력의 가독성 (SC-006)

## 구현 전에 필요한 준비

- Rust 도구 설치: Homebrew의 rustup으로 1.100.1을 설치함 (2026-12-05)
- 크레이트 버전 확인: crates.io에서 최신 버전을 확인함 (`serde_yaml_ng` 0.10.0)

## Complexity Tracking

- 원칙 위반이 없어 기록할 항목 없음
