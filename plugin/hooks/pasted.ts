import type { CliHost, Config } from './cli'

/** 보관과 임시 파일에 필요한 `$`의 일부. 테스트에서는 이 모양의 가짜를 넘김. */
export type PastedHost = CliHost & {
  fs: {
    write: (path: string, data: { base64: string }) => Promise<unknown>
    remove: (path: string) => Promise<unknown>
    stat: (path: string) => Promise<{ size: number }>
    list: (path: string) => Promise<readonly { name: string; kind: string }[]>
  }
  prompt: {
    media: (args: { id: string; offset?: number }) => Promise<{
      base64?: string
      mediaType?: string
      next?: number
    }>
  }
}

/** 사용자가 보낸 글. 원문 텍스트로 쓰도록 고치지 않고 보관함. */
export type PastedPrompt = { handle: string; text: string }

/** 사용자가 붙여 넣은 이미지. 도구가 요청할 때만 파일로 씀. */
export type PastedImage = {
  handle: string
  filename: string
  mediaType: string
  base64: string
}

/** 모듈의 메모리에만 두는 보관함. 디스크에 쓰지 않음. */
export type Vault = {
  prompts: PastedPrompt[]
  images: PastedImage[]
  promptCount: number
  imageCount: number
}

const KEEP = 10
const INBOX = '.tooktak-inbox'
const DAYS = ['월요일', '화요일', '수요일', '목요일', '금요일', '토요일', '일요일']
const EXTENSIONS: Readonly<Record<string, string>> = {
  'image/png': 'png',
  'image/jpeg': 'jpg',
  'image/gif': 'gif',
  'image/webp': 'webp',
}

export const createVault = (): Vault => ({
  prompts: [],
  images: [],
  promptCount: 0,
  imageCount: 0,
})

export const isPromptHandle = (value: string): boolean =>
  /^prompt:\d+$/.test(value)

export const isImageHandle = (value: string): boolean =>
  /^pasted:\d+$/.test(value)

export const keepPrompt = (vault: Vault, text: string): string => {
  vault.promptCount += 1
  const handle = `prompt:${vault.promptCount}`
  vault.prompts = [...vault.prompts, { handle, text }].slice(-KEEP)

  return handle
}

// 경로 구분자를 떼어 내 저장 폴더 밖의 이름이 되지 않게 함.
const baseName = (filename: string): string =>
  (filename.split(/[\\/]/).pop() ?? '').trim()

export const keepImage = (
  vault: Vault,
  image: { mediaType: string; base64: string; filename?: string },
): string => {
  vault.imageCount += 1
  const handle = `pasted:${vault.imageCount}`
  const extension = EXTENSIONS[image.mediaType] ?? 'bin'
  const given = baseName(image.filename ?? '')
  const filename =
    given === '' || given === '.' || given === '..'
      ? `capture-${vault.imageCount}.${extension}`
      : given
  vault.images = [
    ...vault.images,
    { handle, filename, mediaType: image.mediaType, base64: image.base64 },
  ].slice(-KEEP)

  return handle
}

export const findPrompt = (
  vault: Vault,
  handle: string,
): PastedPrompt | undefined => vault.prompts.find(one => one.handle === handle)

export const findImage = (
  vault: Vault,
  handle: string,
): PastedImage | undefined => vault.images.find(one => one.handle === handle)

const inboxDir = (config: Config): string =>
  `${config.store.replace(/\/+$/, '')}/${INBOX}`

const byteLength = (base64: string): number =>
  Math.floor((base64.length * 3) / 4) - (base64.match(/=+$/)?.[0].length ?? 0)

/**
 * 이미지를 `<저장 폴더>/.tooktak-inbox/<n>/<이름>`에 쓰고 그 경로를 돌려줌.
 * 쓴 파일의 크기가 이미지와 다르면 실패로 봄: 바이트 쓰기를 지원하지 않는
 * 이전 버전의 Claude Code에서 깨진 파일을 첨부하지 않기 위함.
 */
export async function writeInbox(
  $: PastedHost,
  config: Config,
  image: PastedImage,
): Promise<string> {
  const path = `${inboxDir(config)}/${image.handle.slice('pasted:'.length)}/${image.filename}`
  await $.fs.write(path, { base64: image.base64 })
  const { size } = await $.fs.stat(path)
  if (size !== byteLength(image.base64)) {
    throw new Error(`쓴 파일의 크기가 다름 (${size}바이트)`)
  }

  return path
}

/** `writeInbox`가 쓴 파일과 빈 폴더를 지움. 지우지 못해도 실패로 보지 않음. */
export async function removeInbox(
  $: PastedHost,
  paths: readonly string[],
): Promise<void> {
  for (const path of paths) {
    const dir = path.slice(0, path.lastIndexOf('/'))
    // 파일, 그 폴더, 비어 있으면 .tooktak-inbox까지 차례로 지움.
    for (const target of [path, dir, dir.slice(0, dir.lastIndexOf('/'))]) {
      try {
        await $.fs.remove(target)
      } catch {
        // 남은 파일은 다음 세션을 시작할 때 지움.
      }
    }
  }
}

/** 이전 세션이 남긴 임시 파일을 지움. */
export async function clearInbox(
  $: PastedHost,
  config: Config,
): Promise<void> {
  if (config.store === '') return

  const dir = inboxDir(config)
  try {
    if (!(await $.fs.exists(dir))) return
    for (const entry of await $.fs.list(dir)) {
      const path = `${dir}/${entry.name}`
      if (entry.kind === 'dir') {
        await removeInbox(
          $,
          (await $.fs.list(path)).map(inner => `${path}/${inner.name}`),
        )
      } else {
        await $.fs.remove(path)
      }
    }
  } catch {
    // 정리는 다음 세션에서 다시 시도함.
  }
}

async function readImage(
  $: PastedHost,
  id: string,
): Promise<{ mediaType: string; base64: string } | undefined> {
  let base64 = ''
  let mediaType = ''
  let offset: number | undefined
  for (;;) {
    const slice = await $.prompt.media(offset === undefined ? { id } : { id, offset })
    if (typeof slice.base64 !== 'string') return undefined
    base64 += slice.base64
    mediaType = slice.mediaType ?? mediaType
    if (slice.next === undefined) return { mediaType, base64 }
    offset = slice.next
  }
}

// 모듈의 환경에는 현지 시간대가 보장되지 않으므로 사용자 컴퓨터의 date에 물음.
async function today($: PastedHost): Promise<string | undefined> {
  try {
    const ran = await $.process.run(['date', '+%Y-%m-%d %u'])
    const [date, day] = ran.stdout.trim().split(' ')
    const name = DAYS[Number(day) - 1]

    return ran.exitCode === 0 && date !== undefined && name !== undefined
      ? `${date} (${name})`
      : undefined
  } catch {
    return undefined
  }
}

type Submitted = {
  text: string
  command?: unknown
  isMeta?: true
  attachments?: readonly {
    type: string
    mediaType?: string
    filename?: string
    id?: string
  }[]
}

/**
 * 보낸 글과 붙여 넣은 이미지를 보관하고, Claude에게 알려 줄 안내 문장을 돌려줌.
 * 저장 폴더를 지정하지 않았거나 슬래시 명령이면 아무것도 하지 않음.
 */
export async function collect(
  $: PastedHost,
  vault: Vault,
  config: Config,
  e: Submitted,
): Promise<string | undefined> {
  if (config.store === '' || e.command !== undefined || e.isMeta === true) {
    return undefined
  }

  const prompt = keepPrompt(vault, e.text)
  const images: string[] = []
  for (const item of e.attachments ?? []) {
    if (item.type !== 'image' || item.id === undefined) continue
    const read = await readImage($, item.id).catch(() => undefined)
    if (read === undefined) continue
    const handle = keepImage(
      vault,
      item.filename === undefined ? read : { ...read, filename: item.filename },
    )
    images.push(`${handle} (${read.mediaType})`)
  }

  const date = await today($)
  const lines = [
    date === undefined ? '[tooktak]' : `[tooktak] 오늘 날짜: ${date}.`,
    `이 프롬프트의 글 전체를 ${prompt} 으로 보관함.`,
    images.length === 0
      ? ''
      : `이 프롬프트에 붙은 이미지: ${images.join(', ')}.`,
    `이 내용을 할 일로 등록할 때는 mcp__tooktak__add 의 source_text 에 "${prompt}" 을${
      images.length === 0 ? '' : ', attach 에 이미지의 핸들을'
    } 넣음.`,
  ]

  return lines.filter(line => line !== '').join(' ')
}
