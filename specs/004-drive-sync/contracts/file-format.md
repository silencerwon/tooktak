# Contract: 할 일 파일 포맷 (버전 1에 더하는 내용)

**Feature**: `004-drive-sync` | **Date**: 2026-12-07

- [기능 001의 파일 포맷](../../001-task-file-store/contracts/file-format.md)에 더하는 규격
- 포맷 버전은 1을 유지함: 키를 더하는 변경이고 이전 프로그램은 모르는 키를 보존함
- 이 문서의 요구 수준 표현은 스펙과 같은 규칙을 따름
  - 굵게 표시한 "**~해야 함**"(MUST), "**~해서는 안 됨**"(MUST NOT), "**~할 것을 권장함**"(SHOULD), "**~할 수 있음**"(MAY)

## 예시

```markdown
---
tooktak: 1
id: 15
uid: 3f2b8c1e-7a44-4d0b-9e21-5c6f0a1b2d3e
title: 치과 예약
status: todo
order: 1
created: 2026-12-05T10:00:00+09:00
updated: 2026-12-05T10:30:00+09:00
attachments:
  - attachments/0012-3f2b8c1e/capture.png
prev_ids:
  - 12
---
스케일링 예약.
```

## 더하는 키

| 키 | 형식 | 필수 | 없을 때 |
|---|---|---|---|
| `uid` | UUID 문자열 (소문자, 하이픈 포함) | 아니요 | 계산한 값을 파일에 기록 |
| `prev_ids` | 1 이상의 정수 목록 | 아니요 | 빈 목록 |
| `trashed` | RFC 3339 날짜와 시각 | 아니요 | 삭제한 시각을 알 수 없음 |

- 키를 쓰는 자리
  - `uid`: `id` 바로 다음
  - `prev_ids`, `trashed`: 기능 001의 키 뒤에, 표에 없는 키 앞에
- `uid`
  - 새 할 일에는 무작위 UUID(v4)를 **써야 함**(MUST)
  - 한 번 기록한 값을 **바꿔서는 안 됨**(MUST NOT)
  - 사용자가 파일을 복사해서 새 할 일을 만들 때는 `uid` 줄과 `id` 줄을 **지울 것을 권장함**(SHOULD)
    - 지우지 않으면 Tooktak이 두 파일을 같은 할 일의 사본으로 보고 하나를 충돌 보관함으로 옮김
- `uid`가 없는 파일의 값
  - 이름 공간: UUID `6f0e3a52-1c7b-5d8e-9a40-2b1c3d4e5f60`
  - `id`와 `created`가 파일에 적혀 있으면 이름은 `<id>:<created를 RFC 3339로 다시 적은 값>`
  - 그렇지 않으면 이름은 `<title>` + 줄바꿈 + 본문의 바이트
  - 값은 이름 공간과 이름의 UUID v5
- `trashed`
  - `trash/tasks/`의 파일에만 **써야 함**(MUST)
  - 복구할 때 **지워야 함**(MUST)

## 저장 폴더의 구조

```text
<저장 폴더>/
├── tasks/                      # 할 일
├── attachments/
│   ├── 0002/                   # 기능 001에서 만든 할 일의 첨부 파일
│   └── 0012-3f2b8c1e/          # 이 기능부터 만드는 할 일의 첨부 파일
├── trash/
│   ├── tasks/
│   └── attachments/
└── conflicts/
    └── <uid>/
        └── 20261205T013000Z-9c1d2e3f.md   # 쓰지 않은 사본
```

- 첨부 파일의 폴더 이름: `<등록할 때의 번호 4자리>-<uid의 앞 8자리>`
  - 번호를 다시 받아도 폴더를 **옮겨서는 안 됨**(MUST NOT)
- `conflicts/`의 파일
  - 이름: `<사본의 updated를 UTC의 YYYYMMDDTHHMMSSZ로 적은 값>-<내용 SHA-256의 앞 8자리>.md`
  - 내용: 쓰지 않은 사본의 바이트 그대로
  - Tooktak은 이 파일을 할 일로 **읽어서는 안 됨**(MUST NOT)
- 동기화가 받은 사본의 이름: `<원래 이름>.sync-<해시 앞 8자리><확장자>`
  - `tasks/`의 이 파일은 보통의 할 일 파일로 읽고 정리가 합침

## 직접 수정할 때의 참고

- `uid`를 고치면 Tooktak이 다른 할 일로 봄
- `prev_ids`를 지우면 이전 번호로 물었을 때 새 번호를 안내하지 못함
- `conflicts/`의 파일은 지워도 지금의 할 일에 영향이 없음
