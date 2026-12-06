//! Command-line arguments. See `contracts/cli.md`.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "tooktak",
    version,
    about = "파일로 저장하는 개인용 할 일 관리 도구"
)]
pub struct Cli {
    /// 저장 폴더 (없으면 환경 변수 TOOKTAK_STORE)
    #[arg(long, global = true, env = "TOOKTAK_STORE", value_name = "경로")]
    pub store: Option<PathBuf>,

    /// 결과를 JSON으로 출력
    #[arg(long, global = true)]
    pub json: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// 할 일을 등록
    Add {
        /// 제목
        title: String,
        /// 상세
        #[arg(long, value_name = "글")]
        detail: Option<String>,
        /// 순서 (없으면 맨 뒤)
        #[arg(long, value_name = "n")]
        order: Option<u32>,
        /// 마감일 (예: 2026-12-10, "2026-12-10 18:00", today, tomorrow)
        #[arg(long, value_name = "날짜")]
        due: Option<String>,
        /// 상태 (inbox, todo, doing, done, cancelled)
        #[arg(long, value_name = "상태")]
        status: Option<String>,
        /// 원문 링크 (여러 번 지정 가능)
        #[arg(long, value_name = "주소")]
        link: Vec<String>,
        /// 첨부 파일 (여러 번 지정 가능)
        #[arg(long, value_name = "파일")]
        attach: Vec<PathBuf>,
        /// 원문 텍스트
        #[arg(long, value_name = "글", conflicts_with = "source_file")]
        source_text: Option<String>,
        /// 원문 텍스트를 파일에서 읽음 (-는 표준 입력)
        #[arg(long, value_name = "파일")]
        source_file: Option<PathBuf>,
    },
    /// 할 일 목록을 조회
    List {
        /// 상태로 거름 (여러 번 지정 가능)
        #[arg(long, value_name = "상태")]
        status: Vec<String>,
        /// 마감 기한으로 거름 (today, week, overdue)
        #[arg(long, value_name = "조건")]
        due: Option<String>,
        /// 끝난 할 일까지 모두 보여 줌
        #[arg(long)]
        all: bool,
        /// 제목에 이 글이 들어 있는 할 일만 보여 줌
        #[arg(long, value_name = "글")]
        search: Option<String>,
    },
    /// 할 일 하나의 모든 항목을 조회
    Show {
        /// 번호
        id: u32,
    },
    /// 할 일을 수정
    Edit {
        /// 번호
        id: u32,
        /// 제목
        #[arg(long, value_name = "글")]
        title: Option<String>,
        /// 상세
        #[arg(long, value_name = "글")]
        detail: Option<String>,
        /// 순서
        #[arg(long, value_name = "n")]
        order: Option<u32>,
        /// 마감일
        #[arg(long, value_name = "날짜", conflicts_with = "no_due")]
        due: Option<String>,
        /// 마감일을 지움
        #[arg(long)]
        no_due: bool,
        /// 상태 (inbox, todo, doing, done, cancelled)
        #[arg(long, value_name = "상태")]
        status: Option<String>,
        /// 원문 링크 (여러 번 지정 가능)
        #[arg(long, value_name = "주소")]
        link: Vec<String>,
        /// 첨부 파일 (여러 번 지정 가능)
        #[arg(long, value_name = "파일")]
        attach: Vec<PathBuf>,
        /// 원문 텍스트
        #[arg(long, value_name = "글", conflicts_with_all = ["source_file", "no_source_text"])]
        source_text: Option<String>,
        /// 원문 텍스트를 파일에서 읽음 (-는 표준 입력)
        #[arg(long, value_name = "파일", conflicts_with = "no_source_text")]
        source_file: Option<PathBuf>,
        /// 원문 텍스트를 지움
        #[arg(long)]
        no_source_text: bool,
        /// 원문 링크를 제거 (여러 번 지정 가능)
        #[arg(long, value_name = "주소")]
        remove_link: Vec<String>,
        /// 첨부 파일을 제거 (파일 이름, 여러 번 지정 가능)
        #[arg(long, value_name = "파일 이름")]
        detach: Vec<String>,
    },
    /// 할 일을 휴지통으로 옮김
    Rm {
        /// 번호
        id: u32,
    },
    /// 휴지통의 할 일 목록을 조회
    Trash {
        /// 제목에 이 글이 들어 있는 할 일만 보여 줌
        #[arg(long, value_name = "글")]
        search: Option<String>,
    },
    /// 휴지통의 할 일을 복구
    Restore {
        /// 번호
        id: u32,
    },
    /// 휴지통의 할 일을 영구 삭제
    Purge {
        /// 번호
        id: u32,
        /// 확인 질문 없이 실행
        #[arg(long)]
        yes: bool,
    },
    /// 충돌 보관함: 쓰지 않은 사본을 조회, 되살리기, 지우기
    Conflicts {
        #[command(subcommand)]
        action: Option<ConflictAction>,
    },
    /// Google Drive와 동기화: 올리고 받은 뒤 정리함
    Sync {
        #[command(subcommand)]
        action: Option<SyncAction>,
        /// 할 동작의 수만 보여 주고 아무것도 바꾸지 않음
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum SyncAction {
    /// 저장 폴더를 Google 계정에 연결
    Connect {
        /// Drive의 폴더 이름
        #[arg(long, value_name = "이름", default_value = "Tooktak")]
        folder: String,
        /// 브라우저를 열지 않고 로그인 주소를 출력
        #[arg(long)]
        no_browser: bool,
        /// Google Drive 앱의 동기화 폴더라는 경고에 계속한다고 답함
        #[arg(long)]
        yes: bool,
        /// 시험용: Google Drive 대신 이 컴퓨터의 폴더와 동기화
        #[arg(long, value_name = "경로", hide = true)]
        local_dir: Option<PathBuf>,
    },
    /// 연결을 끊음: 토큰과 동기화 기록을 지움 (할 일 파일은 그대로 둠)
    Disconnect {
        /// 키체인의 클라이언트 값도 지움
        #[arg(long)]
        forget_client: bool,
    },
    /// 동기화 상태를 조회 (네트워크를 쓰지 않음)
    Status,
}

#[derive(Debug, Subcommand)]
pub enum ConflictAction {
    /// 사본의 내용과 지금의 할 일과 다른 항목을 조회
    Show {
        /// 항목 이름 (예: 12.1)
        name: String,
    },
    /// 사본의 내용으로 할 일을 되살림 (지금의 내용은 충돌 보관함으로 옮김)
    Restore {
        /// 항목 이름 (예: 12.1)
        name: String,
    },
    /// 사본을 지움
    Remove {
        /// 항목 이름 (예: 12.1)
        #[arg(required_unless_present = "all", conflicts_with = "all")]
        name: Option<String>,
        /// 모든 사본을 지움
        #[arg(long)]
        all: bool,
        /// 확인 질문 없이 실행
        #[arg(long)]
        yes: bool,
    },
}
