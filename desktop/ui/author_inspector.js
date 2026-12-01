/* C3b2 节点与边界检查器 · 连接入口（对外暴露右侧检查器与 Agent 接入中心渲染端口） */
(function (global) {
  'use strict';

  const impl = typeof require === 'function'
    ? require('../code/impl.js')
    : global.CFAuthorInspectorImpl;

  const port = {
    describeRef: impl.describeRef,
    renderNodeInspect: impl.renderNodeInspect,
    renderNodeDraftEditor: impl.renderNodeDraftEditor,
    renderDraftInputs: impl.renderDraftInputs,
    renderDraftStepsList: impl.renderDraftStepsList,
    renderValidationResult: impl.renderValidationResult,
    renderExportResult: impl.renderExportResult,
    renderAgentHub: impl.renderAgentHub
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = port;
  global.CFAuthorInspector = port;
})(typeof window !== 'undefined' ? window : globalThis);
