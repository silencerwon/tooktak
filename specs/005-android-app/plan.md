# Implementation Plan: 안드로이드 앱

**Branch**: `005-android-app` | **Date**: 2026-12-08 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/005-android-app/spec.md`

## Summary

- 휴대폰의 앱이 기기 안에 저장 폴더를 두고 Mac과 같은 Rust 코드로 정리하고 동기화함
- 구현을 세 층으로 나눔
  - 규칙: `tooktak-core`에 날짜 표현의 계산(`dates`)과 폼 채우기의 지시문과 응답 읽기(`extract`)를 테스트 우선으로 더함
  - 연결: 새 크레이트 `tooktak-mobile`이 화면이 쓰는 동작만 묶어 UniFFI로 Kotlin에 내보냄
  - 화면: 새 Gradle 프로젝트 `android/`의 Kotlin과 Jetpack Compose
- Kotlin이 맡는 것은 화면, Google 로그인, 동기화를 시작하는 때, 기기 안의 모델 실행뿐임
- 로그인은 Google Play 서비스의 인가 API로 접근 토큰을 받는 방식: 앱이 토큰을 보관하지 않음
- 폼 채우기는 모델이 제목, 상세, 날짜 표현을 찾고 코어가 날짜 표현을 날짜로 바꿈
- 실제 계정과 기기로 확인해야 하는 세 가지를 구현의 첫 작업으로 둠 ([research.md](./research.md)의 "시험")
  - 시험 1의 결과가 다르면 구현을 멈추고 연결 방식을 사용자와 다시 정함
- 원칙 문서의 기술 제약을 먼저 개정함: Android의 UI를 Kotlin과 Jetpack Compose로 정함 (1.2.0)

## Technical Context

**Language/Version**: Rust 1.100 (edition 2024), Kotlin 2.5, Java 17 바이트코드

**Primary Dependencies**

- `tooktak-core`: 기존 의존성, 새 의존성 없음
- `tooktak-drive`: `keyring`, `base64`, `getrandom`을 뺌 (키체인과 브라우저 로그인을 `tooktak-cli`로 옮김, research.md의 R11)
- `tooktak-cli`: 기존 의존성 + `keyring` 4.2, `base64` 0.23, `getrandom` 0.4, `sha2`, `ureq`
- `tooktak-mobile` (새 크레이트): `tooktak-core`, `tooktak-drive`, `uniffi` 0.33, `thiserror`
- 빌드 도구: `cargo-ndk` 4.1, Android NDK, Gradle 9.9, Android Gradle Plugin 9.5
- 앱: Compose BOM 2026.12.00 (Material 3), `navigation-compose` 2.10, `lifecycle-viewmodel-compose` 2.11, `activity-compose` 1.13, `play-services-auth` 22.0, `genai-prompt` 1.0.0-beta5, Coil 3.6, JNA 5.19

**Storage**

- 기기의 저장 폴더 (원본): 앱 전용 내부 저장소의 `files/store/`
- 기기별 동기화 기록: `files/state/` (지워도 할 일을 잃지 않음)
- 공유로 받은 사진의 임시 사본: `cache/shared/`
- 로그인 정보: 앱이 보관하지 않음 (Google Play 서비스가 맡음)
- 앱의 설정 값: 없음 (연결 여부는 동기화 기록으로 판단함, research.md의 R13)

**Testing**

- `cargo test --workspace`
  - `dates`와 `extract`: 표 기반 단위 테스트 (SC-010, SC-011의 글 20건씩)
  - `tooktak-mobile`: 임시 저장 폴더와 `DirRemote`로 하는 통합 테스트
  - `tooktak-drive`와 `tooktak-cli`: 코드를 옮긴 뒤 기존 테스트가 그대로 통과하는지 확인
  - `cargo ndk -t arm64-v8a check -p tooktak-mobile`: 안드로이드 대상에서 빌드되는지 확인
- `./gradlew test`: 동기화 실행기와 폼 상태의 JVM 단위 테스트
- 수동 검증: [quickstart.md](./quickstart.md)의 3부 (실제 기기와 계정)

**Target Platform**: Android 8.0(API 26) 이상, arm64, 검증은 SM-S948N(Android 17)

**Project Type**: Rust 워크스페이스에 크레이트 하나를 더하고 안드로이드 앱 프로젝트를 새로 둠

**Performance Goals**

- 앱을 열면 기기의 목록이 1초 안에 보임 (SC-001)
- 할 일 100개에서 바뀐 것이 없는 동기화가 5초 안에 끝남 (SC-002)
- 공유한 뒤 1초 안에 폼이 열리고 5초 안에 채우기가 끝남 (SC-008)

**Constraints**

- 네트워크가 없어도 조회, 등록, 수정, 완료, 삭제, 복구가 됨 (FR-004)
- 요청하는 권한은 `drive.file` 하나 (FR-006)
- 공유한 글과 사진을 기기 밖으로 보내지 않음 (FR-039): 폼 채우기 경로에 네트워크 호출이 없음
- 업무 규칙을 Kotlin에 다시 구현하지 않음 (FR-003)
- 앱이 화면에 없을 때 새 동기화를 시작하지 않음 (FR-018)

**Scale/Scope**: 사용자 한 명, 휴대폰 한 대, 할 일 수백 개, 화면 다섯 개와 등록 폼

### Unknowns

- 계획 단계에서 문서로 확정하지 못한 것: [research.md](./research.md)의 시험 1~3
  - 시험 1: 안드로이드용 클라이언트의 토큰으로 Mac이 올린 파일을 읽는지
  - 시험 2: 접근 토큰을 화면 없이 다시 받는지와 "테스트" 상태에서 다시 허용을 요구하는 주기
  - 시험 3: 사진에서 제목과 날짜 표현을 찾는 품질과 시간
- 세 가지 모두 결과에 따른 처리를 research.md에 적어 둠: NEEDS CLARIFICATION으로 남은 항목은 없음

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| 원칙 | 확인한 내용 | 결과 |
|---|---|---|
| I. 서버 없는 파일 우선 | 서버가 없음, 기기의 저장 폴더가 원본임, 네트워크 없이 조회와 수정이 됨 | 통과 |
| II. 사람이 읽을 수 있는 열린 포맷 | 파일 포맷을 바꾸지 않음, 앱이 코어로만 파일을 씀 | 통과 |
| III. 하나의 코어, 얇은 플랫폼 계층 | 날짜 계산과 지시문·응답 처리를 코어에 둠, `tooktak-mobile`은 변환만 함, Kotlin은 화면과 플랫폼 API만 다룸 | 통과 |
| IV. AI는 제안하고 사용자가 결정한다 | 원문을 보존함, 사용자가 저장하기 전에는 등록하지 않음, 모델 실행을 인터페이스 하나로 갈아 끼움, 모델 없이도 등록됨 | 통과 |
| V. 프라이버시와 자격 증명 보호 | `drive.file`만 요청함, 앱이 토큰을 보관하지 않음, 공유한 내용을 기기 밖으로 보내지 않음, 통계를 모으지 않음 | 통과 |
| VI. 코어는 테스트 우선, 설계는 단순하게 | `dates`와 `extract`의 테스트를 먼저 작성함, 백그라운드 작업 도구와 의존성 주입 도구를 쓰지 않음 | 통과 |
| 기술 제약: UI | Svelte와 Tauri 2가 아닌 Kotlin과 Jetpack Compose를 씀 | 개정 뒤 통과 |
| 기술 제약: 플랫폼 순서 | 화면 코드를 iOS와 macOS에서 다시 쓰지 못함 | 이유를 아래에 적음 |

- 설계 전 확인: 기술 제약의 UI 항목과 충돌함
  - 사용자가 2026-12-08에 Jetpack Compose를 고름
  - 원칙 문서를 1.2.0으로 개정한 뒤에 구현을 시작함 (첫 태스크)
    - 바꾸는 문구: Android 앱의 UI는 Kotlin과 Jetpack Compose, 코어는 UniFFI로 연결함
    - 그 밖의 플랫폼의 UI 항목(Svelte, Tauri 2)은 그대로 둠
- 순서가 뒤인 플랫폼(iOS, iPadOS, macOS)에 주는 영향과 이유
  - 영향: 안드로이드의 화면 코드를 다시 쓰지 못함
  - 이유: 공유 받기, 기기 안의 모델, Google 로그인이 모두 안드로이드 고유의 API여서 어느 도구를 써도 Kotlin 코드가 필요함
  - 줄이는 방법: 규칙을 코어에 두고 연결 계층을 UniFFI로 만들어 Swift 바인딩이 같은 크레이트에서 나오게 함
- Phase 1 설계 후 재확인: 개정 뒤에는 위반 없음
  - 크레이트를 하나 더 만드는 이유: UniFFI가 만드는 코드가 `unsafe`를 쓰므로 린트 예외를 한 크레이트에 가둠
  - `FormFiller` 인터페이스: 구현이 하나뿐이지만 FR-041과 원칙 IV(AI 제공자의 교체)가 요구함, 테스트의 가짜 구현도 이것을 씀
  - 키체인과 브라우저 로그인을 `tooktak-cli`로 옮김: `tooktak-drive`에 플랫폼과 무관한 것만 남기려는 것 (research.md의 R11)
    - 접근 토큰을 얻는 일이 플랫폼마다 다른 어댑터가 됨: Mac은 `tooktak-cli`, 안드로이드는 Kotlin의 `Auth`
  - 마감일의 구분(`due_state`)을 코어에 둠: 연결 계층과 화면이 규칙을 갖지 않게 함 (research.md의 R12)

## Project Structure

### Documentation (this feature)

```text
specs/005-android-app/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── mobile-api.md         # tooktak-mobile이 Kotlin에 내보내는 동작
│   ├── extract.md            # 지시문, 응답 형식, 날짜 표현
│   └── screens.md            # 화면과 화면 사이의 이동
├── checklists/requirements.md
└── tasks.md                  # /speckit-tasks가 만듦
```

### Source Code (repository root)

```text
crates/
├── tooktak-core/
│   └── src/
│       ├── query.rs          # due_state를 더함: 없음, 나중, 오늘, 지남
│       ├── dates.rs          # 새로 만듦: 날짜 표현을 마감일로 바꿈
│       ├── dates_tests.rs
│       ├── extract.rs        # 새로 만듦: 지시문 만들기, 응답 읽기, 초안
│       └── extract_tests.rs
├── tooktak-drive/            # 플랫폼과 무관한 것만 남김
│   ├── Cargo.toml            # keyring, base64, getrandom을 뺌
│   └── src/
│       ├── http.rs           # oauth.rs에서 남는 것: agent, offline, SCOPE
│       ├── record.rs         # 동기화 기록의 폴더를 인자로 받음
│       ├── secrets.rs        # tooktak-cli로 옮김
│       └── oauth.rs          # 브라우저 로그인을 tooktak-cli로 옮기고 파일을 없앰
├── tooktak-mobile/           # 새 크레이트 (cdylib + lib)
│   ├── Cargo.toml
│   ├── src/
│   │   ├── lib.rs            # UniFFI 창구: Tooktak 객체와 내보내는 타입
│   │   ├── tasks.rs          # 목록, 상세, 등록, 수정, 삭제, 복구
│   │   ├── syncing.rs        # 동기화, 상태, 연결과 연결 끊기
│   │   └── filling.rs        # 지시문, 응답 읽기, 날짜 계산의 내보내기
│   └── tests/api.rs          # DirRemote로 하는 통합 테스트
└── tooktak-cli/              # Mac의 조립 지점, 명령의 동작과 출력은 바꾸지 않음
    └── src/
        ├── secrets.rs        # tooktak-drive에서 옮겨 옴: 키체인
        ├── login.rs          # tooktak-drive에서 옮겨 옴: 브라우저 로그인과 토큰 갱신
        └── sync_cmd.rs       # 동기화 기록의 폴더를 정해 넘김 (TOOKTAK_STATE_DIR, HOME)

android/                      # 새 Gradle 프로젝트
├── settings.gradle.kts
├── build.gradle.kts
├── gradle/                   # 래퍼
└── app/
    ├── build.gradle.kts      # cargo-ndk와 바인딩 생성을 빌드에 묶음
    └── src/
        ├── main/
        │   ├── AndroidManifest.xml          # 공유 받기(글, 사진), 백업 규칙
        │   └── java/io/github/silencerwon/tooktak/
        │       ├── TooktakApp.kt            # 저장 폴더, 동기화 실행기, 폼 채우기를 들고 있음
        │       ├── MainActivity.kt          # 화면 이동, 공유 입력 받기
        │       ├── core/Core.kt             # 창구를 입출력 디스패처에서 부르는 얇은 포장
        │       ├── sync/Auth.kt             # 인가 API로 접근 토큰 받기
        │       ├── sync/SyncRunner.kt       # 한 번에 하나, "한 번 더"
        │       ├── fill/FormFiller.kt       # 인터페이스
        │       ├── fill/NanoFormFiller.kt   # ML Kit GenAI 구현
        │       ├── ui/list/                 # 목록 (끝나지 않은 것, 끝난 것)
        │       ├── ui/detail/               # 상세
        │       ├── ui/form/                 # 등록과 수정 폼, 공유로 연 폼
        │       ├── ui/trash/                # 휴지통
        │       ├── ui/settings/             # 설정과 상태
        │       └── ui/theme/                # Material 3 테마
        └── test/                            # JVM 단위 테스트

spike/android-nano/           # 2026-12-08의 시험용 앱, 시험 1~3에 쓰고 마지막 태스크에서 지움
```

**Structure Decision**

- Rust: 기존 워크스페이스에 `tooktak-mobile`을 더함
  - 워크스페이스의 `default-members`에서 빼지 않음: Mac에서 `cargo test --workspace`가 통합 테스트를 돌림
- 안드로이드: 저장소 루트의 `android/`
  - 패키지 이름: `io.github.silencerwon.tooktak` (저장소의 주소에서 따옴)
  - Gradle이 Rust 라이브러리와 Kotlin 바인딩을 빌드 산출물 폴더에 만들고 저장소에 커밋하지 않음
- 플러그인(`plugin/`)은 바꾸지 않음
- `tooktak-cli`는 코드의 위치만 바뀌고 명령의 동작과 출력은 그대로임

## 구현 순서

1. 원칙 문서 개정 (1.2.0)
2. 개발 환경: Rust의 안드로이드 대상, `cargo-ndk`, NDK
3. 시험 1~3: 시험용 앱에 인가 API를 붙여 실제 계정에서 확인하고 research.md에 적음
4. `tooktak-drive`에서 Mac 전용 코드를 `tooktak-cli`로 옮기고 동기화 기록의 폴더를 인자로 받게 함
5. `tooktak-mobile`의 조회와 동기화, 통합 테스트
6. 앱의 틀: Gradle 프로젝트, Rust 빌드의 연결, 테마, 화면 이동
7. US1: 연결, 동기화 실행기, 목록, 상세, 완료와 되돌리기
8. US4: 설정 화면, 실패와 정리 결과의 알림
9. US2: `tooktak-mobile`의 등록, 수정, 삭제, 복구와 폼, 휴지통
10. US3: 코어의 `dates`와 `extract`(테스트 먼저), 공유 받기, `NanoFormFiller`, 채워지는 폼
11. 마무리: README, 검증 기록, 시험용 앱 삭제

- 7번, 9번, 10번이 끝날 때마다 휴대폰에 설치해 quickstart.md의 해당 부분을 검증함

## Complexity Tracking

| 항목 | 필요한 이유 | 더 단순한 방법을 고르지 않은 이유 |
|---|---|---|
| 원칙 문서의 기술 제약 개정 | 사용자가 Jetpack Compose를 고름 | Tauri 2는 공유 받기, 기기 안의 모델, 로그인마다 Kotlin 플러그인이 필요함 |
| Mac 전용 코드를 `tooktak-cli`로 옮김 | `tooktak-drive`가 안드로이드에서 빌드되어야 함 | Cargo 기능으로 끄는 방법은 유스케이스와 Mac 전용 어댑터의 섞임을 그대로 둠 |
| 크레이트 `tooktak-mobile` | UniFFI의 `unsafe`를 한 크레이트에 가두고 화면이 쓰는 동작만 내보냄 | 코어에 UniFFI를 넣으면 명령줄 빌드에 딸려 가고 린트 예외가 코어로 번짐 |
