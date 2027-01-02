/**
 * src/version.ts — 应用版本单一真源 (Single Source of Truth)
 *
 * 所有 UI/构建/打包/更新脚本读这里。升级版本流程：
 *   1. node scripts/bump_version.cjs <新版本>
 *   2. 它自动：写本文件 + 同步 tauri.conf.json + Cargo.toml + App.tsx +
 *      FirstRunGuide.tsx + CodeRunnerModal.tsx + locales/{zh,en}.json
 *   3. 改 CHANGELOG.md 顶部新增 ## 条目（手工）
 *   4. pnpm tauri build --bundles nsis
 *
 * 不要在 UI 文件里字面量写 v0.x.y —— 统一从这里 import。
 */
export const APP_VERSION = '0.2.5';
export const APP_VERSION_BUILD_DATE = '2027-01-02';
