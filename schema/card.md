# relay.card/1：声明式卡带

卡带是数据，不携带宿主执行脚本。`validate` 只读文件、检查声明并返回静态依赖计划；
`valid=true` 不代表工具存在、类型兼容、已执行或可运行。固定 `execution_checked=false`。
卡带不携带本机 MCP 连接或模型配置；不支持字段投影、表达式、子图、动态分支、循环或并行执行。

## 固定结构

所有表列字段必需，固定对象拒绝额外字段。映射键不得重复。

| 位置 | 结构 / 限额 |
| --- | --- |
| 根对象 | 仅 `schema,id,title,inputs,tools,steps,outputs`；schema 必须为 `relay.card/1` |
| id | 标识符；title 为 1–256 个 Unicode 标量值 |
| inputs | 0–64 项，输入名 → `{type,required}`；required 必须为布尔值 |
| tools | 1–64 项，别名 → `{role,name}`；仅逻辑角色与真实工具名，无本机绑定 |
| steps | 1–128 项数组；每项仅 `{id,tool,args}`，id 全局唯一，tool 为已声明别名 |
| args | 0–64 项参数名 → 来源；参数名是 JSON 字符串，不另限标识符格式 |
| outputs | 1–64 项，输出名 → `{type,from}`；from 为来源 |

标识符适用于 id、输入/输出名、工具别名、role、步骤名：ASCII 字母或 `_` 起始，
后续仅 ASCII 字母、数字、`_ . -`，总长 1–64。真实工具名仅 ASCII 字母、数字、`_ . : -`，长 1–128。
type 仅为 `string,number,integer,boolean,object,array,any`，是声明而非本票运行转换规则。
`required=false` 只表示运行时允许缺少该输入；**missing 不等于显式 null**。
本票不校验运行输入、不给缺失值自动填 null，也不实现运行值转换。

来源是仅含一个键的对象：`{"input":"输入名"}`、`{"step":"步骤名"}` 或 `{"literal":任意JSON值}`。
三者互斥，不能混合或添加额外键。literal 可为 null、布尔、数字、文本、数组或对象；
其内部的 input/step/literal 键只是数据，不解释为引用，但仍受严格 JSON、总限额和隐私规则约束。
step 引用未来适配器提供的**完整 JSON 结果**，不投影子字段、不猜字段、不隐式解析文本。

## 附加语义与边界

[JSON Schema](card.schema.json) 采用 Draft 2020-12，只描述结构、名称与条目数量/长度。
它不能判定引用存在、步骤名唯一或成环，不能检测隐私，也不检查原始文件编码、重复键、
字节/深度或数字词法边界；不能用 Schema 通过冒充 CLI 校验通过。

Rust 校验器要求 input/step/tool 引用存在。仅参数的 step 引用建立依赖；允许前向引用。
每次从已就绪节点中选原数组下标最小者，输出包含全部步骤且各一次的稳定拓扑 plan；
自环、多步环均拒绝。数组位置本身不制造依赖，输出来源不额外添加执行步骤。

原始文件须为无 BOM 的 UTF-8 单个 JSON 值，根为上述对象；最大 262144 字节。
容器深度最多 32，根对象算 1，逐层对象或数组各加 1；标量不增加容器深度。
所有层级（含 literal）拒绝重复键，转义解码后同名也算重复；拒绝尾随第二值、
NaN/Infinity、非法 UTF-8 与孤立 Unicode 代理项。
整数词法常量安全范围为 `[-9007199254740991,9007199254740991]`，超界拒绝，不静默舍入；
带小数点或指数的数值按有限 f64 处理，不额外承诺十进制精度。

摘要为解析后递归按对象键排序、紧凑 UTF-8 JSON 字节的 SHA-256，格式 `sha256:` 加 64 位小写十六进制。
保留数组顺序；键顺序、空白排版不改变摘要，业务内容和数组顺序参与摘要。
这是本实现的序列化规则，**不是 RFC 8785/JCS**；不承诺任意跨语言浮点序列化等价。

## 有限隐私检测

递归检查所有对象键与字符串（含 literal）；tools 不接受 endpoint、url、headers、token、command、program 等额外字段。
对象键按 ASCII 小写且移除 `_`、`-` 后，若为 `apikey,accesstoken,token,password,secret,authorization,privatekey` 则拒绝。
字符串中的明显 `sk-` 凭据（后接至少 12 个 ASCII 字母/数字/`_ -`）、Bearer 凭据、PRIVATE KEY 块、
盘符绝对路径、UNC 路径或以 `/` 起始的本机路径也拒绝；不输出命中的值或文件绝对路径。
这些是固定、保守的有限规则，可能误拒，**不能识别一切秘密**，通过不等于安全审计或运行授权。
普通业务 URL 与描述代码/命令的自然语言不是执行入口，不会被访问、读取或执行。

## CLI 结果

`cartridgeflow-relay validate <文件>`：有效 exit 0，返回 `valid,schema,digest,plan,execution_checked`；
无效 exit 1，返回 `valid=false,error={code,path,message}`。
code 仅 `card.json/card.shape/card.limit/card.reference/card.cycle/card.private/card.io`；
path 是 `$` 开头的卡内定位（动态键可脱敏为 `*`）或根 `$`，message 为脱敏说明。
用法错误 exit 2；无参、`--help`、`--version` 保留 exit 0。校验不修改输入或业务目录。
