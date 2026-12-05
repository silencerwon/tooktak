import type { Connection } from '../types'

/** 플러그인 설정에서 읽은 값. */
export type Config = { store: string; bin: string }

export type CliError = { kind: string; message: string }

export type CliOutcome =
  | { ok: true; data: Record<string, unknown> }
  | { ok: false; error: CliError }

/** 명령 실행에 필요한 `$`의 일부. 테스트에서는 이 모양의 가짜를 넘김. */
export type CliHost = {
  fs: { exists: (path: string) => Promise<boolean> }
  process: {
    run: (
      argv: readonly string[],
      init?: { stdin?: string },
    ) => Promise<{ exitCode: number | null; stdout: string; stderr: string }>
  }
}

const DEFAULT_BIN = 'tooktak'

const text = (value: unknown): string =>
  typeof value === 'string' ? value.trim() : ''

export const readConfig = (options: Readonly<Record<string, unknown>>): Config => ({
  store: text(options.store),
  bin: text(options.bin) === '' ? DEFAULT_BIN : text(options.bin),
})

const fail = (kind: string, message: string): CliOutcome => ({
  ok: false,
  error: { kind, message },
})

const reason = (err: unknown): string =>
  err instanceof Error ? err.message : String(err)

/** 연결되지 않은 상태 하나의 안내: 원인과 해결 방법. */
export type Guide = { cause: string; fix: string }

export const STORE_COMMAND = '/tooktak store <경로>'

/**
 * 연결 상태별 안내. 도구의 오류와 패널의 안내가 같은 문구를 씀.
 */
export const guide = (
  state: Exclude<Connection, 'ready'>,
  config: Config,
): Guide => {
  switch (state) {
    case 'not_set':
      return {
        cause: '저장 폴더를 지정하지 않음',
        fix: `대화 입력란에 ${STORE_COMMAND}를 입력해 Tooktak 저장 폴더를 지정하십시오.`,
      }
    case 'missing':
      return {
        cause: `저장 폴더를 찾을 수 없음: ${config.store}`,
        fix: `폴더가 있는지 확인하거나 ${STORE_COMMAND}로 저장 폴더를 다시 지정하십시오.`,
      }
    case 'no_cli':
      return {
        cause: `tooktak 실행 파일을 실행할 수 없음: ${config.bin}`,
        fix: 'tooktak 명령줄 도구를 설치하거나 플러그인 설정의 "tooktak 실행 파일"에 절대 경로를 넣으십시오.',
      }
  }
}

const said = ({ cause, fix }: Guide, detail = ''): string =>
  `${cause}${detail === '' ? '' : ` (${detail})`}. ${fix}`

/** 저장 폴더를 쓸 수 없으면 그 오류를, 쓸 수 있으면 `undefined`를 돌려줌. */
export async function storeProblem(
  $: CliHost,
  config: Config,
): Promise<CliError | undefined> {
  if (config.store === '') {
    return { kind: 'StoreNotSet', message: said(guide('not_set', config)) }
  }
  if (!(await $.fs.exists(config.store))) {
    return { kind: 'StoreUnavailable', message: said(guide('missing', config)) }
  }

  return undefined
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

const parse = (stdout: string, stderr: string): CliOutcome => {
  let parsed: unknown
  try {
    parsed = JSON.parse(stdout)
  } catch {
    parsed = undefined
  }
  if (isRecord(parsed) && parsed.ok === true) {
    const { ok: _ok, ...data } = parsed

    return { ok: true, data }
  }
  if (isRecord(parsed) && parsed.ok === false && isRecord(parsed.error)) {
    const { kind, message } = parsed.error

    return fail(
      typeof kind === 'string' ? kind : 'UnexpectedOutput',
      typeof message === 'string' ? message : '',
    )
  }

  const output = (stderr.trim() === '' ? stdout : stderr).trim().slice(0, 500)

  return fail('UnexpectedOutput', `tooktak의 출력을 해석할 수 없음: ${output}`)
}

/**
 * `tooktak <args>`를 `--store`와 `--json`을 붙여 실행하고 JSON 출력을 해석함.
 * `stdin`을 주면 그 글을 표준 입력으로 고치지 않고 넘김.
 */
export async function run(
  $: CliHost,
  config: Config,
  args: readonly string[],
  stdin?: string,
): Promise<CliOutcome> {
  const problem = await storeProblem($, config)
  if (problem !== undefined) return { ok: false, error: problem }

  const argv = [config.bin, '--store', config.store, '--json', ...args]
  try {
    const ran = await $.process.run(
      argv,
      stdin === undefined ? undefined : { stdin },
    )

    return parse(ran.stdout, ran.stderr)
  } catch (err) {
    return fail('CliUnavailable', said(guide('no_cli', config), reason(err)))
  }
}

export async function connection(
  $: CliHost,
  config: Config,
): Promise<Connection> {
  const problem = await storeProblem($, config)
  if (problem?.kind === 'StoreNotSet') return 'not_set'
  if (problem !== undefined) return 'missing'

  try {
    const ran = await $.process.run([config.bin, '--version'])

    return ran.exitCode === 0 ? 'ready' : 'no_cli'
  } catch {
    return 'no_cli'
  }
}

/** 실패한 명령의 오류 종류를 연결 상태로 바꿈. 연결과 무관한 오류는 `ready`. */
export const connectionOf = (outcome: CliOutcome): Connection => {
  if (outcome.ok) return 'ready'
  switch (outcome.error.kind) {
    case 'StoreNotSet':
      return 'not_set'
    case 'StoreUnavailable':
      return 'missing'
    case 'CliUnavailable':
      return 'no_cli'
    default:
      return 'ready'
  }
}
