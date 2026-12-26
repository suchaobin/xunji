# 资料与许可

## 公开版包含什么

| 路径 | 内容和来源 |
| --- | --- |
| [坐标图](../src/atlas.rs) 和 [刻度绘制](../src/ui/map_view.rs) | Rust 按场景坐标上限生成画布，横纵刻度与范围框共用一次投影。上限是可修改的近似值，不表示可通行区域。 |
| [预览](preview/) | Windows 版测试用合成输入绘制的工具界面，未截取游戏窗口。 |
| [知识库](../res/quiz/) | 自编问题、事实短答、古诗文、行政区资料和以技能统计特征建立的本地检索表。未附带原始图标。 |
| [数字分类器](../src/vision/digits.bin) | 本项目的数字模型参数。可查阅使用 Windows 字体离屏合成训练样本的 [训练代码](../training/train.rs)。未附带字体文件。 |
| [中文 OCR](../res/ocr/README.md) | PaddleOCR 中文 PP-OCRv4 检测与识别模型的 RapidOCR ONNX 版本和对应字表。模型仅重命名，权重未改动。来源和 SHA-256 见资源说明。 |

## 游戏资料和整理方式

场景、人物、技能和物品名仅用于说明或检索。下述链接用于记录整理依据，资料公开可读并不意味着可以自由分发。本仓库不收录游戏地图、攻略站图片、网页存档、游戏客户端文件或打包这些内容的旧版成品。

- 抓鬼范围与方向参考[网易捉鬼任务](https://xyq.163.com/introduce/task/cg004.html)、[玩家经验一](https://xyq.17173.com/content/03242021/124949095.shtml)和[玩家经验二](https://xyq.17173.com/content/03272022/171823766.shtml)。坐标上限参考[抓鬼范围资料](https://zhuagui.top/zhuagui)和 [NPC 坐标](https://xyq.17173.com/player/npc.htm)。算法只根据提示和输入参数作估算。
- 慈心渡鬼参考[活动介绍](https://xyq.163.com/introduce/2013/1/10/5033_348617.html)和[玩家整理的路线](https://xyq.17173.com/content/04212025/204502212.shtml)。棋局推演只覆盖已录入的信息。
- 题目按[科举题型](https://news.17173.com/content/11132024/030602955.shtml)、历史文化常识及游戏知识组织。古诗文采用已进入公有领域的原作，存在异文。技能、道具等知识参考[剧情技能](https://xyq.17173.com/introduce/jn006.html)和[宝石资料](https://xyq.17173.com/introduce/dj008.html)。实际题目和版本可能不同。
- 教师节资料参考[叶子猪技能图表](https://xyq.yzz.cn/focus/202509/1751594.shtml)与 [17173 技能资料](https://news.17173.com/content/08292024/111554333.shtml)。`skills.tsv` 记录分组、类型、名称和两组数字特征。算法见 [fingerprint.rs](../src/quiz/fingerprint.rs)。特征包括亮度与颜色的比较结果、梯度和直方图统计，程序不显示来源图像。

## 第三方模型

模型与相关字表的权利归百度及相应的 PaddleOCR 权利人。RapidOCR 负责相应格式转换和分发。参阅 [RapidOCR 模型声明](../res/ocr/MODEL_LICENSES.md)、[PaddleOCR 许可](../res/ocr/LICENSE-PaddleOCR.txt)和 [RapidOCR 许可](../res/ocr/LICENSE-RapidOCR.txt)。这些资源采用 Apache License 2.0，其许可范围不自动扩展到项目其他代码、游戏素材或商标。重新分发含模型的构建产物时，请随附相应许可证和归属说明。

Windows 版使用系统目录中的 ONNX Runtime，通过公开 C API 调用。仓库未包含它的动态链接库。运行时不下载识别模型或地图。

## 本地复核

在 Windows PowerShell 或 PowerShell 7 中，从仓库根目录运行。网页对照检查需要 Python 3、支持 WebAssembly 的 Node.js 和 Rust 的 `wasm32-unknown-unknown` 标准库。格式与静态检查需要 rustfmt 和 Clippy。

```powershell
cargo fmt --all -- --check
cargo clippy --locked --offline -j 1 --all-targets -- -D warnings
cargo test --locked --offline -j 1 -- --test-threads=1
python web/pack.py xunji.html
cargo run --quiet --locked --offline -j 1 --example check_views | Out-File -Encoding utf8 view-trace.tsv
node web/check.mjs xunji.html view-trace.tsv
```

测试涵盖坐标投影、范围边界、选区识别、棋盘与宝箱策略、离线查询、悬浮窗和两端共享界面。合成样本的结果无法证明在任意画面中的识别率，也不能代替运营方对使用方式的判断。

发现权利问题时，请按 [README](../README.md) 中的方式联系维护者。
