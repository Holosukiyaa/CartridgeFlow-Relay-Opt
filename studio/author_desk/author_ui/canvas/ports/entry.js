/* C3b1 蓝图自由画布 · 连接入口（对外暴露统一画布创建与布局端口） */
(function (global) {
  'use strict';

  const impl = typeof require === 'function'
    ? require('../code/impl.js')
    : global.CFAuthorCanvasImpl;

  const port = {
    computeAutoLayout: impl.computeAutoLayout,
    computeEdgeGeometry: impl.computeEdgeGeometry,
    createCanvas: impl.createCanvas
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = port;
  global.CFAuthorCanvas = port;
})(typeof window !== 'undefined' ? window : globalThis);
