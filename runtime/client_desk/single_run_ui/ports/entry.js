/* R5a 单次运行舞台 · 连接入口 */
(function (global) {
  'use strict';

  const impl = typeof require === 'function'
    ? require('../code/impl.js')
    : global.CFRuntimeSingleImpl;

  const port = {
    isFilePathValue: impl.isFilePathValue,
    isPreviewableInput: impl.isPreviewableInput,
    makeCopyButton: impl.makeCopyButton,
    buildInputControls: impl.buildInputControls,
    renderPresetBar: impl.renderPresetBar,
    renderSteps: impl.renderSteps
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = port;
  global.CFRuntimeSingle = port;
})(typeof window !== 'undefined' ? window : globalThis);
