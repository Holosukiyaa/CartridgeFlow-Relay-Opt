/* 通用轨迹解析器：解析标准 enter/exit/error 轨迹 JSON，不依赖网络。 */
(function (global) {
  "use strict";
  const STATES = new Set(["开始", "完成", "失败"]);
  const STAGES = Object.freeze({enter: "开始", exit: "完成", error: "失败"});
  const isObject = value => value !== null && typeof value === "object" && !Array.isArray(value);
  const own = (object, key) => Object.prototype.hasOwnProperty.call(object, key);

  function normalize(root) {
    let events;
    let context = {};
    if (Array.isArray(root)) {
      events = root;
    } else if (isObject(root) && Array.isArray(root.events)) {
      events = root.events;
      context = Object.fromEntries(Object.entries(root).filter(([key]) => key !== "events"));
    } else if (isObject(root) && (own(root, "event") || own(root, "room_id") || own(root, "state") || own(root, "stage"))) {
      events = [root];
    } else {
      throw new Error("需要含 events 数组的 JSON 对象，或直接提供事件数组。");
    }
    const warnings = [];
    const normalized = events.map((event, index) => {
      if (!isObject(event)) {
        warnings.push(`第 ${index + 1} 条不是事件对象，按原始 JSON 展示。`);
        return {raw: event, roomId: "", roomName: "", state: "未标明", elapsed: null};
      }
      const roomId = typeof event.room_id === "string" ? event.room_id : "";
      const roomName = typeof event.room_name === "string" ? event.room_name : "";
      const stage = typeof event.stage === "string" ? event.stage : "";
      const state = own(event, "stage")
        ? (own(STAGES, stage) ? STAGES[stage] : stage || "未标明")
        : typeof event.state === "string" ? event.state : "未标明";
      if (own(event, "stage") && !own(STAGES, stage)) {
        warnings.push(`第 ${index + 1} 条 stage 不属于 enter / exit / error，保留原值。`);
      }
      if (own(event, "state") && !own(event, "stage") && !STATES.has(event.state)) {
        warnings.push(`第 ${index + 1} 条 state 保留原值。`);
      }
      let elapsed = null;
      if (own(event, "elapsed_ms")) {
        if (typeof event.elapsed_ms === "number" && Number.isFinite(event.elapsed_ms) && event.elapsed_ms >= 0) {
          elapsed = event.elapsed_ms;
        } else {
          warnings.push(`第 ${index + 1} 条 elapsed_ms 不是非负数，原值保留在原文中。`);
        }
      }
      return {raw: event, roomId, roomName, stage, state, elapsed};
    });
    return {context, events: normalized, warnings};
  }

  global.RoomTraceParser = Object.freeze({normalize});
  global.CFTrace = global.RoomTraceParser;
})(window);
