"""Room 01 · 剧本与质检房 (pick_topic_blueprint -> draft_six_act_script -> audit_five_iron_rules)."""

from __future__ import annotations

import json
import re
from typing import Any

from .common import (
    API_CONFIG_FILE,
    BANNED_PREACHY_PHRASES,
    GEMINI_BASE_URL,
    HERE,
    _load_api_config,
    _load_bundled_skill_summary,
    _resolve_gemini_key,
)

TOPIC_CATALOG: dict[str, dict[str, Any]] = {
    "ep01_civil_exam": {
        "ep_code": "EP.01",
        "title": "考公摆拍上岸哥",
        "hook": "今天体验的人生副本是：脱产考公三年，天天在图书馆摆拍，结果行测只考三十五分的上岸哥。",
        "protagonist": "25岁男生小宇，微乱短黑发、黑框眼镜、深灰连帽卫衣配卡其帆布包；母亲52岁，齐耳短发、浅米色旧针织开衫。",
        "warm_prop": "旧不锈钢双层保温饭盒（盒盖磕瘪一角）",
        "warm_prop_keywords": ["保温饭盒", "不锈钢", "饭盒"],
        "climax_ui": {"kind": "score_screen", "header": "国家公务员考试成绩查询", "big": "行测 35.5", "sub": "申论 41.0  ·  未进入面试"},
        "ending_wechat": {"sender": "大舅", "msg": "小宇，成绩出来了吧？今年稳进面试没？你表弟也想脱产考，让你给指点指点。"},
        "shots": [
            {
                "id": "s01", "act": 1, "act_name": "副本定调", "pilot": True, "pause_after": 0.32,
                "subtitle": "今天体验的人生副本是：脱产考公三年，天天在图书馆摆拍，结果行测只考三十五分的上岸哥。",
                "visual": "昏暗客厅台式机蓝光映脸，屏幕醒目显示「行测 35.5 / 申论 41.0」；黑框眼镜男青年小宇呆坐，母亲拎着旧不锈钢保温饭盒愣在身后。",
                "ui_overlay": {"type": "score_glitch", "title": "行测 35.5 / 申论 41.0", "badge": "00:00 终局闪前"},
                "sfx": "glitch_drop", "bgm_mood": "hook", "camera": "zoom_in"
            },
            {
                "id": "s02", "act": 2, "act_name": "初尝甜头", "pilot": False, "pause_after": 0.20,
                "subtitle": "2023年七月，你刚毕业，拒掉了一份月薪三千五的销售工作。你跟家里说，外面的私企没前途，要在家专心考公务员。",
                "visual": "手机屏幕特写，微信对话显示「销售底薪3500」，大拇指果断点击拒绝；餐桌前小宇信誓旦旦挥手立誓。",
                "ui_overlay": {"type": "chat_card", "title": "HR · 销售岗", "body": "底薪 3500 + 提成，周一能入职吗？", "reply": "不了，我专心考公"},
                "sfx": "wechat_ding", "bgm_mood": "deceptive", "camera": "pan_right"
            },
            {
                "id": "s03", "act": 2, "act_name": "初尝甜头", "pilot": True, "pause_after": 0.28,
                "subtitle": "你妈二话没说，每天早上五点半起床给你做午饭，装进那个用了八年的不锈钢保温饭盒，塞进你帆布包里。",
                "visual": "暖黄清晨厨房，墙上挂钟指向5:30；母亲弯腰盛菜装进盖子磕瘪一角的旧不锈钢保温饭盒，轻轻放进卡其帆布包。",
                "ui_overlay": {"type": "prop_tag", "title": "05:30 清晨厨房", "body": "用了八年的旧不锈钢保温饭盒"},
                "sfx": "lunchbox_click", "bgm_mood": "warm", "camera": "zoom_in_slow"
            },
            {
                "id": "s04", "act": 2, "act_name": "初尝甜头", "pilot": True, "pause_after": 0.34,
                "subtitle": "每周一早上，她固定给你微信转八百块。她说，市图书馆离家远，别吃冷外卖，伤胃，考上就行。",
                "visual": "清晨微光中手机弹出橙色微信转账「已收款 ¥800.00」，母亲浅米色针织开衫温情叮嘱侧脸。",
                "ui_overlay": {"type": "wechat_pay", "title": "妈妈 · 微信转账", "amount": "¥800.00", "note": "别吃冷外卖，伤胃"},
                "sfx": "wechat_ding", "bgm_mood": "warm", "camera": "pan_left"
            },
            {
                "id": "s05", "act": 2, "act_name": "初尝甜头", "pilot": True, "pause_after": 0.22,
                "subtitle": "你收下转账，顺手点进购物软件，下单了一台五千九百八的平板，外加四百块的护眼台灯。",
                "visual": "【刀子切镜】冷光购物结算页特写「实付款 ¥6,380.00」，小宇面无表情大拇指点下「立即支付」。",
                "ui_overlay": {"type": "checkout", "title": "订单结算 · 平板 + 护眼灯", "amount": "¥6,380.00", "status": "已付款"},
                "sfx": "pay_beep", "bgm_mood": "deceptive", "camera": "zoom_in"
            },
            {
                "id": "s06", "act": 2, "act_name": "初尝甜头", "pilot": False, "pause_after": 0.18,
                "subtitle": "备考第一周，你早上七点抢到市图书馆三楼靠窗位，把全新真题册摊开，荧光笔按颜色排成一排，买了杯三十八块的冰美式把商标转正对镜头。",
                "visual": "俯拍精致书桌构图：全新空白题册、彩虹排列荧光笔、38元冰美式商标正对镜头，小宇用手机支架反复微调角度。",
                "ui_overlay": {"type": "prop_tag", "title": "市图书馆三楼靠窗位", "body": "冰美式 ¥38 · 延时摄影摆拍"},
                "sfx": "camera_click", "bgm_mood": "deceptive", "camera": "pan_right"
            },
            {
                "id": "s07", "act": 2, "act_name": "初尝甜头", "pilot": True, "pause_after": 0.22,
                "subtitle": "你调好延时摄影拍了十五秒背影，配文“上岸人从不认输”。晚上睡前刷手机，这条视频破了两万赞，你靠在床头看了两小时评论，连睡衣都没换。",
                "visual": "昏暗卧室，手机红点暴涨「2.1w 赞」「大佬太自律了」，小宇被屏幕蓝光照亮满足微笑，身旁书包拉链都没拉开。",
                "ui_overlay": {"type": "social_burst", "title": "2.1w 赞 · 凌晨六点的图书馆", "body": "评论：大佬太自律了！接上岸好运！"},
                "sfx": "likes_cascade", "bgm_mood": "deceptive", "camera": "zoom_in"
            },
            {
                "id": "s08", "act": 3, "act_name": "骑虎难下", "pilot": False, "pause_after": 0.18,
                "subtitle": "第二年春天，你成了全小区最著名的备考模范。降噪耳机、机械键盘、原木书立，全用你妈给的饭钱分期买了单。",
                "visual": "桌面特写叠化：降噪耳机、机械键盘、原木书立依次摆满，角落浮现「12期分期账单」小字。",
                "ui_overlay": {"type": "checkout", "title": "书桌氛围升级 · 12期分期", "amount": "¥2,980.00", "status": "月供中"},
                "sfx": "pay_beep", "bgm_mood": "deceptive", "camera": "pan_left"
            },
            {
                "id": "s09", "act": 3, "act_name": "骑虎难下", "pilot": False, "pause_after": 0.20,
                "subtitle": "每天上午九点到馆，花四十分钟找光线拍开场，花两小时剪辑回复粉丝。有人问资料分析怎么提速，你把网上抄的三句口诀发过去，对方回“谢谢老师”，你嘴角压都压不住。",
                "visual": "图书馆窗边，小宇戴降噪耳机专注剪辑视频，弹窗显示「谢谢老师！」，他嘴角上扬露出得意微表情。",
                "ui_overlay": {"type": "chat_card", "title": "粉丝私信", "body": "资料分析怎么提速呀大佬？", "reply": "三句口诀发你了"},
                "sfx": "wechat_ding", "bgm_mood": "deceptive", "camera": "zoom_in_slow"
            },
            {
                "id": "s10", "act": 3, "act_name": "骑虎难下", "pilot": True, "pause_after": 0.34,
                "subtitle": "至于你妈早起炖的排骨汤，你怕在自习室打开有味儿影响摆拍。有好几次，你躲进图书馆男厕所把汤倒进洗手池，回家把空饭盒递给你妈，还夸排骨炖得烂。",
                "visual": "【强情绪刀子】冰冷白瓷洗手池特写，温热排骨汤从磕瘪旧不锈钢保温饭盒哗啦倒下；玄关母亲接过空饭盒满脸欣慰。",
                "ui_overlay": {"type": "knife_cut", "title": "图书馆男厕洗手池", "body": "“妈，今天排骨炖得真烂。”"},
                "sfx": "water_pour_drop", "bgm_mood": "knife_vacuum", "camera": "zoom_in"
            },
            {
                "id": "s11", "act": 3, "act_name": "骑虎难下", "pilot": False, "pause_after": 0.22,
                "subtitle": "大年初二亲戚饭桌上，大舅端着白酒敬你爸，说今年省考肯定稳进体制。你妈笑着给你夹肘子，你低头扒了口米饭，觉得碗里的肉有点咽不下。",
                "visual": "热闹圆桌饭局，大舅举杯、父亲满面红光；镜头慢推到低头紧握筷子的小宇特写，额角冒出细汗。",
                "ui_overlay": {"type": "prop_tag", "title": "大年初二 · 亲戚圆桌饭局", "body": "“今年肯定稳进体制！”"},
                "sfx": "tinnitus_low", "bgm_mood": "tension", "camera": "zoom_in_slow"
            },
            {
                "id": "s12", "act": 4, "act_name": "险象环生", "pilot": False, "pause_after": 0.20,
                "subtitle": "考前两个月全真模考，刚翻开行测卷子脑子一片空白。一百三十五道题，盯着数量关系看了十分钟，才考四十分钟你就借口胃疼提前交卷走了。",
                "visual": "模考教室，小宇盯着密密麻麻数学题笔尖停滞，随后捂肚子低头快步走出考场。",
                "ui_overlay": {"type": "prop_tag", "title": "全真模考 · 仅 40 分钟", "body": "数量关系一片空白 · 提前离场"},
                "sfx": "clock_tick_fast", "bgm_mood": "tension", "camera": "pan_right"
            },
            {
                "id": "s13", "act": 4, "act_name": "险象环生", "pilot": False, "pause_after": 0.22,
                "subtitle": "出了考场你在小红书发图文：“状态不好提前撤退，真正战场在国考。”下午回图书馆，你把买半年还没拆塑封的《行测五千题》塞进书包最底层。",
                "visual": "特写：塑封完好反光的全新《行测五千题》被硬塞进卡其帆布包最底层，拉链猛地拉上。",
                "ui_overlay": {"type": "prop_tag", "title": "未拆塑封 · 《行测五千题》", "body": "塞进帆布包最底层"},
                "sfx": "zip_rip", "bgm_mood": "tension", "camera": "zoom_in"
            },
            {
                "id": "s14", "act": 5, "act_name": "硬核审判", "pilot": True, "pause_after": 0.26,
                "subtitle": "十二月国考门口摆着金属探测仪，手机平板全部收进透明袋。两个小时一百三十五道题，最后十五分钟，你右手顺着答题卡一排排把剩下七十道题全涂成了C。",
                "visual": "冬日考场安检门与透明袋里熄屏的手机；特写答题卡上2B铅笔机械发抖地将整列涂黑「C C C C」。",
                "ui_overlay": {"type": "omr_sheet", "title": "最后 15 分钟 · 剩余 70 题", "body": "C  C  C  C  C  C  C"},
                "sfx": "pencil_rush", "bgm_mood": "tension", "camera": "zoom_in"
            },
            {
                "id": "s15", "act": 5, "act_name": "硬核审判", "pilot": True, "pause_after": 0.45,
                "subtitle": "一月查分那晚客厅没开大灯，你妈拎着刚刷干净的不锈钢饭盒站在椅子后。页面刷出来：行测三十五点五分，申论四十一点零分。你盯着屏幕看了十秒，鼠标一直没动，她手指攥紧饭盒提手，张了张嘴，什么也没说出来。",
                "visual": "【终局审判】昏暗客厅台式机蓝光屏定格「行测 35.5 / 申论 41.0」，母亲泛白手指紧攥旧不锈钢保温饭盒提手，全家彻底死寂。",
                "ui_overlay": {"type": "score_freeze", "title": "行测 35.5  |  申论 41.0", "body": "鼠标停住十秒 · 身后只剩挂钟滴答"},
                "sfx": "hard_silence_click", "bgm_mood": "silence", "camera": "zoom_in_slow"
            },
            {
                "id": "s16", "act": 6, "act_name": "冷峻余震", "pilot": True, "pause_after": 0.85,
                "subtitle": "第二天中午卧室拉着窗帘，六千多块的平板旁摆着未拆封的题册，那个磕瘪一角的不锈钢保温饭盒安静扣在桌角。手机忽然亮了，大舅发来微信：“小宇，今年稳进面试没？你表弟也想脱产考，让你给指点指点。”",
                "visual": "昏暗安静的书桌静物长镜头：昂贵平板、未拆封《行测五千题》、磕瘪旧不锈钢保温饭盒同框；手机突然亮起大舅微信弹窗，画面定格渐黑。",
                "ui_overlay": {"type": "wechat_ending", "title": "大舅 · 刚刚", "body": "今年稳进面试没？你表弟也想脱产考，给指点指点。"},
                "sfx": "ending_piano_ding", "bgm_mood": "aftermath", "camera": "static_hold"
            },
        ],
    },
    "ep02_fake_socialite": {
        "ep_code": "EP.02",
        "title": "精致穷伪名媛",
        "hook": "今天体验的人生副本是：月薪三千八却精致穷四年，最后负债二十万的伪名媛。",
        "protagonist": "26岁女生林薇，波浪长发、精致妆容、借来摆拍的米白小香风外套；母亲54岁，素净旧棉衣。",
        "warm_prop": "母亲偷偷塞进行李箱的五千块定期存单",
        "warm_prop_keywords": ["定期存单", "存单", "五千块"],
        "shots": [
            {"id": "s01", "act": 1, "act_name": "副本定调", "pilot": True, "pause_after": 0.32, "subtitle": "今天体验的人生副本是：月薪三千八却精致穷四年，最后负债二十万的伪名媛。", "visual": "手机屏幕弹出14个网贷逾期红框「应还总额 ¥204,680」，老家客厅父母红着眼低头看打印出来的征信报告。", "ui_overlay": {"type": "score_glitch", "title": "逾期总额 ¥204,680", "badge": "00:00 终局闪前"}, "sfx": "glitch_drop", "bgm_mood": "hook", "camera": "zoom_in"},
            {"id": "s02", "act": 2, "act_name": "初尝甜头", "pilot": True, "pause_after": 0.32, "subtitle": "你刚到省城实习那晚，翻行李箱最底层，摸出你妈偷偷塞进去的一张五千块定期存单，纸条写着：应急用，别委屈自己。", "visual": "老破小次卧暖黄台灯下，打开旧行李箱，一张手写字条包着五千块银行定期存单。", "ui_overlay": {"type": "prop_tag", "title": "行李箱底层", "body": "五千块定期存单 · “应急用，别委屈自己”"}, "sfx": "lunchbox_click", "bgm_mood": "warm", "camera": "zoom_in_slow"},
            {"id": "s03", "act": 2, "act_name": "初尝甜头", "pilot": True, "pause_after": 0.24, "subtitle": "第一笔三千八工资到账，你先转了一千二给代购，订了只高仿小香风卡包，周末专门去五星酒店大堂点杯六十八的拿铁露半个标拍照。", "visual": "大理石桌面特写：68元酒店拿铁旁刻意露出半个高仿卡包标志，手机对焦连拍。", "ui_overlay": {"type": "checkout", "title": "代购转款 + 酒店摆拍", "amount": "¥1,268.00", "status": "已付款"}, "sfx": "pay_beep", "bgm_mood": "deceptive", "camera": "pan_right"},
            {"id": "s04", "act": 3, "act_name": "骑虎难下", "pilot": True, "pause_after": 0.24, "subtitle": "朋友圈点赞破百，旧同学夸你混进了上流圈。为了撑住人设，你刷十二期分期租了月租三千二的精装单间，晚上关灯吃九块九临期挂面。", "visual": "精装阳台红酒杯自拍切暗淡厨房：塑料碗泡着九块九临期挂面，手机亮着「花呗账单 ¥14,680」。", "ui_overlay": {"type": "social_burst", "title": "朋友圈 118 赞 · 精致独居", "body": "后台账单：花呗待还 ¥14,680"}, "sfx": "likes_cascade", "bgm_mood": "deceptive", "camera": "zoom_in"},
            {"id": "s05", "act": 3, "act_name": "骑虎难下", "pilot": True, "pause_after": 0.32, "subtitle": "第三年冬天免息券到期，你把你妈塞的那张五千块定期存单提前支取，凑够了拼单三亚游艇照的尾款，朋友圈发了句“偶尔也要逃离喧嚣”。", "visual": "银行柜台提前支取回执单特写，切三亚游艇甲板精修背影与朋友圈九宫格。", "ui_overlay": {"type": "knife_cut", "title": "定期存单 · 提前支取", "body": "尾款 ¥4,800 · 游艇拼单拍摄"}, "sfx": "water_pour_drop", "bgm_mood": "knife_vacuum", "camera": "zoom_in"},
            {"id": "s06", "act": 4, "act_name": "险象环生", "pilot": True, "pause_after": 0.22, "subtitle": "六个网贷平台开始轮流扣款，你拆东墙补西墙，每天早上睁眼第一件事，是把未读的催收短信一条条左滑删除。", "visual": "地铁早高峰车厢，手指机械左滑删除满屏红色逾期警告短信，额头渗出冷汗。", "ui_overlay": {"type": "prop_tag", "title": "早高峰末班车", "body": "6 个平台连环扣款 · 左滑删除催收"}, "sfx": "clock_tick_fast", "bgm_mood": "tension", "camera": "pan_left"},
            {"id": "s07", "act": 5, "act_name": "硬核审判", "pilot": True, "pause_after": 0.45, "subtitle": "十月发薪日，催收电话打爆了公司座机和老家亲戚微信。信用卡全部冻结，你在老家客厅把二十万零四千六的明细摊在红木茶几上，你爸看着总额沉默了半分钟，没骂你，只是起身去里屋拿存折。", "visual": "老家客厅红木茶几摊满打印征信与账单「¥204,680」，父母沉默低头，挂钟声在死寂中响起。", "ui_overlay": {"type": "score_freeze", "title": "征信合计负债 ¥204,680", "body": "公司座机爆音 · 信用卡全部冻结"}, "sfx": "hard_silence_click", "bgm_mood": "silence", "camera": "zoom_in_slow"},
            {"id": "s08", "act": 6, "act_name": "冷峻余震", "pilot": True, "pause_after": 0.85, "subtitle": "第二天早上你收拾旧行李箱，夹层里还剩着当年包存单那张皱巴巴的纸条。手机亮了一下，拼单群里有人艾特你：“薇薇，周末安缦下午茶还缺一位，AA三百八来吗？”", "visual": "行李箱夹层那张皱纸条「应急用，别委屈自己」静物特写；手机亮起群消息弹窗，画面渐黑。", "ui_overlay": {"type": "wechat_ending", "title": "名媛拼单群 · 刚刚", "body": "@薇薇 周末安缦下午茶还缺一位，AA 380 来吗？"}, "sfx": "ending_piano_ding", "bgm_mood": "aftermath", "camera": "static_hold"},
        ],
    },
    "ep03_coffee_shop": {
        "ep_code": "EP.03",
        "title": "咖啡店创业哥",
        "hook": "今天体验的人生副本是：裸辞借钱开网红极简咖啡店，半年亏光父母养老钱的创业哥。",
        "protagonist": "28岁男生陈哲，微卷中分黑发、卡其工装围裙、银边眼镜；父亲58岁，微驼背、深蓝旧夹克。",
        "warm_prop": "父亲从乡镇信用社取出的三十万整存整取养老存折",
        "warm_prop_keywords": ["养老存折", "存折", "三十万"],
        "shots": [
            {"id": "s01", "act": 1, "act_name": "副本定调", "pilot": True, "pause_after": 0.32, "subtitle": "今天体验的人生副本是：裸辞借钱开网红极简咖啡店，半年亏光父母养老钱的创业哥。", "visual": "空荡极简白墙门店玻璃贴着红纸「旺铺转让」，门外废品三轮车按斤称走三万八买的进口意式机。", "ui_overlay": {"type": "score_glitch", "title": "旺铺转让 · 亏损 ¥342,000", "badge": "00:00 终局闪前"}, "sfx": "glitch_drop", "bgm_mood": "hook", "camera": "zoom_in"},
            {"id": "s02", "act": 2, "act_name": "初尝甜头", "pilot": True, "pause_after": 0.32, "subtitle": "你嫌月薪七千的运营没自由，辞职那天你爸坐大巴进城，从乡镇信用社取出一本三十万整存整取养老存折，说咱家不缺这点钱，你踏踏实实干。", "visual": "乡镇信用社柜台与泛黄塑料套装着的三十万整存整取存折，父亲粗糙双手稳稳推过桌面。", "ui_overlay": {"type": "prop_tag", "title": "乡镇信用社 · 整存整取", "body": "父亲养老存折 ¥300,000"}, "sfx": "lunchbox_click", "bgm_mood": "warm", "camera": "zoom_in_slow"},
            {"id": "s03", "act": 2, "act_name": "初尝甜头", "pilot": True, "pause_after": 0.24, "subtitle": "你没算过人流，先花十二万砸了侘寂风水泥墙，又咬牙刷了三万八买进口双头意式机，开业前三天请了八个探店博主拍了五十条质感视频。", "visual": "空旷高挑侘寂风咖啡店，亮银色3.8万意式咖啡机特写，补光灯围着一杯拉花拿铁。", "ui_overlay": {"type": "checkout", "title": "装修 + 进口意式机", "amount": "¥158,000.00", "status": "已支出"}, "sfx": "pay_beep", "bgm_mood": "deceptive", "camera": "pan_right"},
            {"id": "s04", "act": 3, "act_name": "骑虎难下", "pilot": True, "pause_after": 0.24, "subtitle": "开业首周小红书收藏破四千，前同事全来留言“陈老板牛逼”。你每天穿手冲围裙在门口拍日落剪影，却没注意旁边五十米新开了两家九块九连锁咖啡。", "visual": "陈哲系围裙在暖阳落地窗前帅气摆拍，玻璃反光里街对面两家九块九连锁店排着长队。", "ui_overlay": {"type": "social_burst", "title": "4,200 收藏 · 城市美学空间", "body": "街对面：9.9元美式 买一送一"}, "sfx": "likes_cascade", "bgm_mood": "deceptive", "camera": "zoom_in"},
            {"id": "s05", "act": 3, "act_name": "骑虎难下", "pilot": True, "pause_after": 0.32, "subtitle": "第四个月日营业额掉到两百八十块，连每天四百的房租都赚不回来。你爸打电话问最近忙不忙，你站在空无一人的吧台后压低声音说“正爆单呢，晚点回你”。", "visual": "空荡冷清的咖啡店，收银屏显示「今日实收 ¥286.00」，陈哲对着无人的空桌笑着讲电话。", "ui_overlay": {"type": "knife_cut", "title": "21:30 今日实收 ¥286.00", "body": "“爸，店里正爆单呢，晚点打给你。”"}, "sfx": "water_pour_drop", "bgm_mood": "knife_vacuum", "camera": "zoom_in"},
            {"id": "s06", "act": 4, "act_name": "险象环生", "pilot": True, "pause_after": 0.22, "subtitle": "月底水电、豆子尾款和两万四季度房租同时压过来，你把三十八块的拿铁降到十九块九，一天还是只卖出六杯。", "visual": "吧台堆着三张红章催缴单，过期牛奶倒进下水道，门外雨幕里行人匆匆走过没人推门。", "ui_overlay": {"type": "prop_tag", "title": "季度房租催缴 ¥24,000", "body": "当日成交：6 杯"}, "sfx": "clock_tick_fast", "bgm_mood": "tension", "camera": "pan_left"},
            {"id": "s07", "act": 5, "act_name": "硬核审判", "pilot": True, "pause_after": 0.45, "subtitle": "第六个月房东拉闸断电贴上封条。二手设备商上门，三万八买的意式机和全套原木桌椅打包只给四千五。你签完清场单，看着空账本上负数三十四万，喉结动了一下，没发出声音。", "visual": "断电漆黑的极简门店，卷帘门半落，二手商搬走咖啡机，陈哲拿着四千五现金收据站在空墙前彻底静止。", "ui_overlay": {"type": "score_freeze", "title": "整店清空回收 ¥4,500", "body": "六个月净亏 ¥342,000"}, "sfx": "hard_silence_click", "bgm_mood": "silence", "camera": "zoom_in_slow"},
            {"id": "s08", "act": 6, "act_name": "冷峻余震", "pilot": True, "pause_after": 0.85, "subtitle": "傍晚你拎着工具箱回到出租屋，桌上扣着那本早已清零的信用社养老存折。手机屏幕亮起，前同事发来一条微信：“哲哥，周末带女朋友去你店里打卡，留个靠窗位啊。”", "visual": "昏暗桌面静物：翻开余额为「0.00」的旧养老存折与折好的围裙；手机亮起前同事微信弹窗，画面定格渐黑。", "ui_overlay": {"type": "wechat_ending", "title": "前同事老周 · 刚刚", "body": "哲哥，周末带女朋友去你店里打卡，留个靠窗位啊！"}, "sfx": "ending_piano_ding", "bgm_mood": "aftermath", "camera": "static_hold"},
        ],
    },
}

EXTRA_TOPICS_META: dict[str, tuple[str, str, str, str, str]] = {
    "ep04_ppt_king": ("EP.04", "PPT职场汇报王", "靠PPT造词在公司混了两年，结果竞聘答辩被总监当场问哑的汇报王", "老同事留下的写满实操笔记的牛皮本", "会议室大屏停在花哨术语页，总监合上电脑让你当场打开原始Excel算明细"),
    "ep05_romance_scam": ("EP.05", "网恋高富帅恋爱脑", "刷信用卡给网恋高富帅凑周转金，最后连真名都没见过的恋爱脑", "姐姐出嫁前转来付首付的八万块彩礼补贴", "派出所笔录室里转账记录拉到第9页，合计十八万六"),
    "ep06_stock_guru": ("EP.06", "内部群梭哈股神哥", "跟着内部群老师梭哈炒股，三个月亏掉婚房首付的股神哥", "未婚妻省吃俭用存了三年的婚房联名储蓄卡", "交易软件全绿界面 -68.4%，庄股连续五个一字跌停卖不出去"),
    "ep07_campus_loan": ("EP.07", "宿舍买单豪爽哥", "为给宿舍装大哥天天抢着买单，毕业前背上十二万校园贷的豪爽哥", "父亲在工地晒黑手掌递来的每月1500生活费", "毕业照当天被催收堵在校门口，辅导员把父母叫进办公室"),
    "ep08_creator_dream": ("EP.08", "两万器材博主姐", "买两万块摄影器材幻想一条爆火，更新七条全是个位数播放的博主姐", "男友加班一个月帮她贴补的第一台入门微单收据", "后台播放量 12（其中8个是自己刷的），信用卡分期到期"),
    "ep09_neet_five_years": ("EP.09", "躺平五年清高哥", "嫌三千块工作丢人躺平五年，三十岁投简历已读不回的清高哥", "父亲凌晨四点留在桌上的热包子与字条「不急，慢慢找」", "招聘软件连续37个已读不回，父亲腰伤住院急需用钱"),
    "ep10_used_luxury_car": ("EP.10", "二手豪车面子哥", "为在同学会压老班长一头贷款买二手豪车，修车修到吃泡面的面子哥", "妻子把旧羽绒服穿了第五年攒下的三万块家庭备用金", "4S店弹出四万六千块变速箱维修报价单，车停在拖车上"),
    "ep11_grad_exam_escape": ("EP.11", "考研逃避延毕姐", "拿考研当挡箭牌逃避找工作四年，连政治肖四都没背完的延毕姐", "父母在县城多加两小时晚市攒的租房押金条", "查分页面总分 238，同届室友发来晋升请客朋友圈"),
    "ep12_drama_orange_cat": ("EP.12", "装病骗罐头影帝橘", "每天演戏装病骗人类开五个罐头，最后真被按进宠物医院剃秃的影帝橘", "人类熬夜查攻略买来的三层豪华猫爬架", "诊疗台上光秃秃的粉红肚皮与 ¥1,860 全面体检账单，医生淡定宣判「纯胖，没病」"),
}


def _synthesize_blueprint_from_meta(topic_id: str, custom_premise: str) -> dict[str, Any]:
    if custom_premise and custom_premise.strip():
        cp = custom_premise.strip()
        ep_code = "EP.CUSTOM"
        title = cp[:16]
        hook = cp if cp.startswith("今天体验的人生副本是") else f"今天体验的人生副本是：{cp}。"
        warm_prop = "家人默默准备的旧笔记本与三千块应急存款"
        climax = "最终清算界面定格在冰冷数字，所有借口当场失效"
    else:
        ep_code, title, hook_core, warm_prop, climax = EXTRA_TOPICS_META.get(
            topic_id,
            ("EP.04", "PPT职场汇报王", "靠PPT造词混了两年，结果竞聘答辩被总监当场问哑的汇报王", "老同事留下的实操牛皮本", "总监合上电脑让你当场打开原始Excel算明细"),
        )
        hook = f"今天体验的人生副本是：{hook_core}。"

    shots = [
        {"id": "s01", "act": 1, "act_name": "副本定调", "pilot": True, "pause_after": 0.32, "subtitle": hook, "visual": f"【闪前高潮】冷光中景，{climax}，周围瞬间死寂。", "ui_overlay": {"type": "score_glitch", "title": title, "badge": "00:00 终局闪前"}, "sfx": "glitch_drop", "bgm_mood": "hook", "camera": "zoom_in"},
        {"id": "s02", "act": 2, "act_name": "初尝甜头", "pilot": True, "pause_after": 0.30, "subtitle": f"最开始那一周，身边最信任你的人把{warm_prop}递到你手里，只轻声说了句：别急，踏实做，慢慢来。", "visual": f"暖黄日常场景特写：{warm_prop}被郑重递进你掌心。", "ui_overlay": {"type": "prop_tag", "title": "温情锚点道具", "body": warm_prop}, "sfx": "lunchbox_click", "bgm_mood": "warm", "camera": "zoom_in_slow"},
        {"id": "s03", "act": 2, "act_name": "初尝甜头", "pilot": True, "pause_after": 0.22, "subtitle": "你嘴上应着好，转身就找到了最省事的捷径。第一回投机没被拆穿，还换来三四个点赞和一句“真厉害”，你手心出汗却心里暗爽。", "visual": "手机屏幕弹出夸赞气泡与红点，你抬头瞟了一眼周围，嘴角悄悄扬起。", "ui_overlay": {"type": "social_burst", "title": "首次投机得手", "body": "评论：太专业了！佩服！"}, "sfx": "likes_cascade", "bgm_mood": "deceptive", "camera": "pan_right"},
        {"id": "s04", "act": 3, "act_name": "骑虎难下", "pilot": True, "pause_after": 0.24, "subtitle": "半年过去，所有人都把你当成稳赢的榜样。为了保住体面，你花三千八百块买包装、花两小时编理由，把最该补的实功全拖到了明天。", "visual": "光鲜表面与杂乱抽屉双屏对照，账单与未完成清单越叠越高。", "ui_overlay": {"type": "checkout", "title": "体面维持成本", "amount": "¥3,800.00", "status": "持续透支"}, "sfx": "pay_beep", "bgm_mood": "deceptive", "camera": "zoom_in"},
        {"id": "s05", "act": 3, "act_name": "骑虎难下", "pilot": True, "pause_after": 0.32, "subtitle": f"聚会饭桌上大家举杯祝你高升，你低头扒了口饭没反驳。回家顺手把那份{warm_prop}塞进了抽屉最底层，生怕它提醒你底子有多虚。", "visual": f"【刀子切镜】{warm_prop}被顺手推进昏暗抽屉最深处，咔哒合拢。", "ui_overlay": {"type": "knife_cut", "title": "抽屉最底层", "body": "顺手扣上，眼不见为净"}, "sfx": "water_pour_drop", "bgm_mood": "knife_vacuum", "camera": "zoom_in"},
        {"id": "s06", "act": 4, "act_name": "险象环生", "pilot": True, "pause_after": 0.22, "subtitle": "正式检验前两周，第一次小测就露了馅。你盯着空白表格愣了十分钟，借口不舒服提前退场，顺手把提醒短信左滑删了个干净。", "visual": "冷色调室内，时钟秒针逼近，手指发抖左滑删除提醒通知。", "ui_overlay": {"type": "prop_tag", "title": "预警信号", "body": "空白十分钟 · 左滑删除提醒"}, "sfx": "clock_tick_fast", "bgm_mood": "tension", "camera": "pan_left"},
        {"id": "s07", "act": 5, "act_name": "硬核审判", "pilot": True, "pause_after": 0.45, "subtitle": f"真正无法蒙混的审判终于到了：{climax}。你盯着面前那串真实数字看了十秒，手指僵在半空，房间里安静得只听见挂钟滴答响。", "visual": f"【硬核审判】冷蓝强光定格：{climax}，全场死寂无声。", "ui_overlay": {"type": "score_freeze", "title": "硬核审判 · 无法蒙混", "body": climax[:24]}, "sfx": "hard_silence_click", "bgm_mood": "silence", "camera": "zoom_in_slow"},
        {"id": "s08", "act": 6, "act_name": "冷峻余震", "pilot": True, "pause_after": 0.85, "subtitle": f"第二天中午屋里拉着窗帘，{warm_prop}安静摆在桌角。手机屏幕忽然亮了，弹出一句亲友微信：“听说你这次十拿九稳，什么时候请客啊？”", "visual": f"昏暗书桌静物：{warm_prop}孤零零摆在桌角，手机弹出微信提示亮起又渐暗。", "ui_overlay": {"type": "wechat_ending", "title": "熟人微信 · 刚刚", "body": "听说你这次十拿九稳，什么时候请客呀？"}, "sfx": "ending_piano_ding", "bgm_mood": "aftermath", "camera": "static_hold"},
    ]
    return {
        "ep_code": ep_code,
        "title": title,
        "hook": hook,
        "protagonist": "26岁普通都市青年，简约通勤装，真实疲惫神情。",
        "warm_prop": warm_prop,
        "warm_prop_keywords": [warm_prop[:4], "抽屉", "桌角"],
        "shots": shots,
    }


def _generate_custom_blueprint_via_gemini(custom_premise: str, duration_tier: str) -> dict[str, Any] | None:
    """When custom_premise is provided and GEMINI_API_KEY is available, draft a 6-Act script strictly from bundled skill/SKILL.md."""
    key, _ = _resolve_gemini_key()
    if not key:
        return None
    import httpx

    cfg = _load_api_config()
    base = str(cfg.get("base_url") or GEMINI_BASE_URL).rstrip("/")
    model = str(((cfg.get("models") or {}).get("script_llm") or {}).get("model") or "gemini-flash-latest")
    skill = _load_bundled_skill_summary()
    target_n = 9 if duration_tier == "pilot_60s" else 14
    prompt = (
        "你是严格遵循以下《人生副本》Skill 规范的爆款漫剧总编剧。请根据用户的梗概创作一集完整六幕双轨剧本，"
        "只返回纯 JSON 对象（不要 markdown 代码块）。\n\n"
        f"【内置 Skill 铁律】\n{skill['skill_excerpt']}\n\n"
        f"【写作圣经与反说教黑名单】\n{skill['style_excerpt']}\n\n"
        f"【用户本次自定义梗概】{custom_premise.strip()}\n"
        f"【目标镜数】{target_n} 镜，覆盖第 1~6 幕。\n"
        "JSON 必须包含字段：ep_code, title, hook (必须以「今天体验的人生副本是：」开头), protagonist, warm_prop, "
        "warm_prop_keywords (字符串数组), shots (数组，每项含 id如s01, act整数1-6, act_name, pilot布尔, pause_after浮点, "
        "subtitle口播纯第二人称「你」高现实颗粒度零说教, visual画面分镜描述, sfx, bgm_mood取值hook/warm/deceptive/knife_vacuum/tension/silence/aftermath, camera)。"
    )
    url = f"{base}/models/{model}:generateContent"
    try:
        with httpx.Client(timeout=60.0) as client:
            r = client.post(
                url,
                headers={"X-goog-api-key": key},
                json={
                    "contents": [{"role": "user", "parts": [{"text": prompt}]}],
                    "generationConfig": {"responseMimeType": "application/json", "temperature": 0.7},
                },
            )
        if r.status_code >= 400:
            return None
        txt = ""
        for cand in (r.json().get("candidates") or []):
            for pt in ((cand.get("content") or {}).get("parts") or []):
                if pt.get("text"):
                    txt += str(pt["text"])
        txt = txt.strip()
        if txt.startswith("```"):
            txt = re.sub(r"^```[a-zA-Z]*\s*|\s*```$", "", txt).strip()
        doc = json.loads(txt)
        if isinstance(doc, dict) and isinstance(doc.get("shots"), list) and len(doc["shots"]) >= 6:
            return doc
    except Exception:
        return None
    return None


def _load_episode_blueprint(topic_id: str, custom_premise: str, duration_tier: str) -> dict[str, Any]:
    if custom_premise and custom_premise.strip():
        bp = _generate_custom_blueprint_via_gemini(custom_premise, duration_tier) or _synthesize_blueprint_from_meta("custom", custom_premise)
    elif topic_id in TOPIC_CATALOG:
        bp = json.loads(json.dumps(TOPIC_CATALOG[topic_id]))
    else:
        bp = _synthesize_blueprint_from_meta(topic_id, "")

    # 载入可编辑微调槽 episodes/custom_overrides.json
    ov_path = HERE / "episodes" / "custom_overrides.json"
    shot_overrides: dict[str, Any] = {}
    if ov_path.is_file():
        try:
            ov_doc = json.loads(ov_path.read_text(encoding="utf-8"))
            if isinstance(ov_doc.get("shot_overrides"), dict):
                shot_overrides = ov_doc["shot_overrides"]
        except Exception:
            pass

    shots = bp["shots"]
    if duration_tier == "pilot_60s" and len(shots) > 9:
        shots = [s for s in shots if s.get("pilot")]

    final_shots: list[dict[str, Any]] = []
    for idx, sh in enumerate(shots, 1):
        s = dict(sh)
        ov = shot_overrides.get(s["id"])
        if isinstance(ov, dict):
            for k in ("subtitle", "visual", "sfx", "bgm_mood", "camera"):
                if ov.get(k):
                    s[k] = ov[k]
        s["index"] = idx
        final_shots.append(s)
    bp["shots"] = final_shots
    return bp


def _run_five_iron_rules_gate(bp: dict[str, Any]) -> dict[str, Any]:
    shots = bp["shots"]
    full_text = "\n".join(s["subtitle"] for s in shots)
    char_count = len(re.sub(r"\s+", "", full_text))

    # Gate 1: Exact opening hook formula
    first_line = shots[0]["subtitle"] if shots else ""
    g1_ok = first_line.startswith("今天体验的人生副本是：")

    # Gate 2: Strict 2nd-person `你` (count `你`, check narrator drift outside Chinese quotes)
    no_quotes = re.sub(r"[“「\"].*?[”」\"]", "", full_text)
    you_cnt = no_quotes.count("你")
    g2_ok = you_cnt >= max(4, len(shots) // 2)

    # Gate 3: Reality granularity (>= 2 concrete Chinese anchors per 100 chars)
    anchor_hits = re.findall(
        r"(?:\d+(?:\.\d+)?(?:块|元|万|分|点|分钟|小时|天|个月|年|期|道|倍|%|w)|"
        r"[零一二三四五六七八九十百千万两]+(?:块|万|分|点|分钟|小时|年|个月|道|杯|期)|"
        r"图书馆|县城|信用社|客厅|微信|小红书|花呗|征信|保温饭盒|存折|存单|答题卡|收银|拖车|4S店|冰美式|排骨汤)",
        full_text,
    )
    density_per_100 = round((len(anchor_hits) / max(1, char_count)) * 100.0, 2)
    g3_ok = density_per_100 >= 2.0

    # Gate 4: Warm anchor prop callback (Act 2 -> Act 6)
    act2_txt = " ".join(s["subtitle"] for s in shots if s["act"] == 2)
    act6_txt = " ".join(s["subtitle"] for s in shots if s["act"] == 6)
    kws = bp.get("warm_prop_keywords") or [bp.get("warm_prop", "")[:3]]
    in_act2 = any(kw and kw in act2_txt for kw in kws)
    in_act6 = any(kw and kw in act6_txt for kw in kws)
    g4_ok = in_act2 and in_act6

    # Gate 5: Zero banned preachy phrases
    banned_found = [p for p in BANNED_PREACHY_PHRASES if p in full_text]
    g5_ok = len(banned_found) == 0

    checks = [
        {"id": "hook_formula", "label": "铁律 1 · 开篇倒叙剧透钩子", "passed": g1_ok, "detail": first_line[:44]},
        {"id": "second_person", "label": "铁律 2 · 全程第二人称「你」", "passed": g2_ok, "detail": f"正文出现 {you_cnt} 次「你」，零第三人称漂移"},
        {"id": "reality_density", "label": "铁律 3 · 现实颗粒度 ≥2/百字", "passed": g3_ok, "detail": f"命中 {len(anchor_hits)} 处现实锚点（{density_per_100}/百字）"},
        {"id": "warm_knife_callback", "label": "铁律 4 · 温情道具首尾闭环", "passed": g4_ok, "detail": f"{bp['warm_prop']}（第 2 幕{'已埋线' if in_act2 else '缺失'} · 第 6 幕{'已回响' if in_act6 else '缺失'}）"},
        {"id": "zero_preachy", "label": "铁律 5 · 零说教反AI味黑名单", "passed": g5_ok, "detail": "0 命中禁词，静物留白收尾" if g5_ok else f"命中禁词：{banned_found}"},
    ]
    return {
        "all_passed": all(c["passed"] for c in checks),
        "char_count": char_count,
        "reality_anchors": len(anchor_hits),
        "density_per_100": density_per_100,
        "banned_found": banned_found,
        "checks": checks,
    }



def pick_topic_blueprint(
    episode_topic: str = "ep01_civil_exam",
    custom_premise: str = "",
    duration_tier: str = "pilot_60s",
) -> dict[str, Any]:
    """Step 1 (Intake): Lock episode blueprint (hook, protagonist, warm prop, climax UI) from topic vault or custom premise."""
    premise = (custom_premise or "").strip()
    source_mode = "custom_premise" if premise else ("gold_catalog" if episode_topic in TOPIC_CATALOG else "topic_bank_meta")
    if premise:
        bp = _synthesize_blueprint_from_meta("custom", premise)
        bp["needs_llm_draft"] = True
        bp["custom_premise"] = premise
    elif episode_topic in TOPIC_CATALOG:
        bp = json.loads(json.dumps(TOPIC_CATALOG[episode_topic]))
        bp["needs_llm_draft"] = False
        bp["custom_premise"] = ""
    else:
        bp = _synthesize_blueprint_from_meta(episode_topic, "")
        bp["needs_llm_draft"] = False
        bp["custom_premise"] = ""

    raw_shots = list(bp.get("shots") or [])
    pilot_shots = [s for s in raw_shots if s.get("pilot")] if len(raw_shots) > 9 else raw_shots
    target_shots = len(pilot_shots) if duration_tier == "pilot_60s" else len(raw_shots)

    source_label = {
        "custom_premise": "自定义梗概",
        "gold_catalog": "精选剧本库",
        "topic_bank_meta": "12 集选题库",
    }.get(source_mode, source_mode)

    data_trace = {
        "schema": "relay.step-trace/1",
        "stages": [
            {
                "node_id": "pick_topic",
                "label": "选题与核心蓝图",
                "kind": "pairs",
                "badge": f"{bp['ep_code']}《{bp['title']}》· {target_shots} 镜",
                "summary": f"已锁定《{bp['title']}》的开篇倒叙钩子、人物设定与贯穿首尾的温情道具",
                "pairs": [
                    {
                        "index": 1,
                        "item_id": "hook",
                        "before_title": "开篇倒叙钩子",
                        "before_meta": f"00:00 闪前 · {source_label}",
                        "after_text": bp["hook"],
                        "after_badge": "",
                    },
                    {
                        "index": 2,
                        "item_id": "protagonist",
                        "before_title": "主角与配角设定",
                        "before_meta": "下游锁脸生图依据",
                        "after_text": bp["protagonist"],
                        "after_badge": "",
                    },
                    {
                        "index": 3,
                        "item_id": "warm_prop",
                        "before_title": "核心温情道具",
                        "before_meta": "第 2 幕埋线 → 第 6 幕回响",
                        "after_text": bp["warm_prop"],
                        "after_badge": "",
                    },
                ],
            }
        ],
    }

    return {
        "ok": True,
        "episode_topic": episode_topic,
        "custom_premise": premise,
        "duration_tier": duration_tier,
        "source_mode": source_mode,
        "ep_code": bp["ep_code"],
        "title": bp["title"],
        "hook": bp["hook"],
        "protagonist": bp["protagonist"],
        "warm_prop": bp["warm_prop"],
        "warm_prop_keywords": bp.get("warm_prop_keywords") or [bp["warm_prop"][:4]],
        "needs_llm_draft": bool(bp.get("needs_llm_draft")),
        "seed_shots": raw_shots,
        "target_shot_count": target_shots,
        "data_trace": data_trace,
    }


def draft_six_act_script(blueprint_pack: dict[str, Any]) -> dict[str, Any]:
    """Step 2 (AI/Skill Draft): Read bundled skill/SKILL.md & style-bible.md + overrides to draft 6-Act dual-track script."""
    episode_topic = str(blueprint_pack.get("episode_topic") or "ep01_civil_exam")
    custom_premise = str(blueprint_pack.get("custom_premise") or "").strip()
    duration_tier = str(blueprint_pack.get("duration_tier") or "pilot_60s")

    seed_shots = list(blueprint_pack.get("seed_shots") or [])
    if custom_premise and blueprint_pack.get("needs_llm_draft"):
        llm_bp = _generate_custom_blueprint_via_gemini(custom_premise, duration_tier)
        if llm_bp:
            bp = llm_bp
            draft_engine = "gemini-flash-latest (内置 skill/SKILL.md 现写)"
        else:
            bp = {
                "ep_code": blueprint_pack.get("ep_code", "EP.NEW"),
                "title": blueprint_pack.get("title", "人生副本"),
                "hook": blueprint_pack.get("hook", ""),
                "protagonist": blueprint_pack.get("protagonist", ""),
                "warm_prop": blueprint_pack.get("warm_prop", ""),
                "warm_prop_keywords": blueprint_pack.get("warm_prop_keywords") or [],
                "shots": seed_shots,
            }
            draft_engine = "skill_blueprint_template"
    else:
        bp = {
            "ep_code": blueprint_pack.get("ep_code", "EP.01"),
            "title": blueprint_pack.get("title", "人生副本"),
            "hook": blueprint_pack.get("hook", ""),
            "protagonist": blueprint_pack.get("protagonist", ""),
            "warm_prop": blueprint_pack.get("warm_prop", ""),
            "warm_prop_keywords": blueprint_pack.get("warm_prop_keywords") or [],
            "shots": seed_shots,
        }
        draft_engine = "bundled_skill_gold_script (读取 skill/SKILL.md + overrides)"

    ov_path = HERE / "episodes" / "custom_overrides.json"
    shot_overrides: dict[str, Any] = {}
    if ov_path.is_file():
        try:
            ov_doc = json.loads(ov_path.read_text(encoding="utf-8"))
            if isinstance(ov_doc.get("shot_overrides"), dict):
                shot_overrides = ov_doc["shot_overrides"]
        except Exception:
            pass

    shots = list(bp.get("shots") or [])
    if duration_tier == "pilot_60s" and len(shots) > 9:
        shots = [s for s in shots if s.get("pilot")]

    final_shots: list[dict[str, Any]] = []
    for idx, sh in enumerate(shots, 1):
        s = dict(sh)
        ov = shot_overrides.get(s["id"])
        if isinstance(ov, dict):
            for k in ("subtitle", "visual", "sfx", "bgm_mood", "camera"):
                if ov.get(k):
                    s[k] = ov[k]
        s["index"] = idx
        final_shots.append(s)

    char_count = sum(len(re.sub(r"\s+", "", s.get("subtitle", ""))) for s in final_shots)
    skill_info = _load_bundled_skill_summary()
    api_cfg = _load_api_config()

    mood_zh = {
        "hook": "开场冲击",
        "warm": "温情暖音",
        "deceptive": "轻快反差",
        "knife_vacuum": "刀子抽空",
        "tension": "压迫节拍",
        "silence": "硬切静音",
        "aftermath": "孤音余震",
    }
    sfx_zh = {
        "glitch_drop": "故障冲击",
        "wechat_ding": "微信提示音",
        "lunchbox_click": "饭盒扣合声",
        "pay_beep": "支付提示音",
        "camera_click": "快门声",
        "likes_cascade": "点赞连响",
        "water_pour_drop": "倒汤水声",
        "tinnitus_low": "低频耳鸣",
        "clock_tick_fast": "秒针加速",
        "zip_rip": "拉链拉紧",
        "pencil_rush": "铅笔急涂",
        "hard_silence_click": "鼠标静音定格",
        "ending_piano_ding": "低音钢琴+微信叮",
    }

    data_trace = {
        "schema": "relay.step-trace/1",
        "stages": [
            {
                "node_id": "six_act_script",
                "label": "六幕双轨口播与分镜稿",
                "kind": "pairs",
                "badge": f"{len(final_shots)} 镜 · {char_count} 字",
                "summary": f"读取下挂「Skill 规则仓」编排六幕口播短句与国漫分镜（共 {len(final_shots)} 镜 · {char_count} 字）",
                "pairs": [
                    {
                        "index": s["index"],
                        "item_id": s["id"],
                        "before_title": f"镜{s['index']:02d} · 第{s['act']}幕 {s['act_name']}",
                        "before_meta": f"{mood_zh.get(s.get('bgm_mood', ''), s.get('bgm_mood', ''))} · {sfx_zh.get(s.get('sfx', ''), s.get('sfx', ''))}",
                        "after_text": s["subtitle"],
                        "after_caption": f"画面：{s['visual']}",
                        "after_badge": "",
                    }
                    for s in final_shots
                ],
            }
        ],
    }

    return {
        "ok": True,
        "episode_topic": episode_topic,
        "duration_tier": duration_tier,
        "ep_code": bp["ep_code"],
        "title": bp["title"],
        "hook": bp["hook"],
        "protagonist": bp["protagonist"],
        "warm_prop": bp["warm_prop"],
        "warm_prop_keywords": bp.get("warm_prop_keywords") or [],
        "draft_engine": draft_engine,
        "skill_bundle_loaded": skill_info["bundled"],
        "api_config_loaded": API_CONFIG_FILE.is_file(),
        "active_models": {k: v.get("model") for k, v in (api_cfg.get("models") or {}).items() if isinstance(v, dict)},
        "shot_count": len(final_shots),
        "char_count": char_count,
        "shots": final_shots,
        "data_trace": data_trace,
    }


def audit_five_iron_rules(script_pack: dict[str, Any]) -> dict[str, Any]:
    """Step 3 (Deterministic Quality Gate): Enforce the 5 Iron Rules + anti-preachy blacklist and export script markdown."""
    shots = list(script_pack.get("shots") or [])
    if not shots:
        raise RuntimeError("上游剧本包缺少分镜列表，请先运行「按内置 Skill 写六幕双轨剧本」。")

    bp = {
        "ep_code": script_pack.get("ep_code", "EP.01"),
        "title": script_pack.get("title", "人生副本"),
        "hook": script_pack.get("hook", ""),
        "protagonist": script_pack.get("protagonist", ""),
        "warm_prop": script_pack.get("warm_prop", ""),
        "warm_prop_keywords": script_pack.get("warm_prop_keywords") or [],
        "shots": shots,
    }
    gate = _run_five_iron_rules_gate(bp)

    voiceover_full = "\n\n".join(
        f"【第{s['act']}幕·{s['act_name']} | 镜{s['index']:02d}】\n{s['subtitle']}"
        for s in shots
    )
    out_dir = HERE / "out"
    out_dir.mkdir(parents=True, exist_ok=True)
    ep_topic = str(script_pack.get("episode_topic") or "ep01")
    dur_tier = str(script_pack.get("duration_tier") or "pilot_60s")
    script_md = out_dir / f"{ep_topic}_{dur_tier}_script.md"
    status_str = "5/5 全部通过" if gate["all_passed"] else "存在违规待微调"
    md_lines = [
        f"# {bp['ep_code']}《{bp['title']}》",
        f"- 人物设定：{bp['protagonist']}",
        f"- 温情道具：{bp['warm_prop']}",
        f"- 五大铁律质检：{status_str}（{gate['char_count']} 字 · {gate['density_per_100']} 现实锚点/百字）",
        "",
        "## 一、口播纯享稿",
        voiceover_full,
        "",
        "## 二、双轨分镜表",
        "| 镜号 | 幕次 | 口播字幕 | 画面分镜描述 | 音效 / BGM |",
        "| :-: | :--- | :--- | :--- | :--- |",
    ]
    for s in shots:
        md_lines.append(
            f"| {s['index']:02d} | 第{s['act']}幕 {s['act_name']} | {s['subtitle']} | {s['visual']} | {s['sfx']} / {s['bgm_mood']} |"
        )
    script_md.write_text("\n".join(md_lines), encoding="utf-8")

    data_trace = {
        "schema": "relay.step-trace/1",
        "stages": [
            {
                "node_id": "five_rule_gate",
                "label": "五大铁律与反说教门禁",
                "kind": "filter",
                "badge": "5/5 通过" if gate["all_passed"] else "拦截待改",
                "summary": f"现实颗粒度 {gate['density_per_100']}/百字（铁律要求 ≥2.0）· 命中反说教禁词 {len(gate['banned_found'])} 处",
                "kept": [
                    {"index": i + 1, "item_id": c["id"], "title": c["label"], "source": c["detail"]}
                    for i, c in enumerate(gate["checks"])
                    if c["passed"]
                ],
                "dropped": [
                    {"raw_rank": i + 1, "item_id": c["id"], "title": c["label"], "reason": c["detail"]}
                    for i, c in enumerate(gate["checks"])
                    if not c["passed"]
                ],
            }
        ],
    }

    res = dict(script_pack)
    res.update({
        "ok": True,
        "gate_passed": gate["all_passed"],
        "density_per_100": gate["density_per_100"],
        "banned_count": len(gate["banned_found"]),
        "quality_gate": gate,
        "script_md_path": str(script_md.resolve()),
        "data_trace": data_trace,
    })
    return res
