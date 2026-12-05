import type { EngineInterface } from 'claude-code'

import type { Config } from './cli'
import { markOpen } from './state'

export const PANE = 'tooktak'
export const PANE_TITLE = 'Tooktak'

export async function registerCommands($: EngineInterface): Promise<void> {
  await $.command.register({
    name: 'tooktak',
    description: 'Tooktak 할 일 패널을 엶',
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
