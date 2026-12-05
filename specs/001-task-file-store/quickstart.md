# Quickstart: 할 일 파일 저장소 검증

**Feature**: `001-task-file-store` | **Date**: 2026-12-05

- 구현이 끝난 뒤 기능이 처음부터 끝까지 동작하는지 확인하는 절차
- 명령과 출력의 규격은 [contracts/cli.md](contracts/cli.md), 파일 규격은 [contracts/file-format.md](contracts/file-format.md) 참고

## 준비

- Rust 안정 버전 설치 (rustup)
- 저장소 루트에서 빌드

```bash
cargo build --release
```

- 검증용 임시 저장 폴더 지정

```bash
export TOOKTAK_STORE="$(mktemp -d)/store"
```

- 아래 명령의 `tooktak`은 `target/release/tooktak`을 가리킴

## 자동 테스트

- 전체 테스트 실행

```bash
cargo test --workspace
```

- 성능 테스트(SC-002)와 강제 종료 테스트(SC-007) 실행

```bash
cargo test --workspace --release -- --ignored
```

- 기대 결과: 모든 테스트 통과

## 수동 검증

### 1. 등록과 조회 (User Story 1)

- 제목만으로 등록

```bash
tooktak add "관리비 납부"
```

- 항목을 지정해 등록

```bash
tooktak add "치과 예약" --due 2026-12-10 --detail "오전 시간으로 요청"
```

- 목록 조회

```bash
tooktak list
```

- 기대 결과
  - 번호 1과 2가 순서 1과 2로 나옴
  - `$TOOKTAK_STORE/tasks/`에 `.md` 파일 두 개가 있음

### 2. 순서 변경과 완료 처리 (User Story 2)

- 2번 할 일을 맨 앞으로 옮김

```bash
tooktak edit 2 --order 1
```

- 1번 할 일을 완료 처리

```bash
tooktak edit 1 --status done
```

- 기대 결과
  - `tooktak list`에 2번만 나옴
  - `tooktak show 1`에 완료 시각이 있고 순서가 없음

### 3. 원문 보관 (User Story 3)

- 원문 링크, 원문 텍스트, 캡처 이미지를 넣어 등록

```bash
tooktak add "택배 반품" --link https://example.com/return --source-text "[Web발신] 반품 접수 완료" --attach ~/Desktop/capture.png
```

- 기대 결과
  - `tooktak show 3`에 세 가지가 모두 나옴
  - `$TOOKTAK_STORE/attachments/0003/`에 `capture.png`와 `source.txt`가 있음
- `~/Desktop/capture.png`는 검증하는 사람이 미리 준비한 아무 이미지 파일

### 4. 앱 밖에서 수정 (User Story 4)

- 텍스트 편집기로 `tasks/0002-치과-예약.md`의 `title`을 바꾸고 `memo: 직접 추가`를 한 줄 넣음
- 깨진 파일을 하나 만듦

```bash
printf 'not a task' > "$TOOKTAK_STORE/tasks/broken.md"
```

- 2번 할 일의 마감일을 Tooktak으로 수정

```bash
tooktak edit 2 --due 2026-12-12
```

- 기대 결과
  - `tooktak list`가 정상 목록을 보여 주고 `broken.md`를 읽을 수 없는 파일로 보고함
  - `tasks/0002-치과-예약.md`에 `memo: 직접 추가`가 남아 있음
  - `broken.md`의 내용이 그대로임

### 5. 삭제와 복구 (User Story 5)

- 삭제한 뒤 휴지통 확인

```bash
tooktak rm 3
```

```bash
tooktak trash
```

- 복구

```bash
tooktak restore 3
```

- 기대 결과
  - 삭제 뒤 `tooktak list`에 3번이 없고 `tooktak trash`에 있음
  - 복구 뒤 `tooktak show 3`에 원문 링크, 원문 텍스트, 첨부 파일이 그대로 있음

### 6. 프로그램이 읽는 출력 (FR-024)

- JSON 출력 확인

```bash
tooktak list --json
```

- 기대 결과: `ok`, `tasks`, `problems` 키가 있는 JSON 객체 하나가 나옴

### 7. 파일의 가독성 (SC-006)

- Tooktak을 처음 보는 사람에게 `$TOOKTAK_STORE/tasks/`의 파일 하나를 텍스트 편집기로 보여 줌
- 기대 결과: 그 사람이 설명 없이 제목, 마감일, 상태를 알아봄

## 완료 기준

- 자동 테스트가 모두 통과함
- 수동 검증 1~7의 기대 결과가 모두 맞음

## 검증 기록

- 2026-12-06, macOS (Apple Silicon), Rust 1.100.1
- 자동 테스트
  - `cargo test --workspace`: 126개 통과
  - `cargo test --workspace --release -- --ignored`: 3개 통과
    - 할 일 1,000개의 기본 목록 조회: 약 20ms (SC-002)
    - 저장 도중 강제 종료 100회: 손상된 파일 없음 (SC-007)
- 수동 검증
  - 1~6: 기대 결과와 일치
  - 7: 미실시, 사람이 직접 확인해야 하는 항목
