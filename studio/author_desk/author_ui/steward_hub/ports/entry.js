/* C3b5 AI 协同与全局拾取器 · 连接入口 */
(function (global) {
  'use strict';

  const impl = typeof require === 'function'
    ? require('../code/impl.js')
    : global.CFAuthorStewardHubImpl;

  const port = {
    renderDriverSelect: impl.renderDriverSelect,
    renderSessionBar: impl.renderSessionBar,
    renderFullscreenHistoryRail: impl.renderFullscreenHistoryRail,
    renderRestoreOverlay: impl.renderRestoreOverlay,
    renderAgentTimeline: impl.renderAgentTimeline,
    renderRichCard: impl.renderRichCard,
    renderSlashPalette: impl.renderSlashPalette,
    renderSdkMetaBar: impl.renderSdkMetaBar,
    renderCliPanel: impl.renderCliPanel,
    renderChatList: impl.renderChatList,
    renderComposerChips: impl.renderComposerChips,
    renderPickedSlot: impl.renderPickedSlot,
    renderAttachmentsSlot: impl.renderAttachmentsSlot,
    createGlobalPicker: impl.createGlobalPicker
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = port;
  global.CFAuthorStewardHub = port;
})(typeof window !== 'undefined' ? window : globalThis);
