/* C3b2 节点与边界检查器 · 连接入口（对外暴露右侧双渠道检查器、底部试跑台与独立浮层渲染端口） */
(function (global) {
  'use strict';

  const impl = typeof require === 'function'
    ? require('../code/impl.js')
    : global.CFAuthorInspectorImpl;

  const port = {
    esc: impl.esc,
    describeRef: impl.describeRef,
    extractSkinsFromXray: impl.extractSkinsFromXray,
    extractFeedsFromXray: impl.extractFeedsFromXray,
    renderRightRail: impl.renderRightRail,
    renderBottomDock: impl.renderBottomDock,
    renderModal: impl.renderModal,
    renderDraftInputs: impl.renderDraftInputs,
    renderValidationResult: impl.renderValidationResult,
    renderExportResult: impl.renderExportResult,
    renderAgentHub: impl.renderAgentHub
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = port;
  global.CFAuthorInspector = port;
})(typeof window !== 'undefined' ? window : globalThis);
