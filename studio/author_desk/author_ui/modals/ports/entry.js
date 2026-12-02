/* C3b4 版本分支与独立浮层 · 连接入口 */
(function (global) {
  'use strict';

  const impl = typeof require === 'function'
    ? require('../code/impl.js')
    : global.CFAuthorModalsImpl;

  const port = {
    buildModalHead: impl.buildModalHead,
    renderModal: impl.renderModal,
    renderValidationResult: impl.renderValidationResult,
    renderExportResult: impl.renderExportResult,
    renderAgentHub: impl.renderAgentHub
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = port;
  global.CFAuthorModals = port;
})(typeof window !== 'undefined' ? window : globalThis);
