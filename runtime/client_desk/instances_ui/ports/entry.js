/* R5b 长期实例守护台 · 连接入口 */
(function (global) {
  'use strict';

  const impl = typeof require === 'function'
    ? require('../code/impl.js')
    : global.CFRuntimeInstancesImpl;

  const port = {
    formatTime: impl.formatTime,
    renderInstanceList: impl.renderInstanceList,
    renderStewardChips: impl.renderStewardChips,
    renderStewardReply: impl.renderStewardReply,
    renderBriefingBanner: impl.renderBriefingBanner,
    renderProposalCards: impl.renderProposalCards,
    renderStewardChatStream: impl.renderStewardChatStream,
    renderFleetWorkspace: impl.renderFleetWorkspace,
    renderEngineDriverList: impl.renderEngineDriverList,
    renderPolicyAndMemory: impl.renderPolicyAndMemory
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = port;
  global.CFRuntimeInstances = port;
})(typeof window !== 'undefined' ? window : globalThis);
