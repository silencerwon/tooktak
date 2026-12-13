# Tooktak 안드로이드 앱

이 문서는 Tooktak 안드로이드 앱을 Mac에서 빌드해 휴대폰에 설치하는 방법을 설명합니다. 앱은 Play 스토어에 올리지 않으며 직접 빌드해서 씁니다.

앱은 Google Drive의 `Tooktak` 폴더와 맞춘 할 일을 보여 줍니다. Mac의 `tooktak sync connect`로 저장 폴더를 먼저 Drive에 연결해 두면 같은 할 일이 휴대폰에 나옵니다.

## 필요한 것

| 항목 | 버전 | 확인하는 명령 |
|---|---|---|
| Android Studio 또는 Android SDK | 플랫폼 37.2, NDK 30.0.16248370 | `ls ~/Library/Android/sdk/platforms ~/Library/Android/sdk/ndk` |
| Java | 21 | `java -version` |
| Rust | 안드로이드 대상 `aarch64-linux-android` | `rustup target list --installed` |
| cargo-ndk | 4.1 이상 | `cargo ndk --version` |
| 휴대폰 | Android 8.0 이상, arm64 | |

환경을 처음 구성하는 절차는 [quickstart.md](../specs/005-android-app/quickstart.md)의 1부에 있습니다.

## Google Cloud 설정

앱이 Google Drive에 접근하려면 안드로이드용 OAuth 클라이언트가 필요합니다. 이 설정은 한 번만 합니다.

1. [quickstart.md](../specs/005-android-app/quickstart.md)의 2부를 따라 안드로이드용 OAuth 클라이언트를 만듭니다.
2. 패키지 이름에 `io.github.silencerwon.tooktak`을 넣습니다.
3. 디버그 서명 인증서의 SHA-1 지문을 넣습니다.

안드로이드용 클라이언트에는 클라이언트 보안 비밀이 없습니다. 앱과 저장소에 넣을 값도 없습니다.

## 빌드와 설치

1. 휴대폰의 USB 디버깅을 켭니다.
2. 휴대폰을 USB로 Mac에 연결합니다.
3. `android/` 폴더로 이동합니다.

   ```bash
   cd android
   ```

4. 앱을 빌드해 휴대폰에 설치합니다.

   ```bash
   ./gradlew installDebug
   ```

Gradle이 Rust 코어(`tooktak-mobile`)를 먼저 빌드하고 Kotlin 바인딩을 만든 뒤 앱을 컴파일합니다. 첫 빌드는 5분 안팎이 걸립니다.

## 테스트

Kotlin 단위 테스트는 다음 명령으로 실행합니다.

```bash
./gradlew testDebugUnitTest
```

Rust 쪽 테스트는 저장소 루트에서 실행합니다.

```bash
cargo test --workspace
```

화면은 자동 테스트가 없습니다. [quickstart.md](../specs/005-android-app/quickstart.md)의 3부를 따라 실제 기기에서 확인합니다.

## 사용법

### 연결

1. 앱을 엽니다.
2. 목록 위의 띠에서 "연결"을 누릅니다.
3. Google 계정을 고르고 접근을 허용합니다.

앱은 Tooktak이 만든 파일에만 접근하는 권한(`drive.file`)만 요청합니다. 앱은 로그인 정보를 보관하지 않습니다.

### 동기화

앱은 다음 네 경우에 동기화합니다.

- 연결한 직후
- 앱이 화면에 나올 때
- 할 일을 등록하거나 고치거나 지운 직후
- 목록을 아래로 당겼을 때

네트워크가 없어도 조회, 등록, 수정, 삭제가 됩니다. 올리지 못한 변경은 다음 동기화에서 올라갑니다.

> **참고**: 앱이 닫혀 있는 동안에는 동기화하지 않습니다.

### 공유로 등록

1. 문자 앱이나 갤러리에서 글이나 사진을 고릅니다.
2. 공유 대상에서 Tooktak을 고릅니다.
3. 채워진 폼의 제목, 마감일, 상세를 확인합니다.
4. "저장"을 누릅니다.

폼은 기기 안의 모델(Gemini Nano)이 채웁니다. 공유한 글과 사진은 기기 밖으로 나가지 않습니다. 모델을 쓸 수 없는 기기에서는 원문과 사진만 채워진 폼이 열립니다.

> **주의**: 모델이 채운 내용은 틀릴 수 있습니다. 저장하기 전에 제목과 마감일을 확인하십시오.

### 연결 끊기

설정 화면의 "연결 끊기"는 휴대폰의 동기화 기록만 지웁니다. 휴대폰의 할 일은 그대로 남습니다. Google 계정에 남은 허용은 Google 계정의 "서드 파티 앱 및 서비스"에서 지웁니다.

## 구조

| 위치 | 하는 일 |
|---|---|
| `../crates/tooktak-mobile` | Kotlin이 Rust 코어를 부르는 창구입니다. 규칙을 구현하지 않습니다. |
| `app/src/main/java/.../core` | 창구의 함수를 화면 스레드 밖에서 부릅니다. |
| `app/src/main/java/.../sync` | 접근 토큰을 받고 동기화를 한 번에 하나씩 실행합니다. |
| `app/src/main/java/.../fill` | 기기 안의 모델을 실행합니다. `FormFiller`를 구현하면 다른 모델로 바꿉니다. |
| `app/src/main/java/.../ui` | 화면입니다. |

설계 문서는 [specs/005-android-app](../specs/005-android-app)에 있습니다.
