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
    },
    /// 할 일 하나의 모든 항목을 조회
    Show {
        /// 번호
        id: u32,
    },
}
