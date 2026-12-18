/* C3b2 双渠道节点检查器 · 连接入口 */
(function (global) {
  'use strict';

  const impl = typeof require === 'function'
    ? require('../code/impl.js')
    : global.CFAuthorInspectorImpl;

  const port = {
    renderRightRail: impl.renderRightRail,
    renderNodePopover: impl.renderNodePopover
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = port;
  global.CFAuthorInspector = port;
})(typeof window !== 'undefined' ? window : globalThis);
