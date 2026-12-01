# 运行记录库（R3a）

这间房负责把每一笔运行单的卡带副本、步骤结果和最终输出封存进 `runs/<request_id>/record.json`。

```
reserve 预订目录 ─▶ 跑完步骤 ─▶ 先抢 CommitFence 栅栏 ─▶ 写 record.tmp 刷盘 ─▶ 无覆盖原子改名 record.json
```

这里专门修掉了原版的一个并发毛病（F1）：现在一定要先拿到 `CommitFence` 提交许可，才会动手创建 `record.tmp`。如果发布前一刻被取消，直接干净退出，绝不留下孤儿临时文件，也不会错报成磁盘故障。

以后每次读取历史记录时，都会连同卡带摘要和关联产物一起复验，哪怕磁盘被篡改了一个字节也会当场报 `record.integrity`。
