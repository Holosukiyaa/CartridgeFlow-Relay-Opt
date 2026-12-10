/* C3b3 单步试跑与契约台 · 连接入口 */
(function (global) {
  'use strict';

  const impl = typeof require === 'function'
    ? require('../code/impl.js')
    : global.CFAuthorTestDockImpl;

  const port = {
    buildContractProbeRun: impl.buildContractProbeRun,
    buildRealTrialRun: impl.buildRealTrialRun,
    extractHumanOutput: impl.extractHumanOutput,
    summarizeRealTrialForCard: impl.summarizeRealTrialForCard,
    renderRightTrialStage: impl.renderRightTrialStage,
    renderBottomDock: impl.renderBottomDock,
    renderWorkbenchModal: impl.renderWorkbenchModal,
    renderFullscreenModal: impl.renderFullscreenModal,
    bindResizer: impl.bindResizer
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = port;
  global.CFAuthorTestDock = port;
})(typeof window !== 'undefined' ? window : globalThis);
