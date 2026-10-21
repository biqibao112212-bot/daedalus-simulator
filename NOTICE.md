# Daedalus 衍生版本声明

本仓库由 **3SE 战队**维护，是基于下列公开开源项目继续开发的衍生版本：

- 上游仓库：[Blackjack200/bevy_robomaster_simulator](https://github.com/Blackjack200/bevy_robomaster_simulator)
- 原始作者：Blackjack200
- 原始团队：Actor&Thinker 战队

3SE 在此基础上进行适配、工程化、性能与发布体系完善，并维护本仓库中的公共 SDK、版本契约、场景控制及相关文档。上游作者署名、来源和适用许可证必须在再发布或二次开发时保留；本仓库不主张对上游工作拥有独立原创署名。

本仓库整体继续依照 [GNU AGPL v3](LICENSE) 发布。各版本的具体变更以 Git 历史及正式 Release 记录为准。

## Learning r3 capture fixtures

Learning-only explicit 3D camera/target pose and scene lighting are sampling fixtures. They do not implement physical exposure integration or certify a mechanical camera/gimbal chain. Runtime/SDK contracts describe these limits.
