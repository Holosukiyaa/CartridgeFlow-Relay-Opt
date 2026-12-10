/* R5a 单次运行舞台 · 连接入口 */
(function (global) {
  'use strict';

  const impl = typeof require === 'function'
    ? require('../code/impl.js')
    : global.CFRuntimeSingleImpl;

  const port = {
    isFilePathValue: impl.isFilePathValue,
    makeCopyButton: impl.makeCopyButton,
    buildInputControls: impl.buildInputControls,
    renderLastRunGuide: impl.renderLastRunGuide,
    renderParamResultMap: impl.renderParamResultMap,
    renderLivePreview: impl.renderLivePreview,
    renderCartShelf: impl.renderCartShelf,
    renderRunShelf: impl.renderRunShelf,
    renderSteps: impl.renderSteps,
    renderOutputs: impl.renderOutputs,
    renderActivityFeed: impl.renderActivityFeed,
    renderHelperChat: impl.renderHelperChat,
    renderFlowTopology: impl.renderFlowTopology
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = port;
  global.CFRuntimeSingle = port;
})(typeof window !== 'undefined' ? window : globalThis);
