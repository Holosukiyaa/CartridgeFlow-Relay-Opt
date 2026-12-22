import assert from 'node:assert/strict'
import { test } from 'node:test'
import {
  buildAuthorTopology,
  buildInlineTrialPreview,
  buildSlotModels,
} from '../author/types.ts'
import {
  formatTokens,
  formatTriggerLabel,
  formatUsd,
  humanizeNotice,
  isProducerCard,
  parseOutputsList,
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
