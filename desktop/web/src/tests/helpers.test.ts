import assert from 'node:assert/strict'
import { test } from 'node:test'
import {
  buildAuthorTopology,
  buildInlineTrialPreview,
  buildSlotModels,
} from '../author/types.ts'
import {
  extractMemoryFacts,
  filterDeclaredInputs,
  formatProposalAction,
  formatTokens,
  formatTriggerLabel,
  formatUsd,
  humanizeNotice,
  isProducerCard,
  isVaultCuratable,
  normalizeMemoryList,
  parseEnvHealth,
  parseOutputsList,
  parseUsageRollup,
  splitPipelineDirection,
  statusInfo,
  stripDbSuffix,
} from '../runtime/types.ts'

test('supply-chain pipeline orders radar producer before brief consumer regardless of alphabetical id sort', () => {
  assert.equal(isProducerCard('ai-radar-pulse'), true)
  assert.equal(isProducerCard('news-harvester'), true)
  assert.equal(isProducerCard('viral-kernel-forge'), true)
  assert.equal(isProducerCard('ai-daily-brief'), false)
  assert.equal(isProducerCard('c2v-mechanism-studio'), false)
  assert.equal(isProducerCard('google-flow-drama'), false)

  const dir = splitPipelineDirection(['ai-daily-brief', 'ai-radar-pulse'])
  assert.deepEqual(dir.upstream, ['ai-radar-pulse'])
  assert.deepEqual(dir.downstream, ['ai-daily-brief'])
})

test('stripDbSuffix removes duplicate sqlite filename suffix', () => {
  assert.equal(stripDbSuffix('24h 雷达证据素材仓 · radar.db', 'radar.db'), '24h 雷达证据素材仓')
  assert.equal(stripDbSuffix('母版库 • arsenal.sqlite', 'arsenal.sqlite'), '母版库')
  assert.equal(stripDbSuffix('干净标题', 'radar.db'), '干净标题')
})

test('author topology deduplicates repeated upstream error message across downstream steps', () => {
  const errMsg =
    "Error executing tool crawl_viral_pool: [Errno 13] Permission denied: 'C:\\\\temp\\\\data\\\\crawl_cursor.json'"
  const { nodes, vaults } = buildAuthorTopology(
    {
      steps: [
        { id: 'crawl_viral_pool', title: '猎取候选池', args: { track: '/inputs/track_profile' } },
        { id: 'rank_items', title: '排序筛选', freedom: 'locked' },
        { id: 'forge_script', title: '逆向复刻', freedom: 'vibe' },
      ],
    },
    {
      attached_vaults: [
        { id: 'arsenal-db', title: '爆款母版库 · arsenal.db', attached_to_step: 'crawl_viral_pool' },
      ],
    },
    undefined,
    {
      crawl_viral_pool: { trial_id: 't1', ok: false, status: 'failed', error_message: errMsg },
      rank_items: { trial_id: 't2', ok: false, status: 'failed', error_message: errMsg },
      forge_script: { trial_id: 't3', ok: true, status: 'ok', output: { title: '已完成拆解' } },
    },
    null,
  )

  assert.equal(nodes[0].freedom, 'slot')
  assert.deepEqual(nodes[0].boundInputKeys, ['track_profile'])
  assert.equal(nodes[0].inlinePreview?.headline, '无法写入 crawl_cursor.json（权限受限）')
  assert.equal(nodes[0].inlinePreview?.upstreamErrorFromStep, undefined)

  assert.equal(nodes[1].freedom, 'locked')
  assert.equal(nodes[1].inlinePreview?.upstreamErrorFromStep, '01')

  assert.equal(nodes[2].freedom, 'vibe')
  assert.equal(nodes[2].inlinePreview?.isError, false)

  assert.equal(vaults.length, 1)
  assert.equal(vaults[0].title, '爆款母版库')
  assert.equal(vaults[0].badge, 'arsenal.db')
  assert.equal(vaults[0].kind, 'datastore')
})

test('slot models strip verbose prefixes and parentheses into concise shortLabel', () => {
  const slots = buildSlotModels(
    {
      id: 'viral-kernel-forge',
      inputs: [
        { key: 'min_kernel_score', label: 'Decision 2 作品复刻价值最低分（建议 7.6）', default: '7.6' },
      ],
    },
    null,
    null,
    {},
  )
  assert.equal(slots.min_kernel_score.shortLabel, '最低入选分')
  assert.equal(slots.min_kernel_score.value, '7.6')
})

test('inline trial preview classifies errors and media artifacts cleanly', () => {
  const timeoutPrev = buildInlineTrialPreview({
    trial_id: 't-timeout',
    ok: false,
    error_message: 'request timed out after 30s',
  })
  assert.equal(timeoutPrev.headline, '外部接口请求超时，可重试或交给 AI 排查')

  const authPrev = buildInlineTrialPreview({
    trial_id: 't-auth',
    ok: false,
    error_message: 'HTTP 401 unauthorized api_key missing',
  })
  assert.equal(authPrev.headline, '接口凭证未生效或额度不足，点开查看')

  const mediaPrev = buildInlineTrialPreview({
    trial_id: 't-media',
    ok: true,
    output: {
      title: '今日晨报第 12 期',
      cover_path: 'C:\\out\\cover.png',
      video_path: 'C:\\out\\final.mp4',
    },
  })
  assert.equal(mediaPrev.headline, '今日晨报第 12 期')
  assert.equal(mediaPrev.thumbPath, 'C:\\out\\cover.png')
  assert.equal(mediaPrev.videoPath, 'C:\\out\\final.mp4')
  assert.equal(mediaPrev.artifactCount, 2)
})

test('runtime formatters, humanizeNotice, statusInfo, and parseOutputsList behave as expected', () => {
  assert.equal(humanizeNotice('任务（inst-abc123）状态：succeeded'), '任务已完成，请查看提醒')
  assert.equal(formatTriggerLabel({ kind: 'interval', interval_secs: 1800 }), '每 30 分钟')
  assert.equal(formatTriggerLabel({ kind: 'daily_at', daily_time: '07:30' }), '每天 07:30')
  assert.equal(formatTokens(1500), '1.5k')
  assert.equal(formatUsd(0.0042), '$0.0042')

  assert.equal(
    statusInfo({
      id: 'i1',
      name: 'n',
      card_id: 'c',
      status: 'active',
      trigger: { kind: 'manual' },
      active_inputs: {},
      has_active_briefing: true,
    }).key,
    'attention',
  )

  const parsed = parseOutputsList([
    { label: '标题', value: '深夜便利店奇闻' },
    { label: '截图', value: 'C:\\out\\shot.png' },
    { label: '封面图', value: 'C:\\out\\cover.jpg' },
    { label: '成片', value: 'C:\\out\\ep1.mp4' },
  ])
  assert.equal(parsed.headline, '深夜便利店奇闻')
  assert.equal(parsed.coverImage, 'C:\\out\\cover.jpg')
  assert.equal(parsed.videos.length, 1)
})

test('normalizeMemoryList and extractMemoryFacts handle InstanceMemory object and raw arrays', () => {
  const memObj = {
    schema: 'relay.instance-memory/1',
    instance_id: 'inst-1',
    rounds: [
      { round_id: 'r1', status: 'succeeded', timestamp_epoch: 100 },
      { round_id: 'r2', status: 'failed', timestamp_epoch: 300 },
      { round_id: 'r3', status: 'succeeded', timestamp_epoch: 200 },
    ],
    facts: {
      last_reflection_summary: '最近 5 轮成功率 80%，建议调宽间隔',
      recent_success_rate_pct: 80,
    },
  }
  const rounds = normalizeMemoryList(memObj)
  assert.deepEqual(
    rounds.map((r) => r.round_id),
    ['r2', 'r3', 'r1'],
  )
  const facts = extractMemoryFacts(memObj)
  assert.equal(facts.last_reflection_summary, '最近 5 轮成功率 80%，建议调宽间隔')

  const fromArray = normalizeMemoryList([{ round_id: 'a1', timestamp_epoch: 50 }])
  assert.equal(fromArray.length, 1)
  assert.equal(fromArray[0].round_id, 'a1')
  assert.deepEqual(extractMemoryFacts([]), {})
})

test('parseUsageRollup reads nested UsageRollup fields with legacy flat fallback', () => {
  const nested = parseUsageRollup({
    today: { total_tokens: 12400, est_cost_usd: 0.18, rounds: 4 },
    last_24h: { total_tokens: 25600, est_cost_usd: 0.35, rounds: 8 },
    last_7d: { total_tokens: 180000, est_cost_usd: 2.45, rounds: 50 },
    fleet_pct_used: 82.4,
    fleet_alert_level: 'warn',
    by_instance: [{ instance_id: 'inst-1', instance_name: '晨报', today_tokens: 12400 }],
    by_provider: [{ name: 'deepseek', last_7d_tokens: 180000, last_7d_cost_usd: 2.45 }],
  })
  assert.equal(nested.todayTokens, 12400)
  assert.equal(nested.todayCostUsd, 0.18)
  assert.equal(nested.todayRounds, 4)
  assert.equal(nested.tokens24h, 25600)
  assert.equal(nested.cost24hUsd, 0.35)
  assert.equal(nested.tokens7d, 180000)
  assert.equal(nested.cost7dUsd, 2.45)
  assert.equal(nested.fleetPctUsed, 82.4)
  assert.equal(nested.fleetAlertLevel, 'warn')
  assert.equal(nested.byInstance.length, 1)
  assert.equal(nested.byProvider.length, 1)

  const legacy = parseUsageRollup({
    today_tokens: 900,
    today_cost_usd: 0.01,
    tokens_24h: 1900,
    cost_24h_usd: 0.02,
    tokens_7d: 9900,
    cost_7d_usd: 0.12,
  })
  assert.equal(legacy.todayTokens, 900)
  assert.equal(legacy.tokens24h, 1900)
  assert.equal(legacy.tokens7d, 9900)
  assert.equal(legacy.fleetAlertLevel, 'ok')
})

test('parseEnvHealth parses backend keys, tools, all_core_ready and missing_count', () => {
  const parsed = parseEnvHealth({
    ok: true,
    all_core_ready: true,
    missing_count: 1,
    keys: [
      {
        id: 'DEEPSEEK_API_KEY',
        label: 'DeepSeek API Key',
        usage: '驱动管家',
        configured: true,
        masked: 'sk-1••••9999',
        source: 'Windows 用户环境',
      },
      {
        id: 'GEMINI_API_KEY',
        label: 'Google Gemini API Key',
        configured: false,
        masked: '',
        source: '未配置',
      },
    ],
    tools: [
      { id: 'python', label: 'Python 3 运行时', ready: true, detail: 'Python 3.12.2' },
    ],
  })
  assert.equal(parsed.allCoreReady, true)
  assert.equal(parsed.missingCount, 1)
  assert.equal(parsed.keys.length, 2)
  assert.equal(parsed.keys[0].configured, true)
  assert.equal(parsed.keys[0].masked, 'sk-1••••9999')
  assert.equal(parsed.keys[1].configured, false)
  assert.equal(parsed.tools[0].ready, true)
  assert.equal(parsed.tools[0].detail, 'Python 3.12.2')
})

test('isVaultCuratable supports is_curatable flag and object tables array', () => {
  assert.equal(
    isVaultCuratable({
      ok: true,
      is_curatable: true,
      tables: [{ name: 'news_items', count: 42 }],
    }),
    true,
  )
  assert.equal(
    isVaultCuratable({
      ok: true,
      is_curatable: false,
      tables: [{ name: 'news_items', count: 5 }],
    }),
    true,
  )
  assert.equal(
    isVaultCuratable({
      ok: true,
      is_curatable: false,
      tables: [{ name: 'viral_kernels', count: 12 }],
    }),
    false,
  )
  assert.equal(
    isVaultCuratable({
      ok: true,
      tables: ['news_items'],
    }),
    true,
  )
})

test('filterDeclaredInputs strips fixed_inputs and undeclared keys before instance_update_inputs', () => {
  const card = {
    inputs: [
      { key: 'topic', label: '选题', default: 'ai', choices: [], max_chars: 100 },
      { key: 'style', label: '风格', default: 'calm', choices: ['calm', 'sharp'], max_chars: 20 },
    ],
  }
  const filtered = filterDeclaredInputs(
    {
      topic: 'chip',
      style: 'sharp',
      fixed_secret_channel: 'prod',
      removed_old_input: 'legacy',
    },
    card,
  )
  assert.deepEqual(filtered, { topic: 'chip', style: 'sharp' })
  assert.deepEqual(filterDeclaredInputs({ a: '1' }, undefined), {})
})

test('formatProposalAction safely stringifies object StewardAction without throwing', () => {
  assert.equal(formatProposalAction('pause_instance'), 'pause_instance')
  assert.equal(
    formatProposalAction({ action: 'update_trigger_schedule', trigger_kind: 'interval', interval_secs: 1800 }),
    '{"action":"update_trigger_schedule","trigger_kind":"interval","interval_secs":1800}',
  )
  assert.equal(formatProposalAction(undefined), '')
})

test('parseOutputsList extracts nested screenshot arrays, markdown docs, and structured collections without [object Object]', () => {
  const parsed = parseOutputsList([
    { label: '本轮状态摘要', value: '扫描 8 个信源，新入库 7 条｜头号焦点：NVIDIA/NOCA' },
    { label: '头号实拍封面', value: '/srv/cf-relay/data/evidence/cl-1/page_shot.png' },
    { label: '本轮情报简报', value: '/srv/cf-relay/data/evidence/rounds/round_1.md' },
    {
      label: '本轮实拍图集',
      value: [
        '/srv/cf-relay/data/evidence/cl-1/page_shot.png',
        '/srv/cf-relay/data/evidence/cl-2/fig1.png',
      ],
    },
    {
      label: '本轮抓回重点',
      value: [
        {
          headline: 'NVIDIA/NOCA',
          source: 'GitHub Trending',
          heat_score: 95.7,
          screenshots: ['/srv/cf-relay/data/evidence/cl-2/fig1.png'],
        },
      ],
    },
    { label: '数据库路径', value: '/srv/cf-relay/data/news.db' },
  ])
  assert.equal(parsed.coverImage, '/srv/cf-relay/data/evidence/cl-1/page_shot.png')
  assert.equal(parsed.images.length, 2)
  assert.equal(parsed.docs.length, 1)
  assert.equal(parsed.collections.length, 1)
  assert.equal(parsed.collections[0].items.length, 1)
  assert.equal(parsed.scalars.some((s) => s.value.includes('[object Object]')), false)
})
