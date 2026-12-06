# Implementation Plan: Google Drive 동기화

**Branch**: `004-drive-sync` | **Date**: 2026-12-07 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/004-drive-sync/spec.md`

## Summary

- Mac과 휴대폰이 각자의 저장 폴더를 두고 Drive API로 Google Drive의 Tooktak 폴더와 맞춤
- 구현을 두 층으로 나눔
  - 정리 규칙과 동기화 계획: `tooktak-core`에 테스트 우선으로 구현함, 네트워크 없이 검증함
  - Google Drive와 주고받는 코드: 새 크레이트 `tooktak-drive`에 둠 (OAuth, Drive API, 키체인, 기기별 동기화 기록)
- 정리는 저장 폴더를 불러올 때마다 실행함: 고유 식별자 채우기 → 사본 합치기 → 삭제와 수정의 엇갈림 → 번호 다시 주기
- 동기화 계층은 파일의 내용을 해석하지 않음
  - 양쪽이 바뀐 파일은 Drive의 내용을 옆에 받기만 하고 합치는 일은 정리에 맡김
- 실제 계정으로 확인해야 하는 다섯 가지를 구현의 첫 작업으로 둠 ([research.md](./research.md)의 "시험용 스크립트")
  - 결과가 R1의 가정과 다르면 구현을 멈추고 사용자와 스펙을 다시 정함

## Technical Context

**Language/Version**: Rust 1.100 (edition 2024, `unsafe_code = "forbid"`), 플러그인은 TypeScript

**Primary Dependencies**

- `tooktak-core`: 기존 의존성 + `uuid` 1.29 (v4, v5), `sha2` 0.11
- `tooktak-drive` (새 크레이트): `tooktak-core`, `ureq` 3.6, `keyring` 4.2, `serde_json`, `base64` 0.23, `getrandom` 0.4
- `tooktak-cli`: 기존 의존성 + `tooktak-drive`
- 비동기 런타임을 쓰지 않음

**Storage**

- 저장 폴더의 파일 (원본): `tasks/`, `attachments/`, `trash/`, 새로 `conflicts/`
- Google Drive의 Tooktak 폴더 (저장 폴더와 같은 구조)
- 기기별 동기화 기록: `~/Library/Application Support/tooktak/sync/*.json` (지워도 할 일을 잃지 않음)
- macOS 키체인: OAuth 클라이언트 값과 refresh token

**Testing**

- `cargo test --workspace`
  - 코어: 단계별 단위 테스트, 두 저장 폴더가 같은 결과로 수렴하는지 보는 통합 테스트, 중단 테스트, 성능 테스트
  - 동기화 계획: 순수 함수의 표 기반 테스트
  - `tooktak-drive`: 메모리 안의 가짜 Drive로 하는 통합 테스트 (네트워크와 키체인 없이)
  - CLI: 새 명령의 출력과 종료 코드
- 플러그인: `claude plugin test`와 `claude plugin validate`
- 실제 계정: [quickstart.md](./quickstart.md)의 3부 (사용자가 Google Cloud를 설정한 뒤)

**Target Platform**: macOS (Apple Silicon), 코어는 iOS와 Android에서도 빌드되는 코드로 유지함

**Project Type**: Rust 워크스페이스(라이브러리 둘 + CLI)와 Claude 플러그인

**Performance Goals**

- 할 일 1,000개에서 정리를 포함한 목록 조회가 기능 001의 기준을 넘지 않음 (SC-007)
- 바뀐 것이 없는 할 일 1,000개의 동기화가 10초 안에 끝남 (SC-012)

**Constraints**

- 네트워크가 없어도 모든 기존 명령이 동작함 (FR-027)
- 정리의 결과가 기기와 실행 시각에 따라 달라지지 않음 (FR-032)
- 요청하는 권한은 `drive.file` 하나, 토큰과 클라이언트 값은 키체인에만 둠 (FR-043, FR-044)
- 포맷 버전 1을 유지함: 기능 001의 프로그램이 새 파일을 읽고 고쳐도 새 키가 남음

**Scale/Scope**: 사용자 한 명, 기기 두세 대, 할 일 수천 개와 첨부 파일

### Unknowns

- 계획 단계에서 문서로 확정하지 못한 것: [research.md](./research.md)의 시험 1~5
  - 시험 1, 2: `drive.file` 권한으로 다른 로그인과 다른 클라이언트가 올린 파일을 보는지
  - 시험 3: 목록이 돌려주는 내용 해시의 종류 (SHA-256이 없으면 MD5를 쓰고 `md-5` 크레이트를 더함)
  - 시험 4: 한 폴더에 이름이 같은 파일이 생기는지
  - 시험 5: 프로덕션 상태에서 로그인이 8일 넘게 유지되는지
- 다섯 가지 모두 결과에 따른 설계를 research.md에 적어 둠: NEEDS CLARIFICATION으로 남은 항목은 없음

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| 원칙 | 확인한 내용 | 결과 |
|---|---|---|
| I. 서버 없는 파일 우선 | 서버와 상주 프로세스가 없음, 저장 폴더의 파일이 원본임, 기기별 동기화 기록은 지워도 할 일을 잃지 않음 | 통과 |
| II. 사람이 읽을 수 있는 열린 포맷 | 더하는 키 셋이 모두 읽을 수 있는 값임, 충돌 보관함의 사본도 같은 Markdown 파일임, 포맷 버전을 유지함 | 통과 |
| III. 하나의 코어, 얇은 플랫폼 계층 | 정리와 동기화 계획이 코어에 있음, `tooktak-drive`와 모바일 앱은 전송만 맡음, 플러그인은 명령줄을 부름 | 통과 |
| IV. AI는 제안하고 사용자가 결정한다 | 정리와 동기화에 AI 호출이 없음, 쓰지 않은 사본을 보관하고 사용자가 되살리거나 지움 | 통과 |
| V. 프라이버시와 자격 증명 보호 | `drive.file` 권한만 요청함, 토큰과 클라이언트 값을 키체인에만 둠, 명령의 인자와 출력으로 다루지 않음 | 통과 |
| VI. 코어는 테스트 우선, 설계는 단순하게 | 코어의 규칙마다 테스트를 먼저 작성함, 변경 목록 API와 3방향 병합을 쓰지 않음 | 통과 |
| 기술 제약: 저장 공간 | 모든 기기가 자기 저장 폴더를 두고 Drive API로 올리고 받음 (원칙 문서 1.1.0) | 통과 |

- 설계 전 확인: 위반 없음
- Phase 1 설계 후 재확인: 위반 없음
  - 크레이트를 하나 더 만드는 이유: 코어에 네트워크와 키체인 의존성이 들어가면 모바일 빌드에 딸려 감 (원칙 III)
  - `tooktak-drive`의 `Remote` 트레이트: 구현이 Drive 하나뿐이지만 가짜 Drive로 테스트하려면 필요함
    - 스펙에 없는 다른 저장소를 위한 추상화가 아님: 메서드는 목록, 받기, 올리기, 휴지통으로 옮기기, 폴더 만들기 다섯 가지뿐임
  - "5분마다 동기화"는 플러그인의 실행 주기이고 업무 규칙이 아님: 주기가 달라도 파일의 결과가 같음

## Project Structure

### Documentation (this feature)

```text
specs/004-drive-sync/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── file-format.md        # 파일 포맷에 더하는 키와 폴더
│   ├── cli.md                # 새 명령과 기존 명령의 변화
│   └── mobile-protocol.md    # 다른 기기의 프로그램이 따르는 규약
├── checklists/requirements.md
├── spike/                    # 시험용 스크립트 (첫 태스크에서 만들고 구현을 마치면 지움)
└── tasks.md                  # /speckit-tasks가 만듦
```

### Source Code (repository root)

```text
crates/
├── tooktak-core/
│   ├── src/
│   │   ├── model.rs          # uid, prev_ids, trashed
│   │   ├── format.rs         # 새 키를 읽고 씀
│   │   ├── uid.rs            # 새로 만듦: 무작위 값과 내용에서 계산한 값
│   │   ├── reconcile.rs      # 새로 만듦: 정리의 네 단계와 정리 결과
│   │   ├── conflicts.rs      # 새로 만듦: 충돌 보관함의 조회, 되살리기, 지우기
│   │   ├── syncplan.rs       # 새로 만듦: 양쪽의 목록과 기록에서 동작의 목록을 계산
│   │   ├── store.rs          # 불러올 때 정리를 실행, 이전 번호의 안내
│   │   ├── query.rs          # 목록의 차례: order → created → uid
│   │   ├── trash.rs          # trashed를 쓰고 지움, 영구 삭제 때 충돌 보관함도 지움
│   │   ├── attach.rs         # 새 할 일의 첨부 폴더 이름
│   │   └── *_tests.rs
│   └── tests/
│       ├── converge.rs       # 새로 만듦: 두 저장 폴더가 같은 결과로 수렴
│       ├── crash.rs          # 정리 도중의 중단
│       └── perf.rs           # 정리를 포함한 조회
├── tooktak-drive/            # 새 크레이트
│   ├── src/
│   │   ├── lib.rs
│   │   ├── remote.rs         # Remote 트레이트
│   │   ├── drive.rs          # Drive API 호출
│   │   ├── oauth.rs          # 로컬 주소로 돌아오는 인증 코드 방식과 PKCE
│   │   ├── secrets.rs        # 키체인
│   │   ├── record.rs         # 기기별 동기화 기록
│   │   └── sync.rs           # 목록 수집 → 코어의 계획 → 실행 → 정리 → 다시 올리기
│   └── tests/
│       └── sync.rs           # 가짜 Drive로 하는 통합 테스트
└── tooktak-cli/
    ├── src/
    │   ├── args.rs           # conflicts, sync 명령
    │   ├── main.rs
    │   └── output.rs         # reconciled, sync, also
    └── tests/cli.rs

plugin/
├── hooks/
│   ├── cli.ts                # reconciled와 sync를 읽음
│   ├── register.tsx          # 세션 시작과 5분마다 sync 실행
│   ├── panel.tsx             # 충돌 보관함의 수와 동기화 오류 한 줄
│   ├── tools.ts              # list 결과에 reconciled와 sync를 넣음
│   └── *.test.ts(x)
├── skills/tasks/SKILL.md     # 바뀐 번호와 보관한 사본을 알리는 규칙
└── README.md                 # 연결 방법, Google Cloud 설정
```

**Structure Decision**: 기존 워크스페이스에 `tooktak-drive` 크레이트 하나를 더함. 업무 규칙은 `tooktak-core`, 전송은 `tooktak-drive`, 명령은 `tooktak-cli`에 둠. 플러그인은 지금처럼 명령줄을 부르기만 함

## 진행 순서

1. 시험용 스크립트를 작성하고 사용자가 Google Cloud를 설정한 뒤 시험 1~4를 실행함
   - 시험 1이 실패하면 멈추고 사용자에게 알림
   - 사용자의 설정을 기다리는 동안 2~4단계를 진행함: 이 단계들은 Google 계정이 필요 없음
2. 코어의 기반: `uid`, 새 키, 목록의 차례, 첨부 폴더 이름 (테스트 먼저)
3. User Story 1과 2: 번호 다시 주기, 사본 합치기, 충돌 보관함과 그 명령 (P1)
   - quickstart.md의 1-1, 1-2로 확인함: 여기까지가 Google 계정 없이 쓸 수 있는 최소 범위
4. User Story 3: 삭제와 수정의 엇갈림, `trashed`, 첨부 파일의 상태 (P2)
5. 동기화 계획(코어)과 `tooktak-drive`: 가짜 Drive로 하는 테스트 먼저
6. User Story 5: `sync connect`, `sync`, `sync disconnect`와 실제 계정 검증 (P2)
7. User Story 4: `sync status`, `list`의 동기화 요약 (P3)
8. 플러그인: 자동 동기화, 패널의 한 줄, 스킬의 안내
9. 마무리: README, 모바일 규약의 점검, 검증 기록, 시험용 스크립트 삭제, 시험 5(8일 뒤)의 결과 기록

## Complexity Tracking

- 원칙 위반이 없어서 적을 항목이 없음
