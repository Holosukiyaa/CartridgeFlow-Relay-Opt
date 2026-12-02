/* C3b2 节点与边界检查器 · 连接入口（对外暴露节点原地展开渲染与右侧交付/AI 助手面板端口） */
(function (global) {
  'use strict';

  const impl = typeof require === 'function'
    ? require('../code/impl.js')
    : global.CFAuthorInspectorImpl;

  const port = {
    describeRef: impl.describeRef,
    renderNodeExpanded: impl.renderNodeExpanded,
    renderDraftInputs: impl.renderDraftInputs,
    renderValidationResult: impl.renderValidationResult,
    renderExportResult: impl.renderExportResult,
    renderAgentHub: impl.renderAgentHub
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = port;
  global.CFAuthorInspector = port;
})(typeof window !== 'undefined' ? window : globalThis);
