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
    renderLivePreview: impl.renderLivePreview,
    renderCartShelf: impl.renderCartShelf,
    renderRunShelf: impl.renderRunShelf,
    renderSteps: impl.renderSteps,
    renderOutputs: impl.renderOutputs,
    renderActivityFeed: impl.renderActivityFeed,
    renderHelperChat: impl.renderHelperChat
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = port;
  global.CFRuntimeSingle = port;
})(typeof window !== 'undefined' ? window : globalThis);
