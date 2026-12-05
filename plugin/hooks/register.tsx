import type { Register } from 'claude-code'

import { readConfig } from './cli'
import { clearInbox, collect, createVault } from './pasted'
import { answer, registerTools } from './tools'

export const register: Register = (on, options) => {
  const config = readConfig(options)
  // 모듈을 다시 불러오면 비워짐: 그 뒤의 핸들은 Unknown 오류로 답함.
  const vault = createVault()

  on('session.start', async ($, e, next) => {
    await registerTools($)
    await clearInbox($, config)

    return next(e)
  })

  on('prompt.submit', async ($, e, next) => {
    // 보관에 실패해도 사용자의 프롬프트는 그대로 보냄.
    const note = await collect($, vault, config, e).catch(() => undefined)

    return next(
      note === undefined ? e : { ...e, context: [...(e.context ?? []), note] },
    )
  })

  // tool.run은 정확한 이름으로만 걸리므로 도구마다 이름을 그대로 적음.
  on('tool.run', { tool: 'mcp__tooktak__list' }, ($, e) =>
    answer($, config, vault, 'list', e),
  )
  on('tool.run', { tool: 'mcp__tooktak__add' }, ($, e) =>
    answer($, config, vault, 'add', e),
  )
  on('tool.run', { tool: 'mcp__tooktak__edit' }, ($, e) =>
    answer($, config, vault, 'edit', e),
  )
}
