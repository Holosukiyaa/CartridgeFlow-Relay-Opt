/* C3 作者设计台 · 宿主 IPC 桥与离线预览样本（支持 Tauri 2 真实后端及 ?preview=1 本地浏览器直开） */
(function (global) {
  'use strict';

  const PREVIEW = new URLSearchParams(location.search).get('preview') === '1' || !global.__TAURI__;

  const PREVIEW_CARDS = {
    'ai-daily-video': {
      catalog: {
        id: 'ai-daily-video',
        title: 'AI 每日新闻短视频（4 步实战卡带）',
        digest: 'sha256:8f31c9a0e4b27d1122aa918477cf01e2b88a7d651029384756abcdef12345678',
        inputs: [
          { key: 'topic_focus', label: '今日选题聚焦', default: 'AI Agent 与端侧模型', choices: [], max_chars: 80 },
          { key: 'motion_template', label: '视觉动效模板', default: 'cyber-editorial', choices: ['cyber-editorial', 'flash-briefing', 'warm-magazine'], max_chars: 32 },
          { key: 'voice_rate', label: '旁白语速', default: '+8%', choices: ['+0%', '+8%', '+15%'], max_chars: 12 }
        ],
        outputs: [
          { label: '成片路径', pointer: '/outputs/video/mp4_path' },
          { label: '视频时长（秒）', pointer: '/outputs/video/duration_sec' }
        ]
      },
      inspect: {
        card: {
          schema: 'relay.card/1',
          id: 'ai-daily-video',
          title: 'AI 每日新闻短视频',
          inputs: {
            topic_focus: { type: 'string', required: true },
            motion_template: { type: 'string', required: true },
            voice_rate: { type: 'string', required: true }
          },
          tools: {
            fetch: { role: 'news_pipeline', name: 'fetch_ai_news' },
            script: { role: 'news_pipeline', name: 'write_video_script' },
            tts: { role: 'news_pipeline', name: 'synthesize_voice' },
            render: { role: 'news_pipeline', name: 'render_hd_video' }
          },
          steps: [
            { id: 'fetch_news', tool: 'fetch', args: { topic: { input: 'topic_focus' } } },
            { id: 'write_script', tool: 'script', args: { news: { step: 'fetch_news' }, topic: { input: 'topic_focus' } } },
            { id: 'synth_voice', tool: 'tts', args: { script: { step: 'write_script' }, rate: { input: 'voice_rate' } } },
            { id: 'render_video', tool: 'render', args: { script: { step: 'write_script' }, audio: { step: 'synth_voice' }, template: { input: 'motion_template' } } }
          ],
          outputs: {
            video: { type: 'object', from: { step: 'render_video' } }
          }
        },
        validation: {
          valid: true,
          digest: 'sha256:8f31c9a0e4b27d1122aa918477cf01e2b88a7d651029384756abcdef12345678',
          plan: ['fetch_news', 'write_script', 'synth_voice', 'render_video']
        }
      }
    },
    'print-quote': {
      catalog: {
        id: 'print-quote',
        title: 'Print quotation（印刷报价）',
        digest: 'sha256:59b4ff15994519ac9dcbf44bd5f6361d56412d8475e12a12997b22b097b66a50',
        inputs: [
          { key: 'stock', label: '纸张类型', default: 'flyer', choices: ['flyer', 'poster'], max_chars: 16 },
          { key: 'quantity', label: '印刷份数 (1..10000)', default: '100', choices: [], max_chars: 5 }
        ],
        outputs: [
          { label: 'Stock', pointer: '/outputs/quote/stock' },
          { label: 'Copies', pointer: '/outputs/quote/quantity' },
          { label: 'Total (cents)', pointer: '/outputs/quote/total_cents' },
          { label: 'Currency', pointer: '/outputs/quote/currency' }
        ]
      },
      inspect: {
        card: {
          schema: 'relay.card/1',
          id: 'print-quote',
          title: 'Print quotation',
          inputs: { stock: { type: 'string', required: true }, quantity: { type: 'string', required: true } },
          tools: { quote: { role: 'printer', name: 'quote_print' } },
          steps: [{ id: 'estimate', tool: 'quote', args: { stock: { input: 'stock' }, quantity: { input: 'quantity' } } }],
          outputs: { quote: { type: 'object', from: { step: 'estimate' } } }
        },
        validation: {
          valid: true,
          digest: 'sha256:59b4ff15994519ac9dcbf44bd5f6361d56412d8475e12a12997b22b097b66a50',
          plan: ['estimate']
        }
      }
    }
  };

  function mockValidate(draft) {
    const steps = draft?.card?.steps || [];
    if (!steps.length) return { valid: false, error: { code: 'card.steps_empty', message: '至少需要保留 1 个执行步骤' } };
    const ids = steps.map((s) => s.id);
    if (new Set(ids).size !== ids.length || ids.some((id) => !id)) {
      return { valid: false, error: { code: 'card.duplicate_step', message: '步骤 ID 不能为空且不可重复' } };
    }
    return {
      valid: true,
      digest: 'sha256:preview-validated-' + ids.join('-').slice(0, 18),
      plan: ids
    };
  }

  function request(payload) {
    if (PREVIEW) {
      if (payload.op === 'catalog') {
        return Promise.resolve({
          role: 'author',
          can_run: true,
          cards: Object.values(PREVIEW_CARDS).map((item) => item.catalog),
          runs: []
        });
      }
      if (payload.op === 'inspect') {
        const hit = PREVIEW_CARDS[payload.card_id] || PREVIEW_CARDS['ai-daily-video'];
        return Promise.resolve(JSON.parse(JSON.stringify(hit.inspect)));
      }
      if (payload.op === 'author_validate_draft') {
        return Promise.resolve(mockValidate(payload.draft));
      }
      if (payload.op === 'author_export_package') {
        const val = mockValidate(payload.draft);
        if (!val.valid) return Promise.reject({ code: val.error.code });
        const folder = payload.draft?.export_name || `${payload.draft?.card?.id || 'card'}-custom`;
        return Promise.resolve({
          folder_name: folder,
          package_digest: 'sha256:preview-pkg-verified-c2a',
          export_dir: `(离线预览模式) exports/${folder}`,
          files: ['manifest.json', 'card.json', 'README.md']
        });
      }
      return Promise.reject({ code: 'operation.denied' });
    }
    return global.__TAURI__.core.invoke('desktop_request', { request: payload });
  }

  global.CFAuthor = global.CFAuthor || {};
  global.CFAuthor.api = { PREVIEW, request };
})(window);
