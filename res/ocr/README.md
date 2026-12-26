# 寻迹的离线文字识别资源

- 本版包含 PaddleOCR 中文 PP-OCRv4 移动版检测与识别模型，使用 RapidOCR 的 ONNX 版本。模型权利归百度及相应的 PaddleOCR 权利人所有。根据 [RapidOCR 的模型许可声明](https://github.com/RapidAI/RapidOCR/blob/main/python/MODEL_LICENSES.md)，适用 Apache License 2.0。保留 [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) 和 [RapidOCR](https://github.com/RapidAI/RapidOCR) 随附的许可文本。
- 模型来自 [rapidocr-onnxruntime 1.4.4](https://pypi.org/project/rapidocr-onnxruntime/1.4.4/) 的发行包。只更改了资源文件名，未修改模型权重。两个模型的 SHA-256 与 [RapidOCR 模型清单](https://github.com/RapidAI/RapidOCR/blob/main/python/rapidocr/default_models.yaml) 中的 ch_PP-OCRv4_det_mobile、ch_PP-OCRv4_rec_mobile 相符。
- characters.txt 对应 [PaddleOCR 的 ppocr_keys_v1.txt](https://github.com/PaddlePaddle/PaddleOCR/blob/release/2.7/ppocr/utils/ppocr_keys_v1.txt)。字表顺序与识别模型元数据一致。
- 仅 Windows 版嵌入这些文件。运行时使用系统目录内已有的 Microsoft ONNX Runtime，未分发其 DLL。程序使用 [ONNX Runtime C API](https://onnxruntime.ai/docs/api/c/struct_ort_api.html) 的 CPU 推理接口，加载本地静态资源。

| 文件 | SHA-256 |
| --- | --- |
| detect.onnx | d2a7720d45a54257208b1e13e36a8479894cb74155a5efe29462512d42f49da9 |
| recognize.onnx | 48fc40f24f6d2a207a2b1091d3437eb3cc3eb6b676dc3ef9c37384005483683b |
| characters.txt | 28b2362ad4ab2dc38769aa72feb535e3a9ddb3fd2a7585a05920e6393b1dc7f7 |
