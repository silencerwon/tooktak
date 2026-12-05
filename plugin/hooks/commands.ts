import type { EngineInterface } from 'claude-code'

import { STORE_COMMAND } from './cli'
import type { Config } from './cli'
import { markOpen } from './state'

export const PANE = 'tooktak'
export const PANE_TITLE = 'Tooktak'

/** 플러그인 설정의 "저장 폴더" 항목: `<플러그인>.<항목>`. */
export const STORE_KEY = 'tooktak.store'

const CREATE = '만들기'
const CANCEL = '취소'

const USAGE = [
  '사용법:',
  '/tooktak: 할 일 패널을 엽니다.',
  '/tooktak store: 지금 지정된 저장 폴더를 알려 줍니다.',
  `${STORE_COMMAND}: 저장 폴더를 지정합니다.`,
].join('\n')

export async function registerCommands($: EngineInterface): Promise<void> {
  await $.command.register({
    name: 'tooktak',
    description: 'Tooktak 할 일 패널을 열거나 저장 폴더를 지정함',
    argumentHint: '[store <경로>]',
  })
}

/** `/tooktak`: 목록을 읽고 패널을 엶. */
export async function openPanel(
  $: EngineInterface,
  config: Config,
): Promise<{ text: string }> {
  await markOpen($, config)
  const opened = await $.ui.open({ id: PANE, title: PANE_TITLE })

  return {
    text: opened.isPlaced
      ? 'Tooktak 패널을 열었습니다.'
      : 'Tooktak 패널을 이 화면에서는 열 수 없습니다.',
  }
}

/** 경로를 풀 때 기준으로 삼는 폴더. 모르는 것은 `undefined`. */
export type Place = { home?: string; cwd?: string }

const unquote = (raw: string): string => {
  const text = raw.trim()
  const first = text[0]
  const quoted =
    text.length >= 2 && (first === '"' || first === "'") && text.endsWith(first)

  return quoted ? text.slice(1, -1).trim() : text
}

/**
 * 사용자가 입력한 경로를 절대 경로로 바꿈: `~`는 홈 폴더, 상대 경로는 세션의
 * 작업 폴더를 기준으로 풂. 기준 폴더를 모르면 `undefined`.
 */
export const resolvePath = (raw: string, at: Place): string | undefined => {
  const text = unquote(raw)
  if (text === '') return undefined

  let full: string
  if (text === '~' || text.startsWith('~/')) {
    if (at.home === undefined || at.home === '') return undefined
    full = `${at.home}/${text.slice(1)}`
  } else if (text.startsWith('/')) {
    full = text
  } else {
    if (at.cwd === undefined || at.cwd === '') return undefined
    full = `${at.cwd}/${text}`
  }

  const parts: string[] = []
  for (const part of full.split('/')) {
    if (part === '' || part === '.') continue
    if (part === '..') parts.pop()
    else parts.push(part)
  }

  return `/${parts.join('/')}`
}

async function showStore(
  $: EngineInterface,
  config: Config,
): Promise<{ text: string }> {
  if (config.store === '') {
    return {
      text: `저장 폴더를 지정하지 않았습니다. ${STORE_COMMAND}로 지정하십시오.`,
    }
  }
  const exists = await $.fs.exists(config.store)

  return {
    text: exists
      ? `저장 폴더: ${config.store}`
      : `저장 폴더: ${config.store}\n이 폴더를 찾을 수 없습니다. 폴더가 있는지 확인하거나 ${STORE_COMMAND}로 다시 지정하십시오.`,
  }
}

async function setStore(
  $: EngineInterface,
  raw: string,
): Promise<{ text: string }> {
  const home = await $.env.get('HOME').catch(() => undefined)
  const cwd = await $.session.cwd().catch(() => undefined)
  const path = resolvePath(raw, { home, cwd })
  if (path === undefined) {
    return {
      text: `경로를 절대 경로로 바꾸지 못했습니다: ${raw}\n/로 시작하는 절대 경로를 넣으십시오.`,
    }
  }

  if (!(await $.fs.exists(path))) {
    // 묻지 않고는 폴더를 만들지 않음. 물을 사람이 없으면 거절로 봄.
    const answer = await $.ui
      .ask(`${path} 폴더가 없습니다. 새로 만들까요?`, {
        options: [CREATE, CANCEL],
        header: '저장 폴더',
      })
      .catch(() => CANCEL)
    if (answer !== CREATE) {
      return {
        text: `저장 폴더를 지정하지 않았습니다. ${path} 폴더가 없고, 만들지 않았습니다.`,
      }
    }

    const made = await $.process
      .run(['mkdir', '-p', path])
      .catch(() => undefined)
    if (made === undefined || made.exitCode !== 0) {
      const why = made === undefined ? '' : `: ${made.stderr.trim()}`

      return {
        text: `저장 폴더를 지정하지 않았습니다. ${path} 폴더를 만들지 못했습니다${why}`,
      }
    }
  }

  const manual = `플러그인 설정의 "저장 폴더"에 ${path}를 직접 넣으십시오.`
  try {
    const set = await $.config.set({ key: STORE_KEY, value: path })
    if (set.deny !== undefined) {
      return { text: `설정을 저장하지 못했습니다: ${set.deny}\n${manual}` }
    }
  } catch (err) {
    const why = err instanceof Error ? err.message : String(err)

    return { text: `설정을 저장하지 못했습니다: ${why}\n${manual}` }
  }

  return { text: `저장 폴더를 지정했습니다: ${path}` }
}

/** `/tooktak [store [경로]]`를 처리함. */
export async function runCommand(
  $: EngineInterface,
  config: Config,
  args: string,
): Promise<{ text: string }> {
  const text = args.trim()
  if (text === '') return openPanel($, config)

  const name = text.split(/\s+/, 1)[0] ?? ''
  if (name !== 'store') return { text: USAGE }

  const rest = text.slice(name.length).trim()

  return rest === '' ? showStore($, config) : setStore($, rest)
}
