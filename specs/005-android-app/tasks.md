# Tasks: 안드로이드 앱

**Input**: Design documents from `/specs/005-android-app/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/mobile-api.md, contracts/extract.md, contracts/screens.md, quickstart.md

**Tests**: 원칙 VI에 따라 코어와 `tooktak-mobile`의 테스트 태스크를 구현 태스크보다 먼저 배치함, Kotlin의 동기화 실행기와 폼 상태도 같음

**Organization**: 사용자 스토리 단위로 묶어 스토리마다 휴대폰에 설치해 검증함

## Format: `[ID] [P?] [Story] Description`

- **[P]**: 다른 파일을 다루고 앞선 미완료 태스크에 의존하지 않아 병렬 실행 가능
- **[Story]**: 태스크가 속한 사용자 스토리 (US1~US4)
- 모든 경로는 저장소 루트 기준
- Kotlin 소스의 경로에서 `…/tooktak/`은 `android/app/src/main/java/io/github/silencerwon/tooktak/`를 줄인 것
- Kotlin 테스트의 경로에서 `…test/`는 `android/app/src/test/java/io/github/silencerwon/tooktak/`를 줄인 것

## 공통 규칙

- 테스트 태스크는 테스트를 먼저 쓰고 실패를 확인한 뒤 구현 태스크로 넘어감
- 항목의 제약은 태스크에 다시 적지 않고 `data-model.md`의 해당 절과 항목을 따름
- 창구의 함수와 오류는 `contracts/mobile-api.md`, 지시문과 응답과 날짜 표현은 `contracts/extract.md`, 화면의 구성과 문구는 `contracts/screens.md`를 따름
- 업무 규칙을 Kotlin과 `tooktak-mobile`에 구현하지 않음: 필요한 규칙이 코어에 없으면 코어에 테스트와 함께 더함
- `tooktak-drive`에 플랫폼에 묶인 코드(키체인, 브라우저, 환경 변수, 전역 값)를 넣지 않음 (research.md의 R11)
- `tooktak-core`에 네트워크, 키체인, UniFFI 의존성을 넣지 않음
- 접근 토큰을 파일, 로그, 오류 문구, 테스트 자료, 커밋에 넣지 않음
- 화면 스레드에서 창구의 함수를 부르지 않음: `…/tooktak/core/Core.kt`를 거침
- 빌드 산출물(Rust 라이브러리, 만들어진 Kotlin 바인딩, APK)을 커밋하지 않음
- 실제 Google 계정이나 휴대폰이 필요한 태스크에는 "(사용자)" 또는 "(실제 기기)"를 붙임
- 코드, 식별자, 커밋 메시지는 영어로 쓰고 주석과 사용자에게 보이는 글은 한국어로 씀
- 스토리 하나를 마칠 때마다 `cargo test --workspace`와 `./gradlew test`를 통과시키고 커밋함

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: 원칙 문서의 개정, 개발 환경, 실제 계정과 기기로 하는 확인

- [x] T001 원칙 문서 `.specify/memory/constitution.md`를 1.2.0으로 개정
  - 기술 제약의 UI 항목에 "Android 앱은 Kotlin과 Jetpack Compose, 코어는 UniFFI로 연결함"을 더함
  - 그 밖의 플랫폼의 UI 항목과 다른 원칙은 바꾸지 않음
  - 바뀐 내용과 이유(research.md의 R1)를 커밋 메시지에 적음
- [x] T002 `005-android-app` 브랜치에서 `cargo test --workspace`를 실행해 기준(통과 수)을 `quickstart.md`의 검증 기록에 적음
- [x] T003 Rust의 안드로이드 대상과 `cargo-ndk`를 설치 (`quickstart.md`의 1부 1번, 2번)
- [x] T004 (사용자) Android Studio에서 NDK를 설치 (`quickstart.md`의 1부 3번)
- [x] T005 (사용자) Google Cloud 콘솔에서 안드로이드용 OAuth 클라이언트 둘을 만듦 (`quickstart.md`의 2부)
  - 앱의 패키지 이름 `io.github.silencerwon.tooktak`과 시험용 앱의 패키지 이름 `dev.tooktak.nanospike`
- [ ] T006 (하지 않기로 함, 2026-12-08) 시험용 앱 `spike/android-nano`에 인가 API를 붙임
  - 실제 앱의 연결이 먼저 완성되어 시험 1과 시험 2를 실제 앱(`android/`)으로 실행함: 시험용 클라이언트(`dev.tooktak.nanospike`)는 만들지 않아도 됨
  - `play-services-auth`로 `drive.file`의 접근 토큰을 받아 Drive의 파일 목록(`files.list`)을 조회하고 이름과 수를 화면에 보여 줌
  - 토큰을 화면과 로그에 쓰지 않음
- [x] T007 (실제 기기) 시험 1을 실행하고 결과를 `research.md`의 시험 결과 표에 적음 (2026-12-08에 에뮬레이터에서 확인함)
  - Mac이 올린 Tooktak 폴더의 파일이 보이지 않으면 구현을 멈추고 연결 방식을 사용자와 다시 정함
- [x] T008 (실제 기기) 시험 2의 앞부분(허용 직후의 다시 요청이 화면 없이 되는지)과 시험 3(사진)을 실행하고 결과를 `research.md`에 적음
  - 시험 2의 뒷부분(8일 뒤)은 T058에서 함

**Checkpoint**: 시험 1이 "읽음"이어야 Phase 2로 넘어감

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: 안드로이드에서 빌드되는 Rust 연결 계층과 앱의 틀

**⚠️ CRITICAL**: 이 단계가 끝나야 사용자 스토리를 시작함

- [x] T009 키체인과 브라우저 로그인을 `tooktak-drive`에서 `tooktak-cli`로 옮김 (research.md의 R11)
  - `crates/tooktak-drive/src/secrets.rs` → `crates/tooktak-cli/src/secrets.rs`
  - `crates/tooktak-drive/src/oauth.rs`의 `authorize`, `access_token`, PKCE와 로컬 주소의 코드, 그 테스트 → `crates/tooktak-cli/src/login.rs`
  - `oauth.rs`에 남는 `agent`, `offline`, `SCOPE`는 `crates/tooktak-drive/src/http.rs`로 옮기고 `oauth.rs`를 없앰
  - `keyring`, `base64`, `getrandom`을 `crates/tooktak-drive/Cargo.toml`에서 빼고 `crates/tooktak-cli/Cargo.toml`에 더함
  - `crates/tooktak-cli/src/sync_cmd.rs`의 사용처를 고침
  - 코드의 내용은 바꾸지 않고 위치만 옮김: `cargo test --workspace`가 옮기기 전과 같은 수로 통과함
- [x] T010 `crates/tooktak-drive/src/record.rs`의 함수가 동기화 기록의 폴더를 인자로 받게 고침 (research.md의 R11)
  - `set_state_dir`, 전역 값, 환경 변수와 `HOME`을 읽는 코드를 `tooktak-drive`에서 없앰
  - `TOOKTAK_STATE_DIR`과 `HOME`에서 폴더를 정하는 함수를 `crates/tooktak-cli/src/sync_cmd.rs`에 두고 `record`와 `sync`의 호출에 넘김
  - `crates/tooktak-drive/src/record_tests.rs`, `crates/tooktak-drive/tests/sync.rs`를 새 인자에 맞게 고침
  - `tooktak` 명령의 동작, 출력, 종료 코드가 그대로임: `crates/tooktak-cli/tests/cli.rs`를 고치지 않고 통과시킴
  - `cargo tree -p tooktak-drive`에 `keyring`이 없는지 확인
- [x] T011 새 크레이트 `crates/tooktak-mobile`의 뼈대를 만들고 워크스페이스의 `Cargo.toml`에 더함
  - `crate-type = ["cdylib", "lib"]`, `uniffi` 0.33
  - 이 크레이트의 `[lints.rust]`에서만 `unsafe_code = "allow"`로 둠 (research.md의 R2)
  - 바인딩을 만드는 실행 파일 `crates/tooktak-mobile/src/bin/uniffi-bindgen.rs`
- [x] T012 `crates/tooktak-core/src/query_tests.rs`에 `due_state`의 테스트를, `crates/tooktak-mobile/tests/api.rs`에 조회와 동기화의 통합 테스트를 작성 (실패 확인)
  - `due_state`: `data-model.md`의 `query::DueState` 표의 네 값, 날짜만 있는 마감일과 시각이 있는 마감일, 끝난 할 일
  - `Tooktak.open`이 저장 폴더를 만듦
  - `list(false)`의 차례가 코어의 목록 차례와 같고 `list(true)`가 끝난 할 일만 돌려줌
  - `show`가 `data-model.md`의 `TaskDetail` 항목(`attachments`의 `present` 포함)을 채움
  - `status`가 연결 전에는 `connected = false`이고 읽지 못한 파일의 수를 `unreadable`에 넣음
  - `DirRemote`로 연결한 뒤 `sync`가 다른 저장 폴더의 변경을 받고 `SyncReport`를 돌려줌
  - 번호가 겹친 두 저장 폴더를 동기화하면 `SyncReport.notices`에 바뀐 번호의 문장이 들어감
- [x] T013 `crates/tooktak-core/src/query.rs`에 `DueState`와 `due_state`를 구현하고 `crates/tooktak-mobile/src/lib.rs`, `crates/tooktak-mobile/src/tasks.rs`에 `Tooktak.open`, `list`, `show`, `trashed`, `status`와 타입 `TaskRow`, `TaskDetail`, `Attachment`, `TaskStatus`, `DueState`, `SyncStatus`, `MobileError`를 구현 (`contracts/mobile-api.md`의 "만들기"와 "조회", `data-model.md`의 같은 이름의 절)
- [x] T014 `crates/tooktak-mobile/src/syncing.rs`에 `connect`, `sync`, `disconnect`, `SyncProgress`, `SyncReport`를 구현 (`contracts/mobile-api.md`의 "동기화", `data-model.md`의 `SyncReport`)
  - 테스트가 `DirRemote`를 쓰도록 원격을 받는 안쪽 함수와 접근 토큰으로 `Drive`를 만드는 바깥 함수로 나눔
  - 정리가 알린 내용의 문장은 `tooktak-cli`가 쓰는 코어의 문구를 씀: 문구가 `tooktak-cli`에만 있으면 코어로 옮기고 `tooktak-cli`가 그것을 부르게 함
- [x] T015 `android/`에 Gradle 프로젝트를 만듦 (`android/settings.gradle.kts`, `android/build.gradle.kts`, `android/app/build.gradle.kts`, `android/gradle.properties`, `android/.gitignore`, 래퍼)
  - 버전은 plan.md의 Technical Context, 패키지 이름은 `io.github.silencerwon.tooktak`, `minSdk` 26
  - Compose, `navigation-compose`, `play-services-auth`, Coil, JNA(`@aar`), 테스트용 JUnit과 `kotlinx-coroutines-test`
- [x] T016 `android/app/build.gradle.kts`에 Rust 빌드를 묶음
  - `cargo ndk -t arm64-v8a`로 `tooktak-mobile`을 빌드해 빌드 폴더의 `jniLibs`에 넣는 태스크
  - `uniffi-bindgen`으로 Kotlin 바인딩을 빌드 폴더에 만들어 소스 집합에 더하는 태스크
  - 두 태스크가 Kotlin 컴파일보다 먼저 돌게 함
- [x] T017 [P] `android/app/src/main/AndroidManifest.xml`과 백업 규칙 `android/app/src/main/res/xml/backup_rules.xml`, `android/app/src/main/res/xml/data_extraction_rules.xml`을 작성 (research.md의 R4)
  - 인터넷 권한, 액티비티 하나, 자동 백업에서 `files/store/`와 `files/state/`를 뺌
- [x] T018 [P] `…/tooktak/ui/theme/Theme.kt`에 Material 3 테마를 작성 (밝은 모드와 어두운 모드, 시스템 설정을 따름)
- [x] T019 `…/tooktak/core/Core.kt`와 `…/tooktak/TooktakApp.kt`를 작성
  - `Core`: 창구의 함수를 입출력 디스패처에서 부르는 `suspend` 포장, 저장 폴더가 바뀔 때마다 값을 내는 흐름 하나
  - `TooktakApp`: `files/store/`와 `files/state/`로 `Tooktak.open`을 한 번 부르고 `Core`를 들고 있음
- [x] T020 `…/tooktak/MainActivity.kt`에 화면 이동의 틀을 작성 (`contracts/screens.md`의 "화면 사이의 이동")
  - 목록, 상세, 폼, 휴지통, 설정의 경로와 빈 화면
- [x] T021 (실제 기기) `./gradlew installDebug`로 휴대폰에 설치해 빈 목록 화면이 뜨고 `Tooktak.open`이 성공하는지 확인

**Checkpoint**: Rust 코어가 들어간 앱이 휴대폰에서 열림

---

## Phase 3: User Story 1 - 휴대폰에서 남은 할 일을 확인하고 완료로 바꿈 (Priority: P1) 🎯 MVP

**Goal**: 계정에 연결하고 동기화한 목록과 상세를 보고 목록에서 완료로 바꿈

**Independent Test**: `quickstart.md`의 3-1, 3-2, 3-3

### Tests for User Story 1

- [x] T022 [P] [US1] `crates/tooktak-mobile/tests/api.rs`에 `set_status`의 테스트를 더함 (실패 확인)
  - 완료로 바꾸면 `list(false)`에서 빠지고 `list(true)`에 나옴, 되돌리면 반대
  - 없는 번호는 `NotFound`
- [x] T023 [P] [US1] `…test/sync/SyncRunnerTest.kt`에 동기화 실행기의 테스트를 작성 (실패 확인, `data-model.md`의 "동기화 실행기의 상태")
  - 도는 동안 온 요청 여러 개가 끝난 뒤의 한 번으로 합쳐짐
  - 연결하지 않았거나 앱이 화면에 없으면 시작하지 않음
  - 토큰을 받지 못하면 `Auth` 실패로 끝남
  - 끝날 때마다 결과가 한 번 나옴

### Implementation for User Story 1

- [x] T024 [US1] `crates/tooktak-mobile/src/tasks.rs`에 `set_status`를 구현 (`contracts/mobile-api.md`의 "바꾸기")
- [x] T025 [US1] `…/tooktak/sync/Auth.kt`에 인가 API로 접근 토큰을 받는 코드를 작성 (research.md의 R3)
  - 화면 없이 받기, 화면이 필요하면 액티비티가 띄울 요청을 돌려주기, 연결 끊기 때의 허용 취소
  - 연결 여부와 계정의 표시 이름을 `SharedPreferences`에 둠
- [x] T026 [US1] `…/tooktak/sync/SyncRunner.kt`에 동기화 실행기를 구현 (research.md의 R5)
  - 상태와 마지막 결과를 `StateFlow`로 내보냄
  - 앱이 화면에 나올 때와 `Core`의 변경 흐름에서 요청을 받음
- [x] T027 [US1] `…/tooktak/ui/list/ListViewModel.kt`와 `…/tooktak/ui/list/ListScreen.kt`에 목록 화면을 구현 (`contracts/screens.md`의 "목록")
  - 탭 둘, 항목 한 줄, 마감일의 구분(`TaskRow.due_state`), 빈 목록, 읽지 못한 파일의 수
  - 완료 표시와 5초 동안의 "되돌리기"
  - 당겨서 동기화, 진행 줄
- [x] T028 [US1] `…/tooktak/ui/list/SyncBanner.kt`에 목록 위의 띠를 구현 (`contracts/screens.md`의 "동기화 표시")
  - 연결하지 않음과 "연결", 실패와 "다시 시도", 다시 로그인이 필요함과 "다시 로그인"
  - "연결"과 "다시 로그인"이 `contracts/screens.md`의 "연결의 흐름"을 실행함
- [x] T029 [US1] `…/tooktak/ui/detail/DetailViewModel.kt`와 `…/tooktak/ui/detail/DetailScreen.kt`에 상세 화면을 구현 (`contracts/screens.md`의 "상세")
  - 사진의 미리 보기와 전체 화면, 아직 받지 못한 첨부의 표시, 원문 링크 열기, 원문 텍스트의 펼침과 복사
  - 완료와 되돌리기 (수정과 삭제의 버튼은 US2에서 붙임)
- [x] T030 [US1] `…/tooktak/ui/list/NoticeSheet.kt`에 정리의 알림을 구현 (FR-017, `contracts/screens.md`의 "정리의 알림")
- [x] T031 [US1] `./gradlew test`와 `cargo test --workspace`를 통과시키고 커밋
- [x] T032 [US1] (실제 기기) `quickstart.md`의 3-1, 3-2, 3-3을 실행하고 검증 기록에 적음

**Checkpoint**: 휴대폰에서 목록을 보고 완료로 바꾸며 Mac과 맞음

---

## Phase 4: User Story 4 - 동기화 상태와 문제를 확인함 (Priority: P3)

**Goal**: 설정 화면에서 연결과 동기화 상태를 보고 연결을 끊음

**Independent Test**: `quickstart.md`의 3-4의 8번부터 10번까지

- US1의 연결과 동기화 실행기를 그대로 쓰는 작은 단계여서 US2보다 먼저 둠: 이후의 검증에서 올리지 못한 변경의 수를 봄

- [x] T033 [P] [US4] `crates/tooktak-mobile/tests/api.rs`에 `status`와 `disconnect`의 테스트를 더함 (실패 확인)
  - 올리지 않은 변경 둘이 `to_upload = 2`로 나오고 동기화한 뒤 0이 됨
  - `disconnect` 뒤에 `connected = false`이고 저장 폴더의 할 일이 남음
  - 인증 오류로 끝난 동기화 뒤에 `needs_sign_in = true`
- [x] T034 [US4] `crates/tooktak-mobile/src/syncing.rs`에서 T033이 통과하도록 `status`와 `disconnect`를 마무리
- [x] T035 [US4] `…/tooktak/ui/settings/SettingsViewModel.kt`와 `…/tooktak/ui/settings/SettingsScreen.kt`에 설정 화면을 구현 (`contracts/screens.md`의 "설정")
  - 폼 채우기의 상태 줄은 "아직 없음"으로 두고 US3에서 채움
- [x] T036 [US4] `./gradlew test`와 `cargo test --workspace`를 통과시키고 커밋

---

## Phase 5: User Story 2 - 휴대폰에서 할 일을 등록하고 고치고 지움 (Priority: P2)

**Goal**: 폼으로 등록하고 고치며 삭제하고 휴지통에서 되살림

**Independent Test**: `quickstart.md`의 3-4, 3-5, 3-6

### Tests for User Story 2

- [x] T037 [P] [US2] `crates/tooktak-mobile/tests/api.rs`에 `add`, `edit`, `remove`, `restore`의 테스트를 더함 (실패 확인)
  - `add`가 다음 번호와 `uid`를 주고 `attach`의 파일을 저장 폴더로 복사함
  - 빈 제목과 틀린 마감일은 `Invalid`
  - `edit`이 넣은 항목만 바꿈: `DueChange`의 `Keep`, `Clear`, `Set` (`data-model.md`의 `TaskInput`)
  - `remove` 뒤에 `trashed()`에 나오고 `restore` 뒤에 첨부 파일과 함께 `list(false)`에 나옴
  - 이 창구로 등록한 할 일 50개를 코어의 `Store::load`가 문제 없이 읽음 (SC-015)
- [x] T038 [P] [US2] `…test/ui/form/FormStateTest.kt`에 폼 상태의 테스트를 작성 (실패 확인, `data-model.md`의 "등록 폼의 상태")
  - 고친 칸이 있으면 닫을 때 확인이 필요함, 없으면 필요하지 않음
  - 수정에서 고치지 않은 칸은 `TaskInput`에 들어가지 않음
  - 마감일을 지우면 `DueChange.Clear`

### Implementation for User Story 2

- [x] T039 [US2] `crates/tooktak-mobile/src/tasks.rs`에 `add`, `edit`, `remove`, `restore`와 `TaskInput`, `DueChange`를 구현 (`contracts/mobile-api.md`의 "바꾸기")
- [x] T040 [US2] `…/tooktak/ui/form/FormState.kt`와 `…/tooktak/ui/form/FormViewModel.kt`에 폼의 상태와 저장을 구현 (`data-model.md`의 "등록 폼의 상태")
- [x] T041 [US2] `…/tooktak/ui/form/FormScreen.kt`에 등록과 수정 폼을 구현 (`contracts/screens.md`의 "폼")
  - 날짜 고르기와 시각 고르기, 지우기, 검증 문구, 닫을 때의 확인
- [x] T042 [US2] `…/tooktak/ui/list/ListScreen.kt`에 더하기 버튼을, `…/tooktak/ui/detail/DetailScreen.kt`에 수정과 삭제를 붙임
  - 삭제 뒤의 "삭제함: 제목"과 "되돌리기"
- [x] T043 [US2] `…/tooktak/ui/trash/TrashViewModel.kt`와 `…/tooktak/ui/trash/TrashScreen.kt`에 휴지통을 구현 (`contracts/screens.md`의 "휴지통")
- [x] T044 [US2] `./gradlew test`와 `cargo test --workspace`를 통과시키고 커밋
- [x] T045 [US2] (실제 기기) `quickstart.md`의 3-4, 3-5, 3-6을 실행하고 검증 기록에 적음

**Checkpoint**: 휴대폰에서 한 등록, 수정, 삭제가 Mac과 맞음

---

## Phase 6: User Story 3 - 문자나 사진을 공유해 할 일로 등록함 (Priority: P3)

**Goal**: 다른 앱에서 공유한 글과 사진으로 등록 폼이 미리 채워짐

**Independent Test**: `quickstart.md`의 3-7부터 3-11까지

### Tests for User Story 3

- [x] T046 [P] [US3] `crates/tooktak-core/src/dates_tests.rs`에 날짜 표현의 표 기반 테스트를 작성 (실패 확인)
  - `contracts/extract.md`의 "날짜 표현" 표의 모든 줄
  - 상대 날짜의 표현 20건 (SC-011): 오늘의 요일을 바꿔 가며 "이번 주", "다음 주", 요일만 있는 표현, 해가 넘어가는 날짜
  - 같은 입력에 같은 결과가 나오는지
- [x] T047 [P] [US3] `crates/tooktak-core/src/extract_tests.rs`에 지시문과 응답 읽기의 테스트를 작성 (실패 확인)
  - 지시문에 오늘 날짜, 받은 글, 응답 형식이 들어가고 글이 4,000자에서 잘림
  - 2026-12-08의 시험에서 받은 모양의 응답(코드 블록으로 감싼 JSON) 다섯 건을 읽음
  - JSON이 없거나 세 값이 모두 빈 응답은 `None`
  - `Draft`의 규칙 (`data-model.md`의 `extract::Draft`)
- [x] T048 [P] [US3] `…test/ui/form/FillingTest.kt`에 채워지는 폼의 테스트를 작성 (실패 확인, 가짜 `FormFiller`)
  - 결과가 `touched`가 아닌 칸에만 들어감
  - 10초가 지나면 `Failed`가 되고 호출이 취소됨
  - `Unavailable`이면 모델을 부르지 않고 원문과 첨부만 채움
  - 채우는 중에 저장하면 그때의 칸 값으로 저장되고 늦게 온 결과는 버려짐

### Implementation for User Story 3

- [x] T049 [US3] `crates/tooktak-core/src/dates.rs`에 `resolve`를 구현 (`contracts/extract.md`의 "날짜 표현", research.md의 R8)
- [x] T050 [US3] `crates/tooktak-core/src/extract.rs`에 `prompt`, `parse`, `Draft`를 구현 (`contracts/extract.md`의 "지시문"과 "응답")
- [x] T051 [US3] `crates/tooktak-mobile/src/filling.rs`에 `fill_prompt`, `fill_parse`, `resolve_date`를 내보냄 (`contracts/mobile-api.md`의 "폼 채우기")
- [x] T052 [P] [US3] `…/tooktak/fill/FormFiller.kt`와 `…/tooktak/fill/NanoFormFiller.kt`를 작성 (`contracts/extract.md`의 `FormFiller`, research.md의 R7)
  - 상태 확인, 내려받기, 미리 불러 두기, 사진을 긴 변 1,536픽셀로 줄이기
  - `android/app/build.gradle.kts`에 `genai-prompt`를 더함
- [x] T053 [US3] `android/app/src/main/AndroidManifest.xml`에 글과 사진의 공유 받기를 더하고 `…/tooktak/MainActivity.kt`에서 공유 입력을 받아 폼(공유)을 엶 (`data-model.md`의 "공유 입력")
  - 사진을 `cache/shared/`에 복사, 사진 여러 장, 새 인텐트로 다시 온 공유
- [x] T054 [US3] `…/tooktak/ui/form/FormViewModel.kt`와 `…/tooktak/ui/form/FormScreen.kt`에 공유로 연 폼을 구현 (`contracts/screens.md`의 "공유로 열었을 때 더 보이는 것")
  - 채우는 중의 표시, 찾은 날짜 표현, 채우지 못함의 안내, 사진의 미리 보기, 원문 텍스트
  - 저장하거나 닫으면 임시 사본을 지우고 공유한 앱으로 돌아감
- [x] T055 [US3] `…/tooktak/ui/settings/SettingsScreen.kt`의 폼 채우기 줄을 채움 (FR-042)
- [x] T056 [US3] `./gradlew test`와 `cargo test --workspace`를 통과시키고 커밋
- [ ] T057 [US3] (실제 기기) `quickstart.md`의 3-7부터 3-11까지를 실행하고 검증 기록에 적음

**Checkpoint**: 공유한 문자가 채워진 폼으로 열리고 저장됨

---

## Phase 7: Polish & Cross-Cutting Concerns

- [ ] T058 (실제 기기, 2026-12-16 이후) 시험 2의 뒷부분을 실행하고 결과를 `research.md`에 적음
  - 다시 허용을 요구하면 스펙의 Assumptions에 주기를 적음
- [x] T059 (실제 기기) `quickstart.md`의 3-12(동기화 도중의 강제 종료)를 실행하고 검증 기록에 적음
- [x] T060 [P] 화면 낭독기용 설명과 누르는 대상의 크기를 점검 (`contracts/screens.md`의 "접근성")
- [x] T061 [P] `README.md`에 안드로이드 앱의 절을 더하고 `android/README.md`에 빌드와 설치 방법을 적음 ("~합니다"체)
- [x] T062 [P] `specs/004-drive-sync/contracts/mobile-protocol.md`의 "인증"에서 Android Keystore의 문구를 이 기능의 결정(앱이 토큰을 보관하지 않음)과 맞게 고침
- [x] T063 시험용 앱 `spike/android-nano`를 지우고 (사용자) Google Cloud의 시험용 클라이언트와 휴대폰의 "Tooktak 시험" 앱을 지움
  - 2026-12-13: 저장소의 `spike/android-nano`를 지움, 사용자가 할 두 가지가 남음
  - 2026-12-17: 나머지 두 가지는 지울 것이 없음, 사용자가 확인한 클라이언트 목록에 시험용 클라이언트가 없고 휴대폰에 시험용 앱이 없음
- [x] T064 `cargo test --workspace`, `cargo clippy --workspace`, `./gradlew test`를 통과시키고 `quickstart.md`의 검증 기록을 마무리

---

## Dependencies & Execution Order

### Phase Dependencies

- Phase 1 → Phase 2 → Phase 3(US1) → Phase 4(US4) → Phase 5(US2) → Phase 6(US3) → Phase 7
- T007(시험 1)의 결과가 "읽지 못함"이면 Phase 2 이후를 멈춤
- T004와 T005는 사용자의 작업: T001부터 T003까지와 T009, T010은 그동안 진행함
  - T009와 T010은 안드로이드 없이 Mac에서 끝나는 정리여서 시험 1의 결과와 상관없이 쓸모가 있음

### User Story Dependencies

- US1: Phase 2에만 의존함
- US4: US1의 연결과 동기화 실행기에 의존함
- US2: US1의 목록과 상세에 버튼을 붙임
- US3: US2의 폼과 저장에 의존함

### Within Each Story

- 테스트 태스크 → Rust 구현 → Kotlin 구현 → 통과 확인과 커밋 → 실제 기기의 검증

### Parallel Opportunities

- Phase 2: T017, T018
- US1: T022, T023
- US2: T037, T038
- US3: T046, T047, T048, 그리고 T052는 T049~T051과 다른 파일
- Phase 7: T060, T061, T062

---

## Implementation Strategy

### MVP First (User Story 1)

1. Phase 1의 시험 1로 연결 방식이 되는지부터 확인함
2. Phase 2로 Rust 코어가 들어간 앱을 휴대폰에서 엶
3. Phase 3을 마치면 휴대폰에서 목록을 보고 완료로 바꾸는 앱이 됨: 여기서 며칠 써 봄

### Incremental Delivery

- US1 → 설치해 사용 → US4 → US2 → 설치해 사용 → US3 → 설치해 사용
- 스토리마다 `quickstart.md`의 해당 절을 실행하고 검증 기록을 남김

### 사용자가 직접 하는 일

- T004: NDK 설치
- T005: 안드로이드용 OAuth 클라이언트 만들기
- T007, T008, T021, T032, T045, T057, T059: 휴대폰을 연결하고 화면에서 확인
- T058: 2026-12-16 이후의 확인
- T063: 시험용 클라이언트와 시험용 앱 지우기
