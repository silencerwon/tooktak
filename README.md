# Tooktak (툭탁)

Tooktak은 할 일 하나를 Markdown 파일 하나로 저장하는 개인용 할 일 관리 도구입니다. 서버와 데이터베이스가 없고 사용자가 지정한 저장 폴더의 파일이 유일한 원본입니다.

현재 버전은 다음 네 가지를 제공합니다.

| 구성 요소 | 하는 일 |
|---|---|
| 코어 라이브러리(`tooktak-core`) | 할 일 파일을 읽고 쓰는 규칙을 구현합니다. |
| 명령줄 도구(`tooktak`) | 터미널에서 할 일을 등록, 조회, 수정, 삭제합니다. |
| Claude 플러그인(`plugin/`) | Claude Code의 대화와 패널에서 같은 저장 폴더를 다룹니다. |
| 안드로이드 앱(`android/`) | 휴대폰에서 Google Drive와 맞춘 할 일을 보고 등록하고 고칩니다. |

이 문서는 명령줄 도구를 설명합니다. Claude 플러그인의 설치와 사용법은 [plugin/README.md](plugin/README.md)에, 안드로이드 앱의 빌드와 설치 방법은 [android/README.md](android/README.md)에 있습니다.

## Claude 플러그인

Claude 플러그인은 `tooktak` 명령줄 도구를 실행해서 할 일을 읽고 씁니다. 플러그인을 쓰려면 아래 "설치"를 먼저 끝냅니다.

- 대화에 글, 웹 주소, 캡처 이미지를 넣고 등록을 요청하면 Claude가 할 일로 정리해 등록합니다.
- "이번 주에 뭐 해야 해?", "3번 완료"처럼 말하면 Claude가 할 일을 조회하고 바꿉니다.
- 대화 입력란에 `/tooktak`을 입력하면 할 일 목록 패널이 열립니다.

## 설치

아래 명령은 저장소를 `~/Projects/tooktak`에 복제한다고 가정합니다. 다른 폴더에 복제하면 경로를 바꿔서 실행합니다.

1. Rust 1.100 이상을 설치합니다. 설치 방법은 [rustup 안내](https://rustup.rs)를 따릅니다.
2. 저장소를 복제합니다.

```bash
git clone https://github.com/silencerwon/tooktak.git ~/Projects/tooktak
```

3. `tooktak`을 설치합니다.

```bash
cargo install --path ~/Projects/tooktak/crates/tooktak-cli
```

4. 설치한 버전을 확인합니다.

```bash
tooktak --version
```

`tooktak`을 찾을 수 없다는 오류가 나오면 셸의 PATH에 `~/.cargo/bin`을 더합니다.

## 저장 폴더 지정

모든 명령은 저장 폴더가 필요합니다. 저장 폴더는 다음 두 방법 중 하나로 지정합니다.

- 환경 변수 `TOOKTAK_STORE`에 경로를 넣습니다.

```bash
export TOOKTAK_STORE="$HOME/Documents/tooktak"
```

- 명령마다 `--store <경로>` 옵션을 붙입니다. 두 방법을 함께 쓰면 `--store`가 우선합니다.

저장 폴더가 없으면 `add` 명령이 폴더를 만듭니다. 다른 명령은 저장 폴더가 없으면 실패합니다.

## 사용법

### 등록

```bash
tooktak add "관리비 납부"
```

```bash
tooktak add "치과 예약" --due 2026-12-10 --detail "오전 시간으로 요청"
```

원문 링크, 원문 텍스트, 첨부 파일을 함께 보관하려면 다음 옵션을 씁니다. Tooktak은 첨부 파일을 저장 폴더 안으로 복사합니다.

```bash
tooktak add "택배 반품" --link https://example.com/return --source-text "[Web발신] 반품 접수 완료" --attach ~/Desktop/capture.png
```

### 조회

```bash
tooktak list
```

`list`는 끝나지 않은 할 일을 순서가 낮은 것부터 보여 줍니다. 조건을 붙이려면 다음 옵션을 씁니다.

| 옵션 | 동작 |
|---|---|
| `--all` | 완료하거나 취소한 할 일까지 보여 줍니다. |
| `--status <상태>` | 지정한 상태의 할 일만 보여 줍니다. 여러 번 지정해도 됩니다. |
| `--due today` | 기한이 오늘까지인 할 일과 기한이 지난 할 일을 보여 줍니다. |
| `--due week` | 기한이 이번 주 일요일까지인 할 일과 기한이 지난 할 일을 보여 줍니다. |
| `--due overdue` | 기한이 지난 할 일만 보여 줍니다. |

할 일 하나의 모든 항목은 번호로 조회합니다.

```bash
tooktak show 2
```

### 수정

```bash
tooktak edit 2 --order 1
```

```bash
tooktak edit 1 --status done
```

- 순서는 1 이상의 정수이고 숫자가 낮을수록 먼저 처리할 일입니다. 지정한 순서에 다른 할 일이 있으면 Tooktak은 그 할 일부터 이어진 할 일을 한 칸씩 뒤로 밉니다.
- 상태는 `inbox`(미분류), `todo`(할 일), `doing`(진행 중), `done`(완료), `cancelled`(취소) 중 하나입니다. 한국어 이름으로 지정해도 됩니다.
- 완료하거나 취소한 할 일은 순서가 없습니다. 다시 끝나지 않은 상태로 바꾸면 맨 뒤 순서를 받습니다.
- 마감일을 지우려면 `--no-due`를, 첨부 파일을 빼려면 `--detach <파일 이름>`을 씁니다.

전체 옵션은 `tooktak edit --help`로 확인합니다.

### 삭제와 복구

```bash
tooktak rm 3
```

`rm`은 할 일과 첨부 파일을 저장 폴더의 `trash/`로 옮깁니다. 휴지통의 할 일은 다음 명령으로 확인하고 복구합니다.

```bash
tooktak trash
```

```bash
tooktak restore 3
```

> **경고**: `purge`로 지운 할 일과 첨부 파일은 복구할 수 없습니다. 지우기 전에 `tooktak trash`로 번호와 제목을 확인하십시오.

```bash
tooktak purge 3
```

`purge`는 실행 전에 확인 질문을 합니다. 스크립트에서 실행하려면 `--yes` 옵션을 붙입니다.

### Google Drive 동기화

Tooktak은 저장 폴더를 Google Drive의 `Tooktak` 폴더와 맞춥니다. Mac과 휴대폰이 따로 바꾼 내용은 Tooktak이 합칩니다. 쓰지 않은 내용은 충돌 보관함에 남깁니다.

> **주의**: 저장 폴더를 Google Drive 데스크톱 앱의 동기화 폴더 안에 두지 마십시오. 두 프로그램이 같은 파일을 함께 올리면 사본이 생깁니다.

동기화하려면 먼저 자신의 Google Cloud 프로젝트에 OAuth 클라이언트를 만들어야 합니다. 절차는 [quickstart.md](specs/004-drive-sync/quickstart.md)의 2부에 있습니다.

1. 터미널에서 저장 폴더를 Google 계정에 연결합니다.

```bash
tooktak sync connect
```

2. 클라이언트 ID와 클라이언트 보안 비밀을 입력합니다. Tooktak은 두 값을 macOS 키체인에만 보관합니다.
3. 브라우저에서 Google 로그인을 마칩니다. Tooktak은 자신이 만든 파일에만 접근하는 권한(`drive.file`)만 요청합니다.

연결한 뒤에는 다음 명령이 올리고 받은 뒤 정리합니다.

```bash
tooktak sync
```

| 명령 | 동작 |
|---|---|
| `tooktak sync --dry-run` | 올리고 받을 파일의 수만 보여 줍니다. |
| `tooktak sync status` | 마지막 동기화, 마지막 오류, 올릴 변경의 수를 네트워크 없이 보여 줍니다. |
| `tooktak sync disconnect` | 키체인의 토큰과 동기화 기록을 지웁니다. 할 일 파일과 Drive의 파일은 그대로 둡니다. |

- 두 기기가 같은 번호로 할 일을 등록하면 Tooktak은 나중에 만든 할 일에 새 번호를 주고 그 사실을 알립니다. 이전 번호로 그 할 일을 가리키면 Tooktak이 새 번호를 알려 줍니다.
- 로그인이 만료되면 `tooktak sync connect`를 다시 실행합니다.

### 충돌 보관함

두 기기가 같은 할 일을 따로 고치면 Tooktak은 나중에 고친 내용을 남깁니다. 쓰지 않은 사본은 충돌 보관함(`conflicts/`)에 둡니다.

```bash
tooktak conflicts
```

```bash
tooktak conflicts show 12.1
```

```bash
tooktak conflicts restore 12.1
```

`restore`는 지금의 내용을 충돌 보관함으로 옮기고 사본의 내용으로 할 일을 되살립니다.

> **경고**: `conflicts remove`로 지운 사본은 복구할 수 없습니다. 지우기 전에 `tooktak conflicts show`로 내용을 확인하십시오.

```bash
tooktak conflicts remove 12.1 --yes
```

### 프로그램이 읽는 출력

모든 명령에 `--json` 옵션을 붙이면 Tooktak은 결과를 JSON 객체 하나로 출력합니다.

```bash
tooktak list --json
```

| 종료 코드 | 뜻 |
|---|---|
| 0 | 성공 |
| 1 | 실행 오류 (없는 번호, 중복된 번호, 저장 폴더 오류) |
| 2 | 입력 오류 (잘못된 값, 빠진 인자, 확인 없는 영구 삭제) |

명령과 출력의 전체 규격은 [기능 001의 cli.md](specs/001-task-file-store/contracts/cli.md)와 [기능 004의 cli.md](specs/004-drive-sync/contracts/cli.md)에 있습니다.

## 저장 폴더의 구조

```text
<저장 폴더>/
├── tasks/          할 일 파일 (할 일 하나에 .md 파일 하나)
├── attachments/    첨부 파일과 원문 텍스트 (할 일별 폴더)
├── trash/          삭제한 할 일과 그 첨부 파일
└── conflicts/      두 기기가 따로 고쳐서 쓰지 않은 사본
```

저장 폴더 바로 아래의 점(`.`)으로 시작하는 폴더(예: `.tooktak-inbox/`)는 Tooktak이 임시로 쓰는 폴더입니다. Tooktak은 이 폴더의 파일을 예고 없이 지웁니다.

할 일 파일은 YAML 프론트매터가 있는 Markdown입니다.

```markdown
---
tooktak: 1
id: 2
uid: 3f2b8c1e-9a40-4d8e-b1c3-2d4e5f607a8b
title: 치과 예약
status: todo
order: 1
due: 2026-12-10
created: 2026-12-05T10:00:00+09:00
updated: 2026-12-05T10:30:00+09:00
---
오전 시간으로 요청
```

- 할 일 파일은 텍스트 편집기로 직접 고쳐도 됩니다. Tooktak은 다음 명령을 실행할 때 고친 값을 읽습니다.
- Tooktak은 프론트매터에서 모르는 키와 본문을 그대로 보존합니다.
- `title`만 있는 파일을 `tasks/`에 넣으면 Tooktak이 번호, 순서, 생성 시각을 채웁니다.
- `uid`는 할 일의 고유 식별자입니다. 이 값을 고치지 마십시오. 파일을 복사해서 새 할 일을 만들 때는 `uid` 줄과 `id` 줄을 지우십시오.
- Tooktak은 읽을 수 없는 파일을 고치지 않고 파일 이름과 원인을 목록 아래에 보고합니다.

> **주의**: 프론트매터의 YAML 주석(`#`으로 시작하는 줄)은 Tooktak이 그 할 일을 수정할 때 사라집니다. 남길 메모는 본문이나 별도의 키에 쓰십시오.

파일 포맷의 전체 규격은 [기능 001의 file-format.md](specs/001-task-file-store/contracts/file-format.md)와 [기능 004의 file-format.md](specs/004-drive-sync/contracts/file-format.md)에 있습니다.

## 개발

```bash
cargo test --workspace
```

성능 테스트(할 일 1,000개)와 강제 종료 테스트(100회)는 다음 명령으로 실행합니다.

```bash
cargo test --workspace --release -- --ignored
```

안드로이드 앱의 테스트와 빌드는 [android/README.md](android/README.md)를 따릅니다.

설계 문서는 `specs/` 아래의 기능별 폴더에, 프로젝트 원칙은 `.specify/memory/constitution.md`에 있습니다.

## 보안

보안 문제를 알리는 방법은 [SECURITY.md](SECURITY.md)에 있습니다.

## 라이선스

[MIT](LICENSE)

`.specify/`의 템플릿과 스크립트, `.claude/skills/speckit-*`의 스킬은 [Spec Kit](https://github.com/github/spec-kit)(MIT)에서 가져온 파일입니다.
