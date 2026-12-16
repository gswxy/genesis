# GENESIS · 衍生

Copyright 2026 the GENESIS contributors. Original software and documentation in this repository are licensed under [Apache-2.0](LICENSE). The project is independent of the Apache Software Foundation. The public experiment's original observations and configuration files are distributed under the same terms where copyright applies. Public facts, signatures, upstream papers and linked works retain their existing status.

## Origin of the implementation

The finite lattice, interpreter, collision settlement, evidence detector, controls, persistence format, command line, API, procedural viewer and operational examples were written for this project. The [source review](docs/SOURCE-REVIEW.en.md) records influences from Vivere, ALIEN and cuBFF. No source, starting programs, training data, media or models were copied from them. The website hosting the experiment has a separate interface. Its unrelated business code, credentials, fonts, site assets and data are excluded. The standalone viewer ships without network assets.

## Dependencies

This is a source distribution. Cargo obtains upstream packages under their own terms. [The lockfile inventory](docs/DEPENDENCIES.md) includes all registry entries, full publisher declarations, selected license alternatives and registry digests. The review selects Apache-2.0 where offered, MIT, BSD-2-Clause, BSD-3-Clause, Zlib and Unicode-3.0 where applicable. Combined terms remain combined, including the httprouter notice in matchit, the Unicode data license and the two BSD terms in zstd-sys. The optional LGPL alternative for r-efi is not selected. The blst implementation is [Apache-2.0](https://github.com/supranational/blst/blob/master/LICENSE). The bundled SQLite amalgamation used through libsqlite3-sys is [in the public domain](https://www.sqlite.org/copyright.html). SQLCipher is not selected.

For an independent build run `python3 tools/notices.py --texts > THIRD-PARTY.txt` with Python 3.11 or newer. Retain the applicable notices, the project license and this notice if redistributing. Review the actual target toolchain, any operating system image, link options and added dependencies separately. The index is specific to this lockfile. See [Apache license terms](https://www.apache.org/licenses/LICENSE-2.0) and the [ASF license categories](https://www.apache.org/legal/resolved.html) for context. No upstream endorsement is implied.

## 声明

本仓库公开项目原创的引擎、验证工具、独立观察器与工程示例。研究参考、许可和固定提交见[中文核查记录](docs/SOURCE-REVIEW.md)。主站其余业务代码、站点素材和任何凭证均不属于公开包。项目原创代码和文档采用 Apache-2.0。原创观测记录及配置在适用著作权的范围内沿用同一许可。上游论文、依赖及外部材料沿用原有条款。锁定依赖的版本、许可选择和校验值见[依赖清单](docs/DEPENDENCIES.md)。分发自行构建的二进制时，请随附适用的第三方声明，另行核查所用工具链与系统镜像。
