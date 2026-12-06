import type { Register } from 'claude-code'

import { readConfig } from './cli'
import { PANE, registerCommands, runCommand } from './commands'
import { TABLE, renderPanel } from './panel'
import { clearInbox, collect, createVault } from './pasted'
import {
  SYNC_MS,
  SYNC_START_MS,
  TICK_MS,
  handleMessage,
  refreshIfOpen,
  syncIfConnected,
} from './state'
import { answer, registerTools } from './tools'

export const register: Register = (on, options) => {
  const config = readConfig(options)
  // 모듈을 다시 불러오면 비워짐: 그 뒤의 핸들은 Unknown 오류로 답함.
  const vault = createVault()

  on('session.start', async ($, e, next) => {
    await registerTools($)
    await clearInbox($, config)
    // 패널을 연 세션에서만 실제로 읽음. 타이머는 모듈을 다시 불러오면 새로 걸림.
    $.clock.every(TICK_MS, () => refreshIfOpen($, config))
    // 휴대폰에서 바꾼 내용을 명령 없이 받아 옴. 실패해도 패널과 도구는 그대로 동작함.
    const sync = () => syncIfConnected($, config).catch(() => undefined)
    $.clock.after(SYNC_START_MS, sync)
    $.clock.every(SYNC_MS, sync)
    // 명령 이름이 거부되어도 도구와 주기적인 읽기는 동작하도록 마지막에 등록함.
    await registerCommands($)

    return next(e)
  })

  on('prompt.submit', async ($, e, next) => {
    // 보관에 실패해도 사용자의 프롬프트는 그대로 보냄.
    const note = await collect($, vault, config, e).catch(() => undefined)

    return next(
      note === undefined ? e : { ...e, context: [...(e.context ?? []), note] },
    )
  })

  on('command.run', { command: 'tooktak' }, ($, e) =>
    runCommand($, config, e.args),
  )

  on('ui.render', { component: 'Pane', requestId: PANE }, ($, e) =>
    renderPanel($, e, config),
  )

  // 표를 그리는 화면 모듈이 보낸 상태 변경, 순서 변경, 상세 보기.
  on('ui.message', async ($, e, next) => {
    if (e.requestId !== PANE || e.element !== TABLE) return next(e)
    await handleMessage($, config, e.data)

    return {}
  })

  // tool.run은 정확한 이름으로만 걸리므로 도구마다 이름을 그대로 적음.
  on('tool.run', { tool: 'mcp__tooktak__list' }, ($, e) =>
    answer($, config, vault, 'list', e),
  )
  on('tool.run', { tool: 'mcp__tooktak__add' }, async ($, e) => {
    const ran = await answer($, config, vault, 'add', e)
    await refreshIfOpen($, config)

    return ran
  })
  on('tool.run', { tool: 'mcp__tooktak__edit' }, async ($, e) => {
    const ran = await answer($, config, vault, 'edit', e)
    await refreshIfOpen($, config)

    return ran
  })
  on('tool.run', { tool: 'mcp__tooktak__show' }, ($, e) =>
    answer($, config, vault, 'show', e),
  )
  on('tool.run', { tool: 'mcp__tooktak__trash' }, ($, e) =>
    answer($, config, vault, 'trash', e),
  )
  on('tool.run', { tool: 'mcp__tooktak__remove' }, async ($, e) => {
    const ran = await answer($, config, vault, 'remove', e)
    await refreshIfOpen($, config)

    return ran
  })
  on('tool.run', { tool: 'mcp__tooktak__restore' }, async ($, e) => {
    const ran = await answer($, config, vault, 'restore', e)
    await refreshIfOpen($, config)

    return ran
  })
}
